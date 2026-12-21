/**
 * Read-only views of the simulation for any UI. Every number a player sees about a machine or a
 * network is computed here, so a new renderer only has to draw these, never re-derive game rules.
 */
import {
  BLUEPRINT_HEIGHT,
  BLUEPRINT_WIDTH,
  FUTURE_ROUNDS,
  HISTORY,
  MILESTONES,
  PIECES,
  STARTING_ROUND,
  type AgentRole,
  type PieceType,
  type PlacedPiece,
  tiersOf,
  BUILDINGS,
  CASH,
  CONNECTIONS,
  RESEARCH,
  STALL_ALERT_TICKS,
  STARTING_MODELS,
  TICKS_PER_SECOND,
  getModel,
  type ModelId,
  type PortKind,
  type MachineType,
  type LadderStep,
  FAKE_GREEN_TIP,
  DEVELOPERS,
  NARRATOR_VOICES,
  UPGRADES,
  STALL_TIPS,
  TUTORIAL,
} from './config';
import {
  computeDemand,
  crewOf,
  cycleTicks,
  hasHuman,
  inputCapacity,
  inputPerCycle,
  officeDeveloper,
  slotPerCycle,
  slotsOf,
  isAgent,
  isLine,
  needsCompute,
  needsPower,
  entityName,
  isMachineType,
  powerDemand,
  sizeOf,
} from './entities';
import { opposite } from './grid';
import { approverCatchChance, humanName, ladderPosition } from './humans';
import { portsOf, type Port } from './ports';
import {
  appliedBlueprint,
  blueprintEffect,
  checkBlueprint,
  draftBlueprint,
  modelDesignerUnlocked,
  withBlueprint,
  type BlueprintCheck,
  type BlueprintSource,
} from './blueprint';
import type { NetworkInfo, Sim } from './sim';
import { maxRates, TICKS_PER_MINUTE } from './rates';
import { featureValue, hypeMultiple } from './company';
import { charges, priceOf, researchPrice } from './cash';
import { bestTier, bugStorage, nextPitch, ownsUpgrade, pitchModelReady, tierOpen, upgradeAvailable, upgradeSupply, type ConnectionType } from './upgrades';
import type { Benchmark, EntityType, ItemKind, LineEntity, LineType, MachineEntity, StallReason } from './types';

export interface MachineView {
  speed: number;
  power: { demand: number; connected: boolean; ratio: number } | null;
  compute: { demand: number; connected: boolean; ratio: number } | null;
  /** items waiting in the input buffer, and how many it holds */
  buffer: { count: number; capacity: number; perCycle: number } | null;
  /** what the machine supplies to its network right now (generators, servers) */
  supplies: { amount: number; unit: 'MW' | 'tok/s' } | null;
  /** generators: burning a piece of coal right now */
  burning?: boolean;
  /** coders: the failure rate on the model's spec sheet (quirks not included, by design) */
  failureRate?: number;
  jammed: boolean;
  /** the person working here, if anyone (human jobs, and agents with a human approver) */
  human: HumanView | null;
  /** offices: the developer level at work now (or next), and the bugs in storage */
  office?: { developer: string; bugs: number; bugStorage: number };
}

export interface HumanView {
  name: string;
  /** the job's title on its ladder */
  title: string;
  /** someone is at work now, or waiting to take over */
  staffed: boolean;
  /** cycles the developer at work has left, and developers waiting */
  shiftLeft: number;
  waiting: number;
  /** developer levels this job takes */
  accepts: readonly string[];
  /** approvers: chance they catch a defect, 0..1 (the faster the agent, the lower) */
  catchChance?: number;
}

export function describeMachine(sim: Sim, id: number): MachineView | null {
  const e = sim.entity(id);
  if (!e || e.type === 'belt' || isLine(e.type)) return null;
  const m = e as MachineEntity;
  const net = (kind: LineType) => sim.networkOf(m.id, kind);
  const power = needsPower(m.type)
    ? { demand: powerDemand(m, sim.state), connected: !!net('powerLine'), ratio: net('powerLine')?.ratio ?? 0 }
    : null;
  const compute = needsCompute(m.type)
    ? { demand: computeDemand(m, sim.state), connected: !!net('computeLine'), ratio: net('computeLine')?.ratio ?? 0 }
    : null;
  const capacity = inputCapacity(m);
  let supplies: MachineView['supplies'] = null;
  const rated = BUILDINGS[m.type].supplies;
  const boost = upgradeSupply(sim.state, m.type);
  if (rated?.unit === 'MW') supplies = { amount: m.burn > 0 ? rated.amount * boost : 0, unit: 'MW' };
  if (rated?.unit === 'tok/s') supplies = { amount: rated.amount * boost * (net('powerLine')?.ratio ?? 0), unit: 'tok/s' };
  return {
    speed: sim.machineSpeed(m.id),
    power,
    compute,
    buffer: capacity ? { count: m.input.length, capacity, perCycle: inputPerCycle(m) } : null,
    supplies,
    ...(rated?.unit === 'MW' ? { burning: m.burn > 0 } : {}),
    ...(BUILDINGS[m.type].agent === 'coder' ? { failureRate: getModel(m.model!).defectRate } : {}),
    jammed: m.jammed,
    human: humanView(sim, m),
    ...(BUILDINGS[m.type].writesCode
      ? { office: { developer: officeDeveloper(m), bugs: m.bugs?.length ?? 0, bugStorage: bugStorage(sim.state) } }
      : {}),
  };
}

