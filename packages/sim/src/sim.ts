/**
 * The public face of the simulation. Game rules live in the modules it calls:
 * `actions.ts`, `move.ts` and `undo.ts` for player actions, `stages/*` for the tick.
 */
import { BUILDINGS, CASH, MAP_HEIGHT, MAP_WIDTH, MILESTONES, RESEARCH, STARTING_MODELS, type ModelId } from './config';
import { applyAction, canPlace } from './actions';
import { isLine } from './entities';
import { canMove, entitiesInRect } from './move';
import { stageBelts } from './stages/belts';
import { stageConsumption } from './stages/consumption';
import { stageGeneration } from './stages/generation';
import { stageMachines } from './stages/machines';
import { stageNetworks } from './stages/networks';
import type { Action, Entity, EntityType, GameState, LineType, MachineEntity } from './types';
import { newCompany } from './company';
import { finishedTutorial, newTutorial, unlockedTypes } from './tutorial';
import { UNDOABLE, UndoHistory } from './undo';
import { World, type NetworkInfo, type SimEvent } from './world';

export type { NetworkInfo, SimEvent } from './world';

export function createState(seed: number, width = MAP_WIDTH, height = MAP_HEIGHT): GameState {
  const state: Omit<GameState, 'company'> = {
    version: 1,
    tick: 0,
    width,
    height,
    rng: seed >>> 0,
    nextId: 1,
    entities: {},
    pending: [],
    unlockedModels: [...STARTING_MODELS],
    completedResearch: [],
    training: null,
    milestonesReached: [],
    upgrades: [],
    blueprints: {},
    tutorial: finishedTutorial(),
    stats: {
      produced: {},
      shipped: 0,
      shippedSince: {},
      trashed: 0,
      rejected: 0,
      fakeGreenProduced: 0,
      defectiveProduced: 0,
    },
  };
  return { ...state, company: newCompany(state as GameState) };
}

export class Sim {
  readonly state: GameState;
  private readonly w: World;
  private readonly history = new UndoHistory();

  constructor(state: GameState) {
    this.state = state;
    this.w = new World(state);
  }

  /**
   * A new game. With `tutorial`, it starts with onboarding: only the first step's buildings are
   * unlocked. With `campaign`, buildings unlock round by round (a tutorial game is always a campaign).
   * Without either, it is a sandbox: everything is buildable.
   */
  static create(seed: number, opts: { tutorial?: boolean; campaign?: boolean } = {}): Sim {
    const state = createState(seed);
    if (opts.tutorial) state.tutorial = newTutorial();
    if (opts.tutorial || opts.campaign) state.campaign = true;
    return new Sim(state);
  }

  serialize(): string {
    return JSON.stringify(this.state);
  }

  static deserialize(json: string): Sim {
    const state = JSON.parse(json) as GameState;
    state.blueprints ??= {}; // saves from before the model designer
    state.tutorial ??= finishedTutorial(); // saves from before the tutorial
    state.company ??= newCompany(state); // saves from before valuation and growth
    state.company.cash ??= CASH.start; // saves from before cash
    state.upgrades ??= []; // saves from before the Research view
    dropRetiredBuildings(state); // saves from before the people-based Garage
    return new Sim(state);
  }

  // ---------------------------------------------------------------- time

  /** Queue a player action; it is applied at the start of the next tick. */
  queue(action: Action): void {
    this.state.pending.push(action);
  }

  /** Apply queued actions immediately without advancing time (used for setting up layouts). */
  applyPending(): SimEvent[] {
    this.w.events = [];
    this.applyActions();
    return this.w.events;
  }

  run(ticks: number): SimEvent[] {
    const all: SimEvent[] = [];
    for (let i = 0; i < ticks; i++) all.push(...this.step());
    return all;
  }

  /** Advance one tick. The stage order is part of the contract (Technical spec): don't reorder it. */
  step(): SimEvent[] {
    const w = this.w;
    w.events = [];
    this.applyActions();
    const layout = w.layout();
    stageGeneration(w, layout);
    stageNetworks(w, layout);
    stageBelts(w, layout);
    stageMachines(w, layout);
    stageConsumption(w);
    this.state.tick++;
    return w.events;
  }

  private applyActions(): void {
    const actions = this.state.pending;
    this.state.pending = [];
    for (const a of actions) {
      if (a.kind === 'undo') this.history.undo(this.w);
      else if (UNDOABLE.has(a.kind)) this.history.record(this.w, a, () => applyAction(this.w, a));
      else applyAction(this.w, a);
    }
  }

  // ---------------------------------------------------------------- read-only queries

  entity(id: number): Entity | undefined {
    return this.state.entities[id];
  }

  entityAt(x: number, y: number, layer: 'building' | LineType = 'building'): Entity | undefined {
    return this.w.entityAt(x, y, layer);
  }

