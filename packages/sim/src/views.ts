/**
 * Read-only views and helpers for UIs and tests. Each one asks the Rust sim; none holds a rule.
 */
import { STARTING_MODELS, TICKS_PER_SECOND, tiersOf, type LadderStep, type MachineType, type ModelId, type PlacedPiece } from './config';
import { callRust, newWasmSim, requireSim, WasmFlowRates, WasmSim } from './engine';
import { Sim } from './sim';
import type { Action, Benchmark, Entity, EntityType, GameState, LineEntity, MachineEntity, TutorialState } from './types';
import type {
  BasicLineOptions,
  BlueprintCheck,
  BlueprintEffect,
  BlueprintSource,
  BuildingIoView,
  BuildingTypeView,
  CashView,
  CompanyView,
  ConnectionType,
  FundingRoundView,
  GarageLineOptions,
  GrowthPoint,
  LadderPosition,
  LadderView,
  LinkView,
  MachineStatus,
  MachineView,
  ModelDesignerView,
  NetworkInfo,
  NetworkUsage,
  Port,
  PortView,
  Rates,
  ResearchView,
  TierView,
  TipView,
  TutorialView,
  WorkforceView,
} from './view-types';

/** Only the blueprints of a blueprint source cross into Rust. */
function bp(src: BlueprintSource): BlueprintSource {
  return src ? { blueprints: src.blueprints } : null;
}

/** The parts of a state that game-wide queries read (no map). */
function lite(state: GameState): Partial<GameState> {
  return { ...state, entities: {}, pending: [] };
}

// ---------------------------------------------------------------- views of one game

export function describeMachine(sim: Sim, id: number): MachineView | null {
  return sim.view('describeMachine', id);
}
export function machineStatus(sim: Sim, id: number): MachineStatus | null {
  return sim.view('machineStatus', id);
}
export function describePorts(sim: Sim, m: MachineEntity): PortView[] {
  return sim.view('describePorts', m);
}
export function ladderView(sim: Sim, id: number): LadderView | null {
  return sim.view('ladderView', id);
}
export function machineIo(sim: Sim, id: number): BuildingIoView | null {
  return sim.view('machineIo', id);
}
export function networkUsage(sim: Sim, net: NetworkInfo): NetworkUsage {
  return sim.view('networkUsage', { kind: net.kind, index: net.index });
}
export function connectionTiers(sim: Sim, type: ConnectionType): { lay: number; tiers: TierView[] } {
  return sim.view('connectionTiers', type);
}
export function fundingRounds(sim: Sim): FundingRoundView[] {
  return sim.view('fundingRounds');
}
export function currentRound(sim: Sim): string {
  return sim.view('currentRound');
}
export function modelDesigner(sim: Sim, model: ModelId): ModelDesignerView {
  return sim.view('modelDesigner', model);
}
export function tutorialView(sim: Sim): TutorialView | null {
  return sim.view('tutorialView');
}
export function activeTip(sim: Sim): TipView | null {
  return sim.view('activeTip');
}
export function companyView(sim: Sim): CompanyView {
  return sim.view('companyView');
}
export function cashView(sim: Sim): CashView | null {
  return sim.view('cashView');
}
export function growthView(sim: Sim): GrowthPoint[] {
  return sim.view('growthView');
}
export function benchmarks(sim: Sim): readonly Benchmark[] {
  return sim.view('benchmarks');
}
export function researchView(sim: Sim): ResearchView {
  return sim.view('researchView');
}
export function workforce(sim: Sim): WorkforceView {
  return sim.view('workforce');
}
export function slowestLink(sim: Sim): { links: LinkView[]; slowest: LinkView | null } {
  return sim.view('slowestLink');
}

// ---------------------------------------------------------------- views that need no game

/** A power or compute line's capacity: a lookup in its tier table. */
export function lineCapacity(line: LineEntity): { capacity: number; tier: string; name: string; unit: 'MW' | 'tok/s' } {
  const tier = tiersOf(line.type)[line.tier]!;
  return { capacity: tier.capacity, tier: tier.id, name: tier.name, unit: line.type === 'powerLine' ? 'MW' : 'tok/s' };
}

export function describeBuildingType(
  type: EntityType,
  model: ModelId = STARTING_MODELS[0]!,
  src: BlueprintSource = null,
  tier = 0,
): BuildingTypeView {
  return callRust('describeBuildingType', type, model, bp(src), tier);
}

export function buildingIo(type: MachineType, model: ModelId = STARTING_MODELS[0]!, src: BlueprintSource = null): BuildingIoView {
  return callRust('buildingIo', type, model, bp(src));
}

/** Rates at full speed with inputs never short: what a machine can do at best, per minute. */
export function maxRates(e: Entity, src: BlueprintSource): { in: Record<string, number>; out: Record<string, number> } | null {
  return callRust('maxRates', e, bp(src));
}