function humanView(sim: Sim, m: MachineEntity): HumanView | null {
  if (!hasHuman(m)) return null;
  const pos = ladderPosition(m);
  const crew = crewOf(m)!;
  return {
    name: humanName(m.id),
    title: pos ? pos.ladder[pos.index]!.title : BUILDINGS[m.type].name,
    staffed: (m.shift ?? 0) > 0 || (m.crew?.length ?? 0) > 0,
    shiftLeft: m.shift ?? 0,
    waiting: m.crew?.length ?? 0,
    accepts: crew.accepts,
    ...(m.approver ? { catchChance: approverCatchChance(cycleTicks(m, sim.state)) } : {}),
  };
}

export interface LadderView {
  /** this building's job, and every step of its ladder from human to AI */
  steps: Array<{ title: string; name: string; current: boolean; unlocked: boolean }>;
  /**
   * the next step up, if there is one: what Automate turns it into, what it costs (0 in a sandbox),
   * and how many seconds of extra revenue pay that back at full speed (null: never)
   */
  automate: { title: string; unlocked: boolean; price: number; paybackSeconds: number | null } | null;
  /** the next step down, if there is one: what Rehire turns it into */
  rehire: { title: string } | null;
}

/** A building's place on its job ladder (Design doc: "From humans to AI"), or null if it has none. */
export function ladderView(sim: Sim, id: number): LadderView | null {
  const e = sim.entity(id);
  if (!e || !isMachineType(e.type)) return null;
  const pos = ladderPosition(e as MachineEntity);
  if (!pos) return null;
  const buildable = sim.buildableTypes();
  const up = pos.ladder[pos.index + 1];
  const down = pos.ladder[pos.index - 1];
  return {
    steps: pos.ladder.map((st, i) => ({
      title: st.title,
      name: BUILDINGS[st.type].name,
      current: i === pos.index,
      unlocked: buildable.includes(st.type),
    })),
    automate: up
      ? { title: up.title, unlocked: buildable.includes(up.type), ...automatePayback(sim, e as MachineEntity, up) }
      : null,
    rehire: down ? { title: down.title } : null,
  };
}

/** What automating `m` into `up` costs, and how long the job's extra output takes to pay it back. */
function automatePayback(sim: Sim, m: MachineEntity, up: LadderStep): { price: number; paybackSeconds: number | null } {
  const price = charges(sim.state) ? (up.price ?? 0) : 0;
  const next = { ...m, type: up.type, approver: up.approver } as MachineEntity;
  if (BUILDINGS[up.type].agent && !next.model) next.model = sim.state.unlockedModels[sim.state.unlockedModels.length - 1];
  const out = (x: MachineEntity) => maxRates(x, sim.state)?.out.code ?? 0;
  const perBlock = revenuePerBlock(sim);
  const gainPerMinute = (out(next) - out(m)) * perBlock;
  return { price, paybackSeconds: price === 0 ? 0 : gainPerMinute > 0 ? (price / gainPerMinute) * 60 : null };
}

/** $ of revenue one code block brings in once it ships inside a feature. */
function revenuePerBlock(sim: Sim): number {
  return (featureValue(sim.state) * CASH.revenueShare) / BUILDINGS.assembler.input!.perCycle;
}

export interface WorkforceView {
  /** share of recent code written by humans, 0..1 */
  humanWork: number;
  /** developers on the map right now: on belts, waiting in buildings and at work */
  developers: number;
}

/** The company's people, for a top-bar meter. */
export function workforce(sim: Sim): WorkforceView {
  let developers = 0;
  const isDev = (k: string) => k === 'junior' || k === 'intermediate' || k === 'senior';
  for (const e of Object.values(sim.state.entities)) {
    if (e.type === 'belt') developers += e.item && isDev(e.item.kind) ? 1 : 0;
    else if (!isLine(e.type)) {
      const m = e as MachineEntity;
      for (const list of [m.input, m.working, m.output, m.crew ?? []]) developers += list.filter((i) => isDev(i.kind)).length;
      developers += (m.shift ?? 0) > 0 ? 1 : 0;
    }
  }
  return { humanWork: sim.state.stats.humanWork ?? 1, developers };
}