  networks(kind: LineType): NetworkInfo[] {
    return this.w.networks(kind);
  }

  networkOf(machineId: number, kind: LineType): NetworkInfo | undefined {
    return this.w.networkOf(machineId, kind);
  }

  /** The network of the power or compute line on cell (x, y), if there is one. */
  lineNetworkAt(x: number, y: number, kind: LineType): NetworkInfo | undefined {
    if (!this.w.inBounds(x, y)) return undefined;
    const idx = this.w.layout().netOfCell[kind][this.w.cell(x, y)]!;
    return idx >= 0 ? this.networks(kind)[idx] : undefined;
  }

  /** The compute network identified by a compute-line cell or a server cell. */
  computeNetworkAt(x: number, y: number): NetworkInfo | undefined {
    return this.w.computeNetworkAt(x, y);
  }

  /** Current speed multiplier (0..1) of a machine: the lowest ratio among the networks it needs. */
  machineSpeed(id: number): number {
    const m = this.state.entities[id];
    if (!m || m.type === 'belt' || isLine(m.type)) return 1;
    return this.w.speedOf(m as MachineEntity);
  }

  /** Whether `type` fits with its top-left cell at (x, y): inside the map and on free cells of its layer. */
  canPlace(type: EntityType, x: number, y: number): { ok: boolean; reason?: string } {
    return canPlace(this.w, type, x, y);
  }

  /** Ids of every entity (buildings, belts, lines) with at least one cell in the rectangle, inclusive. */
  entitiesInRect(x0: number, y0: number, x1: number, y1: number): number[] {
    return entitiesInRect(this.w, x0, y0, x1, y1);
  }

  /** Whether the entities in the rectangle can shift by (dx, dy): in bounds, and only onto free cells or their own. */
  canMove(x0: number, y0: number, x1: number, y1: number, dx: number, dy: number): boolean {
    return canMove(this.w, x0, y0, x1, y1, dx, dy);
  }

  /**
   * Dry-run a move on a copy of the state: whether it is allowed, and the belts and lines
   * auto-reconnect would lay. Used for the move preview; never touches this sim.
   */
  previewMove(x0: number, y0: number, x1: number, y1: number, dx: number, dy: number): { ok: boolean; added: Entity[]; failed: boolean } {
    if (!this.canMove(x0, y0, x1, y1, dx, dy)) return { ok: false, added: [], failed: false };
    const copy = new Sim({ ...(JSON.parse(JSON.stringify(this.state)) as GameState), pending: [] });
    copy.queue({ kind: 'move', x0, y0, x1, y1, dx, dy });
    const events = copy.applyPending();
    const firstNew = this.state.nextId;
    const added = Object.values(copy.state.entities).filter((e) => e.id >= firstNew);
    return { ok: true, added, failed: events.some((e) => e.level === 'warn') };
  }

  /** Steps that an `undo` action can revert right now. */
  undoDepth(): number {
    return this.history.depth;
  }

  /** Building and line types the player may place right now (the tutorial unlocks them step by step). */
  buildableTypes(): EntityType[] {
    return unlockedTypes(this.state);
  }

  modelsUnlocked(): ModelId[] {
    return [...this.state.unlockedModels];
  }

  newestModel(): ModelId {
    return this.w.newestModel();
  }

  /**
   * The pitch of the next funding round to close, or null when every round in this build is closed:
   * its price, and the model it needs trained first, if any.
   */
  milestoneProgress(): {
    index: number;
    round: string;
    name: string;
    price: number;
    requiresModel?: ModelId;
    modelReady: boolean;
  } | null {
    const next = MILESTONES.find((m) => !this.state.milestonesReached.includes(m.index));
    if (!next) return null;
    return {
      index: next.index,
      round: next.round,
      name: next.name,
      price: next.price,
      ...(next.requiresModel ? { requiresModel: next.requiresModel } : {}),
      modelReady: !next.requiresModel || this.state.unlockedModels.includes(next.requiresModel),
    };
  }

  availableResearch(): string[] {
    return RESEARCH.filter(
      (r) => !this.state.completedResearch.includes(r.id) && this.state.milestonesReached.includes(r.requiresMilestone),
    ).map((r) => r.id);
  }

  isComplete(): boolean {
    return MILESTONES.every((m) => this.state.milestonesReached.includes(m.index));
  }
}

/**
 * Old saves may hold buildings this build no longer has (the consultancy, ticket board and
 * developer desk made way for universities, product owners and offices), and items of kinds it
 * no longer has. Drop them, so the save still loads.
 */
function dropRetiredBuildings(state: GameState): void {
  for (const [id, e] of Object.entries(state.entities)) {
    if (e.type !== 'belt' && !isLine(e.type) && !(e.type in BUILDINGS)) delete state.entities[id];
    else if (e.type === 'belt' && e.item && (e.item.kind as string) === 'ticket') e.item.kind = 'story';
  }
}
