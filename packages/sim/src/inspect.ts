/**
 * Read-only views of the simulation for any UI. Every number a player sees about a machine or a
 * network is computed here, so a new renderer only has to draw these, never re-derive game rules.
 */
import {
  BELT_TIERS,
  BUILDINGS,
  CONNECTIONS,
  COMPUTE_LINE_TIERS,
  POWER_LINE_TIERS,
  RESEARCH,
  STARTING_MODELS,
  getModel,
  type ModelId,
  type PortKind,
} from './config';
import {
  computeDemand,
  inputCapacity,
  inputPerCycle,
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
import { portsOf, type Port } from './ports';
import type { NetworkInfo, Sim } from './sim';
import { maxRates } from './rates';
import type { EntityType, LineEntity, LineType, MachineEntity } from './types';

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
}

export function describeMachine(sim: Sim, id: number): MachineView | null {
  const e = sim.entity(id);
  if (!e || e.type === 'belt' || isLine(e.type)) return null;
  const m = e as MachineEntity;
  const net = (kind: LineType) => sim.networkOf(m.id, kind);
  const power = needsPower(m.type)
    ? { demand: powerDemand(m), connected: !!net('powerLine'), ratio: net('powerLine')?.ratio ?? 0 }
    : null;
  const compute = needsCompute(m.type)
    ? { demand: computeDemand(m), connected: !!net('computeLine'), ratio: net('computeLine')?.ratio ?? 0 }
    : null;
  const capacity = inputCapacity(m);
  let supplies: MachineView['supplies'] = null;
  const rated = BUILDINGS[m.type].supplies;
  if (rated?.unit === 'MW') supplies = { amount: m.burn > 0 ? rated.amount : 0, unit: 'MW' };
  if (rated?.unit === 'tok/s') supplies = { amount: rated.amount * (net('powerLine')?.ratio ?? 0), unit: 'tok/s' };
  return {
    speed: sim.machineSpeed(m.id),
    power,
    compute,
    buffer: capacity ? { count: m.input.length, capacity, perCycle: inputPerCycle(m) } : null,
    supplies,
    ...(rated?.unit === 'MW' ? { burning: m.burn > 0 } : {}),
    ...(BUILDINGS[m.type].agent === 'coder' ? { failureRate: getModel(m.model!).defectRate } : {}),
    jammed: m.jammed,
  };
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
export function lineCapacity(line: LineEntity): { capacity: number; tier: string; unit: 'MW' | 'tok/s' } {
  const tiers = line.type === 'powerLine' ? POWER_LINE_TIERS : COMPUTE_LINE_TIERS;
  const tier = tiers[line.tier]!;
  return { capacity: tier.capacity, tier: tier.id, unit: line.type === 'powerLine' ? 'MW' : 'tok/s' };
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
}

/** What a building type does, for a build menu or a placement preview: no instance needed. */
export function describeBuildingType(type: EntityType, model: ModelId = STARTING_MODELS[0]!): BuildingTypeView {
  const view: BuildingTypeView = {
    name: entityName(type),
    summary: isMachineType(type) ? BUILDINGS[type].summary : CONNECTIONS[type].summary,
    size: sizeOf(type),
    takes: [],
    makes: [],
    power: null,
    compute: null,
    supplies: null,
    ports: {},
  };
  if (type === 'belt') view.carries = { amount: BELT_TIERS[0]!.capacity, unit: 'items/s' };
  if (type === 'powerLine') view.carries = { amount: POWER_LINE_TIERS[0]!.capacity, unit: 'MW' };
  if (type === 'computeLine') view.carries = { amount: COMPUTE_LINE_TIERS[0]!.capacity, unit: 'tok/s' };
  if (type === 'belt' || isLine(type)) return view;

  // A stand-in instance, so the per-instance helpers give the type's numbers.
  const m = { type, x: 0, y: 0, dir: 1, model: isAgent(type) ? model : undefined } as MachineEntity;
  const rates = maxRates(m);
  if (rates) {
    view.takes = Object.entries(rates.in).map(([kind, perMinute]) => ({ kind, perMinute }));
    view.makes = Object.entries(rates.out).map(([kind, perMinute]) => ({ kind, perMinute }));
  }
  if (needsPower(type)) view.power = powerDemand(m);
  if (needsCompute(type)) view.compute = computeDemand(m);
  const def = BUILDINGS[m.type];
  if (def.supplies) view.supplies = { ...def.supplies };
  if (def.agent === 'coder') view.failureRate = getModel(model).defectRate;
  for (const p of portsOf(m)) view.ports[p.kind] = (view.ports[p.kind] ?? 0) + 1;
  return view;
}