export interface NetworkUsage {
  kind: LineType;
  unit: 'MW' | 'tok/s';
  /** what the network can deliver: supply, capped by its weakest line */
  produced: number;
  /** what is actually used: demand, capped by what is produced */
  consumed: number;
  demand: number;
  /** part of the demand that is a training run (compute only) */
  trainingDemand: number;
  /** demand not met */
  shortfall: number;
  satisfied: number;
  capacity: number;
  /** true when the line limit, not supply, caps the network */
  capacityBound: boolean;
  machines: number;
}

export function networkUsage(sim: Sim, net: NetworkInfo): NetworkUsage {
  const produced = Math.min(net.supply, net.capacity);
  const t = sim.state.training;
  const trainingDemand =
    net.kind === 'computeLine' && t && sim.computeNetworkAt(t.x, t.y)?.index === net.index
      ? RESEARCH.find((r) => r.id === t.research)!.computeDemand
      : 0;
  return {
    kind: net.kind,
    unit: net.kind === 'powerLine' ? 'MW' : 'tok/s',
    produced,
    consumed: Math.min(net.demand, produced),
    demand: net.demand,
    trainingDemand,
    shortfall: Math.max(0, net.demand - produced),
    satisfied: net.ratio,
    capacity: net.capacity,
    capacityBound: net.supply > net.capacity,
    machines: net.machines.length,
  };
}

/** The capacity of one line cell's tier. */
export function lineCapacity(line: LineEntity): { capacity: number; tier: string; name: string; unit: 'MW' | 'tok/s' } {
  const tier = tiersOf(line.type)[line.tier]!;
  return { capacity: tier.capacity, tier: tier.id, name: tier.name, unit: line.type === 'powerLine' ? 'MW' : 'tok/s' };
}

export interface TierView {
  tier: number;
  name: string;
  /** items/s for belts, MW or tok/s for lines */
  capacity: number;
  /** $ per cell (0 in a sandbox) */
  price: number;
  open: boolean;
}

/** Every tier of belts or lines of `type`, and the one the build tool lays now (the fastest open). */
export function connectionTiers(sim: Sim, type: ConnectionType): { lay: number; tiers: TierView[] } {
  const free = !charges(sim.state);
  return {
    lay: bestTier(sim.state, type),
    tiers: tiersOf(type).map((t, i) => ({ tier: i, name: t.name, capacity: t.capacity, price: free ? 0 : priceOf(type, i), open: tierOpen(sim.state, type, i) })),
  };
}

export interface PortView extends Port {
  /** a belt or line of the right kind is on the outside cell, facing the right way */
  connected: boolean;
}

/** A machine's ports, and whether each one has a belt or line plugged in. */
export function describePorts(sim: Sim, m: MachineEntity): PortView[] {
  return portsOf(m).map((p) => {
    let connected: boolean;
    if (p.kind === 'power' || p.kind === 'compute') {
      connected = !!sim.entityAt(p.ox, p.oy, p.kind === 'power' ? 'powerLine' : 'computeLine');
    } else {
      const b = sim.entityAt(p.ox, p.oy);
      const inward = opposite(p.side);
      connected = b?.type === 'belt' && (p.kind === 'in' ? b.dir === inward : b.dir !== inward);
    }
    return { ...p, connected };
  });
}

export interface BuildingTypeView {
  name: string;
  /** what it does, in a sentence or two */
  summary: string;
  size: number;
  /** at full speed, per minute */
  takes: Array<{ kind: string; perMinute: number }>;
  makes: Array<{ kind: string; perMinute: number }>;
  power: number | null;
  compute: number | null;
  supplies: { amount: number; unit: 'MW' | 'tok/s' } | null;
  /** lines and belts: what one carries */
  carries?: { amount: number; unit: 'items/s' | 'MW' | 'tok/s' };
  /** coders: the failure rate on the model's spec sheet (quirks not included, by design) */
  failureRate?: number;
  /** how many ports of each kind it has */
  ports: Partial<Record<PortKind, number>>;
  /** buildings: what it needs and what it makes, in words (absent for belts and lines) */
  io?: BuildingIoView;
  /** $ to build one (one cell for belts and lines); a sandbox charges nothing, see `cashView` */
  price: number;
}

/**
 * What a building type does, for a build menu or a placement preview: no instance needed.
 * Agents use `model`'s blueprint from `src` (null: the plain spec sheet).
 */