export function checkBlueprint(pieces: readonly PlacedPiece[]): BlueprintCheck {
  return callRust('checkBlueprint', pieces);
}
export function blueprintEffect(pieces: readonly PlacedPiece[]): BlueprintEffect {
  return callRust('blueprintEffect', pieces);
}
export function modelDesignerUnlocked(state: Pick<GameState, 'milestonesReached'>): boolean {
  return callRust('modelDesignerUnlocked', { milestonesReached: state.milestonesReached });
}

export function portsOf(m: Pick<MachineEntity, 'type' | 'x' | 'y' | 'dir'>): Port[] {
  return callRust('portsOf', { type: m.type, x: m.x, y: m.y, dir: m.dir });
}

export function humanName(id: number): string {
  return callRust('humanName', id);
}
export function ladderPosition(m: Pick<MachineEntity, 'type' | 'approver'>): LadderPosition | null {
  return callRust<{ ladder: LadderStep[]; index: number } | null>('ladderPosition', { type: m.type, approver: m.approver ?? false });
}

export function featureValue(state: GameState): number {
  return callRust('featureValue', lite(state));
}
export function hypeMultiple(state: GameState): number {
  return callRust('hypeMultiple', lite(state));
}

export function money(n: number): string {
  return callRust('money', n);
}
export function priceOf(type: EntityType, tier = 0): number {
  return callRust('priceOf', type, tier);
}

export function ownsUpgrade(state: GameState, id: string): boolean {
  return callRust('ownsUpgrade', lite(state), id);
}
export function upgradeSpeed(state: GameState, type: MachineType): number {
  return callRust('upgradeSpeed', lite(state), type);
}
export function upgradeSupply(state: GameState, type: MachineType): number {
  return callRust('upgradeSupply', lite(state), type);
}
export function bugStorage(state: GameState): number {
  return callRust('bugStorage', lite(state));
}
export function trashTakesBugs(state: GameState): boolean {
  return callRust('trashTakesBugs', lite(state));
}
export function bestTier(state: GameState, type: ConnectionType): number {
  return callRust('bestTier', lite(state), type);
}
export function tierOpen(state: GameState, type: ConnectionType, tier: number): boolean {
  return callRust('tierOpen', lite(state), type, tier);
}

export function isUnlocked(state: GameState, type: EntityType): boolean {
  return callRust('isUnlocked', lite(state), type);
}
export function unlockedTypes(state: GameState): EntityType[] {
  return callRust('unlockedTypes', lite(state));
}
export function newTutorial(): TutorialState {
  return callRust('newTutorial');
}
export function finishedTutorial(): TutorialState {
  return callRust('finishedTutorial');
}

/**
 * The seeded random number generator (mulberry32): the next number in [0, 1), advancing
 * `state.rng`, so saving and loading preserve the random sequence exactly.
 */
export function nextRandom(state: { rng: number }): number {
  const [value, rng] = callRust<[number, number]>('nextRandom', state.rng);
  state.rng = rng;
  return value;
}

// ---------------------------------------------------------------- sample games

export function basicLineActions(opts: BasicLineOptions = {}): Action[] {
  return callRust('basicLineActions', opts);
}
export function garageLineActions(opts: GarageLineOptions = {}): Action[] {
  return callRust('garageLineActions', opts);
}
export function seriesALineActions(): Action[] {
  return callRust('seriesALineActions');
}

function scenario(name: string, opts: object): Sim {
  return new Sim(newWasmSim(() => WasmSim.scenario(name, JSON.stringify(opts))));
}

/** The "first hour" line from the design doc, built and ready to run. */
export function basicLine(opts: BasicLineOptions = {}): Sim {
  return scenario('basicLine', opts);
}
/** The Garage: people only. */
export function garageLine(opts: GarageLineOptions = {}): Sim {
  return scenario('garageLine', opts);
}
/** The line a player has around Series A. */
export function seriesALine(seed = 42): Sim {
  return scenario('seriesALine', { seed });
}
/** Many copies of the Series A line, for the benchmark. */
export function bigFactory(seed: number, copies = 5): Sim {
  return scenario('bigFactory', { seed, copies });
}

// ---------------------------------------------------------------- throughput

export const TICKS_PER_MINUTE = TICKS_PER_SECOND * 60;

/**
 * Rolling averages of each machine's input and output, in items per minute. Samples the sim's
 * cumulative counters; lives outside the game state, so it never affects determinism or saves.
 */
export class FlowRates {
  private readonly r: WasmFlowRates;
  private sim: Sim | null = null;
  private last = -1;

  constructor(
    readonly windowTicks = TICKS_PER_MINUTE,
    readonly sampleEvery = TICKS_PER_SECOND,
  ) {
    requireSim();
    this.r = new WasmFlowRates(windowTicks, sampleEvery);
  }

  /** Call after every tick. */
  sample(sim: Sim): void {
    const tick = sim.state.tick;
    if (this.sim !== sim || tick < this.last) {
      this.r.reset();
      this.sim = sim;
    }
    this.last = tick;
    sim.sync();
    this.r.sample(sim.h);
  }

  /** Average rates over the last full window (or all history so far), or null without enough of it. */
  rates(sim: Sim, id: number): Rates | null {
    if (this.sim !== sim) return null;
    return JSON.parse(this.r.rates(id)) as Rates | null;
  }
}