export function describeBuildingType(
  type: EntityType,
  model: ModelId = STARTING_MODELS[0]!,
  src: BlueprintSource = null,
  tier = 0,
): BuildingTypeView {
  const connection = type === 'belt' || isLine(type);
  const tierDef = connection ? tiersOf(type)[tier] : undefined;
  const view: BuildingTypeView = {
    name: tierDef?.name ?? entityName(type),
    summary: isMachineType(type) ? BUILDINGS[type].summary : CONNECTIONS[type].summary,
    size: sizeOf(type),
    takes: [],
    makes: [],
    power: null,
    compute: null,
    supplies: null,
    ports: {},
    price: priceOf(type, tierDef ? tier : 0),
  };
  if (tierDef) {
    view.carries = { amount: tierDef.capacity, unit: type === 'belt' ? 'items/s' : type === 'powerLine' ? 'MW' : 'tok/s' };
  }
  if (type === 'belt' || isLine(type)) return view;

  // A stand-in instance, so the per-instance helpers give the type's numbers.
  const m = { type, x: 0, y: 0, dir: 1, model: isAgent(type) ? model : undefined } as MachineEntity;
  const rates = maxRates(m, src);
  if (rates) {
    view.takes = Object.entries(rates.in).map(([kind, perMinute]) => ({ kind, perMinute }));
    view.makes = Object.entries(rates.out).map(([kind, perMinute]) => ({ kind, perMinute }));
  }
  if (needsPower(type)) view.power = powerDemand(m, src);
  if (needsCompute(type)) view.compute = computeDemand(m, src);
  const def = BUILDINGS[m.type];
  if (def.supplies) view.supplies = { ...def.supplies };
  if (def.agent === 'coder') view.failureRate = getModel(model).defectRate;
  for (const p of portsOf(m)) view.ports[p.kind] = (view.ports[p.kind] ?? 0) + 1;
  view.io = ioOf(m, src);
  return view;
}

export interface IoLine {
  /** what flows: an item kind, power, compute, developers for a human job, training progress, ... */
  what: 'item' | 'crew' | 'power' | 'compute' | 'training' | 'ship' | 'nothing';
  /** item kind, for `item` */
  kind?: ItemKind;
  /** per minute for items and developers, MW or tok/s for power and compute */
  amount?: number;
  /** where it connects, if through a port */
  port?: PortKind;
  /** one line for the player */
  text: string;
}

/** What a building needs to run and what it gives back: the answer to "what does this do?". */
export interface BuildingIoView {
  needs: IoLine[];
  makes: IoLine[];
}

const PORT_WORDS: Record<PortKind, string> = {
  in: 'input port',
  out: 'output port',
  reject: 'reject port',
  bug: 'bug port',
  power: 'power port',
  compute: 'compute port',
};

const ITEM_WORDS: Record<ItemKind, string> = {
  coal: 'Coal',
  data: 'Data',
  code: 'Code blocks',
  feature: 'Features',
  story: 'User stories',
  coffee: 'Coffee',
  junior: 'Juniors',
  intermediate: 'Intermediates',
  senior: 'Seniors',
  bug: 'Bugs',
};

function rate(n: number): string {
  return `${Math.round(n * 10) / 10}`;
}

/**
 * Inputs and outputs of a building, at full speed, for the build card, the toolbar and the
 * inspector. `m` is a stand-in or a placed machine: a placed agent with a human approver also needs
 * developers.
 */
function ioOf(m: MachineEntity, src: BlueprintSource): BuildingIoView {
  const def = BUILDINGS[m.type];
  const rates = maxRates(m, src);
  const needs: IoLine[] = [];
  const makes: IoLine[] = [];
  const port = (k: PortKind) => ` (${PORT_WORDS[k]})`;

  if (def.sink === 'destroy') {
    needs.push({ what: 'item', port: 'in', text: 'Anything a belt brings, from any side (bugs need the Won\'t fix policy)' });
  }
  for (const slot of def.sink === 'destroy' ? [] : slotsOf(m.type)) {
    const kind = slot.kind;
    const others = (slot.alsoAccepts ?? []).map((k) => ITEM_WORDS[k].toLowerCase());
    const name = [ITEM_WORDS[kind], ...others].join(' or ');
    const perMin = rates?.in[kind];
    needs.push({
      what: 'item',
      kind,
      ...(perMin ? { amount: perMin } : {}),
      port: 'in',
      text: `${name}${perMin ? `: ${rate(perMin)}/min` : slotPerCycle(m, slot) ? `: ${slotPerCycle(m, slot)} per cycle` : ', as many as arrive'}${port('in')}`,
    });
  }
  const crew = crewOf(m);
  if (crew) {
    const who = crew.accepts.length === 3 ? 'Developers (any level)' : crew.accepts.map((k) => ITEM_WORDS[k as ItemKind]).join(' or ');
    const perMin = rates?.in.crew ?? 0;
    needs.push({
      what: 'crew',
      amount: perMin,
      port: 'in',
      text: `${who}: ${rate(perMin)}/min, each works ${crew.cycles} cycles${m.approver ? ' as its approver' : ''}${port('in')}`,
    });
  }
  if (needsPower(m.type)) {
    const mw = powerDemand(m, src);
    needs.push({ what: 'power', amount: mw, port: 'power', text: `Power: ${rate(mw)} MW${port('power')}` });
  }
  if (needsCompute(m.type)) {
    const tok = computeDemand(m, src);
    needs.push({ what: 'compute', amount: tok, port: 'compute', text: `Compute: ${rate(tok)} tok/s${port('compute')}` });
  }
  if (def.labelsTraining) needs.push({ what: 'training', text: 'A training run in progress (Start training run…)' });

  if (def.output) {
    const perMin = rates?.out[def.output] ?? 0;
    const reviews = def.ports.some((p) => p.kind === 'reject');
    makes.push({
      what: 'item',
      kind: def.output,
      amount: perMin,
      port: 'out',
      text: reviews
        ? `Checked ${ITEM_WORDS[def.output].toLowerCase()}: up to ${rate(perMin)}/min${port('out')}`
        : `${ITEM_WORDS[def.output]}: ${rate(perMin)}/min${port('out')}`,
    });
    if (reviews) makes.push({ what: 'item', kind: def.output, port: 'reject', text: `Defective blocks it catches${port('reject')}` });
  }
  if (def.writesCode) {
    const perMin = rates?.out.bug ?? 0;
    makes.push({
      what: 'item',
      kind: 'bug',
      amount: perMin,
      port: 'bug',
      text: `Bugs: about ${rate(perMin)}/min with juniors, fewer with better developers${port('bug')}. Full storage stops it`,
    });
  }
  if (def.supplies) {
    const what = def.supplies.unit === 'MW' ? 'power' : 'compute';
    makes.push({
      what,
      amount: def.supplies.amount,
      port: what,
      text: `${what === 'power' ? 'Power' : 'Compute'}: ${rate(def.supplies.amount)} ${def.supplies.unit}${port(what)}`,
    });
  }
  if (def.labelsTraining) {
    const s = def.labelsTraining / TICKS_PER_SECOND;
    const per = def.input?.perCycle ?? 1;
    makes.push({ what: 'training', text: `Preference data: each ${per} code blocks cut ${rate(s)} s off the running training run` });
  }
  if (def.sink === 'ship') makes.push({ what: 'ship', text: 'Shipped features: valuation, and cash for upgrades and the next pitch' });
  if (needs.length === 0) needs.push({ what: 'nothing', text: 'Nothing' });
  if (makes.length === 0) makes.push({ what: 'nothing', text: def.sink === 'destroy' ? 'Nothing: it destroys what it gets' : 'Nothing' });
  return { needs, makes };
}

/** What a building type needs and makes, before it is placed. */
export function buildingIo(
  type: MachineType,
  model: ModelId = STARTING_MODELS[0]!,
  src: BlueprintSource = null,
): BuildingIoView {
  const m = { type, x: 0, y: 0, dir: 1, model: isAgent(type) ? model : undefined } as MachineEntity;
  return ioOf(m, src);
}

/** What a placed building needs and makes (its model, its human approver). */
export function machineIo(sim: Sim, id: number): BuildingIoView | null {
  const e = sim.entity(id);
  if (!e || !isMachineType(e.type)) return null;
  return ioOf(e as MachineEntity, sim.state);
}

export interface MachineStatus {
  /** `working` and `slow` are live; the others are stall reasons tracked by the simulation */
  state: StallReason | 'working' | 'slow';
  /** one line for the player: what is wrong and what to do */
  message: string;
  /** how long it has been in this state, in game seconds (stalls only) */
  seconds: number;
  /** a UI should flag it on the map: stalled long enough that it is not just waiting for the next item */
  alert: boolean;
}

/** Why a machine is (not) working: the answer to "why is this idle?". */
export function machineStatus(sim: Sim, id: number): MachineStatus | null {
  const e = sim.entity(id);
  if (!e || e.type === 'belt' || isLine(e.type)) return null;
  const m = e as MachineEntity;
  const def = BUILDINGS[m.type];
  if (m.stall) {
    const ticks = m.stallTicks ?? 0;
    return {
      state: m.stall,
      message: stallMessage(sim, m, m.stall),
      seconds: ticks / TICKS_PER_SECOND,
      alert: ticks >= STALL_ALERT_TICKS[m.stall],
    };
  }
  const speed = sim.machineSpeed(id);
  if (speed < 1) {
    const short = [
      needsPower(m.type) && (sim.networkOf(id, 'powerLine')?.ratio ?? 0) < 1 ? 'power' : null,
      needsCompute(m.type) && (sim.networkOf(id, 'computeLine')?.ratio ?? 0) < 1 ? 'compute' : null,
    ].filter(Boolean);
    return {
      state: 'slow',
      message: `Running at ${Math.round(speed * 100)}%: its network is short of ${short.join(' and ')}.`,
      seconds: 0,
      alert: false,
    };
  }
  return { state: 'working', message: def.sink ? 'Ready.' : 'Working.', seconds: 0, alert: false };
}

function stallMessage(sim: Sim, m: MachineEntity, reason: StallReason): string {
  const def = BUILDINGS[m.type];
  switch (reason) {
    case 'jammed':
      return 'Jammed: a defective block is stuck at its input. Use Clear jam.';
    case 'no-staff':
      return m.approver
        ? 'Waiting for a human approver: belt developers in with its input, or automate the approver away.'
        : `Nobody at work: belt ${crewOf(m)!.accepts.length === 3 ? 'developers' : crewOf(m)!.accepts.join(' or ') + 's'} into its input port.`;
    case 'no-power':
      return sim.networkOf(m.id, 'powerLine')
        ? 'No power: its power network has no supply.'
        : 'No power: connect a power line to its power port.';
    case 'no-compute':
      return sim.networkOf(m.id, 'computeLine')
        ? 'No compute: its compute network has no supply.'
        : 'No compute: connect a compute line to its compute port.';
    case 'blocked':
      if (m.rejects.length > 0) return 'Rejects blocked: no free belt on its reject port. Run one to a trash.';
      if ((m.bugs?.length ?? 0) >= bugStorage(sim.state))
        return 'Bug storage full: belt bugs from its bug port to a bug bash (or, with the Won\'t fix policy, a trash).';
      return 'Output blocked: no free belt on its output port.';
    case 'starved':
      if (def.labelsTraining && !sim.state.training) return 'Waiting for a training run: there is nothing to label for.';
      if (!def.input) return 'Waiting for input.';
      return `Waiting for input: not enough ${slotsOf(m.type)
        .filter((slot) => m.input.filter((i) => i.kind === slot.kind || slot.alsoAccepts?.includes(i.kind)).length < slotPerCycle(m, slot))
        .map((slot) => KIND_NAMES[slot.kind])
        .join(' and ')} arriving.`;
  }
}

const KIND_NAMES: Record<ItemKind, string> = {
  coal: 'coal',
  data: 'data',
  code: 'code blocks',
  feature: 'features',
  story: 'user stories',
  coffee: 'coffee',
  junior: 'developers',
  intermediate: 'intermediates',
  senior: 'seniors',
  bug: 'bugs',
};

// ------------------------------------------------------------------ funding rounds

export interface FundingRoundView {
  round: string;
  /** closed: pitch met · current: the pitch to work on now · locked: a later pitch · coming-soon: not in this build */
  status: 'closed' | 'current' | 'locked' | 'coming-soon';
  /** the pitch (none for the starting round and rounds coming soon) */
  pitch?: string;
  /** $ to buy the pitch, and the model it needs trained first, if any */
  price?: number;
  requiresModel?: ModelId;
  unlocks: readonly string[];
}

/** Every funding round in order, from the starting garage to the rounds this build doesn't have yet. */
export function fundingRounds(sim: Sim): FundingRoundView[] {
  const st = sim.state;
  const current = MILESTONES.find((m) => !st.milestonesReached.includes(m.index));
  const rounds: FundingRoundView[] = [{ round: STARTING_ROUND, status: 'closed', unlocks: [] }];
  for (const m of MILESTONES) {
    const closed = st.milestonesReached.includes(m.index);
    rounds.push({
      round: m.round,
      status: closed ? 'closed' : m === current ? 'current' : 'locked',
      pitch: m.name,
      price: charges(st) ? m.price : 0,
      ...(m.requiresModel ? { requiresModel: m.requiresModel } : {}),
      unlocks: m.unlocks,
    });
  }
  for (const round of FUTURE_ROUNDS) rounds.push({ round, status: 'coming-soon', unlocks: [] });
  return rounds;
}

/** The round the company is in: the last one closed, or the garage. */
export function currentRound(sim: Sim): string {
  const closed = MILESTONES.filter((m) => sim.state.milestonesReached.includes(m.index));
  return closed.length ? closed[closed.length - 1]!.round : STARTING_ROUND;
}

// ------------------------------------------------------------------ model designer

export interface AgentNumbers {
  cycleTicks: number;
  /** items made per minute at full speed */
  perMinute: number;
  compute: number;
  power: number;
}

export interface ModelDesignerView {
  model: ModelId;
  unlocked: boolean;
  width: number;
  height: number;
  /** the draft being edited, with display names */
  pieces: Array<PlacedPiece & { name: string }>;
  draft: BlueprintCheck;
  /** the draft differs from what agents run now */
  changed: boolean;
  /** per agent role: what agents run now, and what they would run with the draft */
  roles: Array<{ role: AgentRole; name: string; now: AgentNumbers; draft: AgentNumbers | null }>;
  /** the model's defect rate: blueprints never change it */
  failureRate: number;
  palette: Array<{ piece: PieceType; name: string; summary: string; reality: string; max: number; used: number }>;
}

function agentNumbers(stats: { cycleTicks: number; compute: number; power: number }): AgentNumbers {
  return { ...stats, perMinute: TICKS_PER_MINUTE / stats.cycleTicks };
}

/** Everything the model designer shows for `model`: the draft grid, its problems and its effect on agents. */
export function modelDesigner(sim: Sim, model: ModelId): ModelDesignerView {
  const draftPieces = draftBlueprint(sim.state, model);
  const applied = appliedBlueprint(sim.state, model);
  const draft = checkBlueprint(draftPieces);
  const key = (ps: readonly PlacedPiece[]) => ps.map((p) => `${p.piece}@${p.x},${p.y}`).sort().join('|');
  const spec = getModel(model);
  const roles = (['coder', 'reviewer'] as const).map((role) => ({
    role,
    name: BUILDINGS[role].name,
    now: agentNumbers(withBlueprint(spec[role], blueprintEffect(applied))),
    draft: draft.valid ? agentNumbers(withBlueprint(spec[role], blueprintEffect(draftPieces))) : null,
  }));
  return {
    model,
    unlocked: modelDesignerUnlocked(sim.state),
    width: BLUEPRINT_WIDTH,
    height: BLUEPRINT_HEIGHT,
    pieces: draftPieces.map((p) => ({ ...p, name: PIECES[p.piece].name })),
    draft,
    changed: key(draftPieces) !== key(applied),
    roles,
    failureRate: spec.defectRate,
    palette: (Object.keys(PIECES) as PieceType[]).map((piece) => ({
      piece,
      ...PIECES[piece],
      used: draftPieces.filter((p) => p.piece === piece).length,
    })),
  };
}

// ------------------------------------------------------------------ tutorial, narrator and tips

export interface TutorialView {
  /** 1-based step number, and how many there are */
  step: number;
  total: number;
  objective: string;
  /** the narrator's line for this step, the name of the voice it speaks in, and that voice's index (0 = crudest) */
  speaker: string;
  voice: number;
  narration: string;
  /** what this step added to the toolbar */
  unlocked: readonly EntityType[];
}

/** The onboarding step to do now, or null once onboarding is finished or skipped. */
export function tutorialView(sim: Sim): TutorialView | null {
  const t = sim.state.tutorial;
  const def = t.done ? undefined : TUTORIAL[t.step];
  if (!def) return null;
  return {
    step: t.step + 1,
    total: TUTORIAL.length,
    objective: def.objective,
    speaker: NARRATOR_VOICES[def.narration.voice]!,
    voice: def.narration.voice,
    narration: def.narration.text,
    unlocked: def.unlocks,
  };
}

export interface TipView {
  /** pass to the dismissTip action */
  tip: string;
  text: string;
  /** the machine it is about */
  machine: number;
  x: number;
  y: number;
}

/**
 * The tip to show now: the first machine flagged as stalled for a reason whose tip the player has
 * not dismissed. One at a time, so tips never pile up.
 */
export function activeTip(sim: Sim): TipView | null {
  const seen = sim.state.tutorial.tipsSeen;
  const ms = Object.values(sim.state.entities)
    .filter((e): e is MachineEntity => isMachineType(e.type))
    .sort((a, b) => a.id - b.id);
  for (const m of ms) {
    const status = machineStatus(sim, m.id);
    if (!status?.alert || status.state === 'working' || status.state === 'slow') continue;
    const tip = status.state === 'jammed' && fakeGreenAtInput(sim, m) ? 'fake-green' : status.state;
    if (seen.includes(tip)) continue;
    return { tip, text: tip === 'fake-green' ? FAKE_GREEN_TIP : STALL_TIPS[status.state], machine: m.id, x: m.x, y: m.y };
  }
  return null;
}

/** Whether a fake-green block (it passed review, yet is defective) is what jams this machine. */
function fakeGreenAtInput(sim: Sim, m: MachineEntity): boolean {
  return portsOf(m).some((p) => {
    if (p.kind !== 'in') return false;
    const b = sim.entityAt(p.ox, p.oy);
    return !!b && b.type === 'belt' && !!b.item?.fakeGreen && b.dir === opposite(p.side);
  });
}

// ------------------------------------------------------------------ company: valuation, growth, benchmarks

export interface CompanyView {
  /** $ */
  valuation: number;
  /** how much hype multiplies a feature's value now */
  hypeMultiple: number;
  /** $ the next shipped feature adds */
  featureValue: number;
}

export function companyView(sim: Sim): CompanyView {
  const st = sim.state;
  return { valuation: st.company.valuation, hypeMultiple: hypeMultiple(st), featureValue: featureValue(st) };
}

export interface CashView {
  /** $ in the bank */
  cash: number;
  /** $ the next shipped feature brings in */
  revenuePerFeature: number;
  /** $ to start each training run, by research id */
  research: Record<string, number>;
}

/** The company's bank account, or null in a sandbox (everything is free there). */
export function cashView(sim: Sim): CashView | null {
  const st = sim.state;
  if (!charges(st)) return null;
  return {
    cash: st.company.cash,
    revenuePerFeature: featureValue(st) * CASH.revenueShare,
    research: Object.fromEntries(RESEARCH.map((r) => [r.id, researchPrice(r.id)])),
  };
}

export interface GrowthPoint {
  /** game minutes since the start */
  minute: number;
  /** features shipped per minute, averaged over the minute (HISTORY.rateWindowTicks) ending here */
  featuresPerMinute: number;
  /** $ */
  valuation: number;
}

/** The production history as points for a graph, one per sample after the first. */
export function growthView(sim: Sim): GrowthPoint[] {
  const h = sim.state.company.history;
  const window = Math.max(1, Math.round(HISTORY.rateWindowTicks / h.every));
  const points: GrowthPoint[] = [];
  for (let i = 1; i < h.shipped.length; i++) {
    const from = Math.max(0, i - window);
    points.push({
      minute: (h.start + i * h.every) / TICKS_PER_MINUTE,
      featuresPerMinute: (h.shipped[i]! - h.shipped[from]!) / (((i - from) * h.every) / TICKS_PER_MINUTE),
      valuation: h.valuation[i]!,
    });
  }
  return points;
}

/** Benchmarks of every closed funding round, oldest first. */
export function benchmarks(sim: Sim): readonly Benchmark[] {
  return sim.state.company.benchmarks;
}

// ------------------------------------------------------------------ research: upgrades, pitch, training

export interface UpgradeView {
  id: string;
  name: string;
  summary: string;
  /** $ (0 in a sandbox) */
  price: number;
  /** the round that opens it */
  round: string;
  /** bought · available: its round is open · locked: a later round */
  status: 'owned' | 'available' | 'locked';
  /** available and the bank can pay for it */
  affordable: boolean;
}

export interface PitchView {
  round: string;
  name: string;
  /** $ (0 in a sandbox) */
  price: number;
  requiresModel: ModelId | null;
  /** the model it needs is trained (or it needs none) */
  modelReady: boolean;
  /** model ready and the bank can pay for it */
  affordable: boolean;
  unlocks: readonly string[];
}

export interface TrainingView {
  /** the run's name and the model it unlocks */
  name: string;
  model: ModelId;
  /** 0..1 */
  progress: number;
  /** game seconds left at the current compute supply, or null while it gets none */
  secondsLeft: number | null;
}

export interface ResearchView {
  /** $ in the bank (null in a sandbox: everything is free) */
  cash: number | null;
  /** every upgrade, in table order */
  upgrades: UpgradeView[];
  /** the next round's pitch, or null when every round is closed */
  pitch: PitchView | null;
  /** the model training track (Ivan, 2026-12-19): the run in progress, if any */
  training: TrainingView | null;
}

/** Everything the Research view shows: the upgrade shop, the next pitch, and the training run's progress. */
export function researchView(sim: Sim): ResearchView {
  const st = sim.state;
  const paying = charges(st);
  const cash = paying ? st.company.cash : null;
  const canPay = (price: number) => !paying || st.company.cash >= price;
  const roundOf = (index: number) =>
    index === 0 ? STARTING_ROUND : (MILESTONES.find((m) => m.index === index)?.round ?? `Round ${index}`);
  const upgrades: UpgradeView[] = UPGRADES.map((u) => {
    const status = ownsUpgrade(st, u.id) ? 'owned' : upgradeAvailable(st, u) ? 'available' : 'locked';
    const price = paying ? u.price : 0;
    return { id: u.id, name: u.name, summary: u.summary, price, round: roundOf(u.requiresMilestone), status, affordable: status === 'available' && canPay(price) };
  });
  const next = nextPitch(st);
  const pitch: PitchView | null = next
    ? {
        round: next.round,
        name: next.name,
        price: paying ? next.price : 0,
        requiresModel: next.requiresModel ?? null,
        modelReady: pitchModelReady(st, next),
        affordable: pitchModelReady(st, next) && canPay(paying ? next.price : 0),
        unlocks: next.unlocks,
      }
    : null;
  let training: TrainingView | null = null;
  const t = st.training;
  if (t) {
    const r = RESEARCH.find((x) => x.id === t.research)!;
    const net = sim.computeNetworkAt(t.x, t.y);
    const ratio = net?.ratio ?? 0;
    training = {
      name: r.name,
      model: r.unlocksModel,
      progress: Math.min(1, t.progress / r.ticks),
      secondsLeft: ratio > 0 ? (r.ticks - t.progress) / ratio / TICKS_PER_SECOND : null,
    };
  }
  return { cash, upgrades, pitch, training };
}
