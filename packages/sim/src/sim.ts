/**
 * The public face of the simulation. Every game rule runs in the Rust sim (crates/sim), loaded as
 * WebAssembly by `engine.ts`; this class wraps one game in the API the game and tests use.
 *
 * `sim.state` is a plain-JSON copy of the Rust state, refreshed after the sim changes. The copy is
 * patched in place, so objects in it (an entity, the company) stay the same objects across ticks.
 * Edits to it reach Rust only in sync mode (`syncStateWrites(true)`, used by the tests): the game
 * changes the world with `sim.queue(action)` only.
 */
import { MAP_HEIGHT, MAP_WIDTH, type ModelId } from './config';
import { callRust, newWasmSim, WasmSim } from './engine';
import type { Action, Entity, EntityType, GameState, LineType } from './types';
import type { NetworkInfo, ProductProgress, SimEvent } from './view-types';

export type { NetworkInfo, SimEvent } from './view-types';

export function createState(seed: number, width = MAP_WIDTH, height = MAP_HEIGHT): GameState {
  return callRust('createState', seed, width, height);
}

let syncWrites = false;

/**
 * Tests edit `sim.state` directly to set up a game. With sync on, every call into the sim first
 * sends such edits to Rust. Off by default: it costs a serialization per call.
 */
export function syncStateWrites(on: boolean): void {
  syncWrites = on;
}

type Json = null | boolean | number | string | Json[] | { [k: string]: Json };

/** Make `into` equal `from`, reusing `into`'s objects and arrays where the shapes match. */
function patch(into: Json, from: Json): Json {
  if (into === null || from === null || typeof into !== 'object' || typeof from !== 'object') return from;
  if (Array.isArray(into) !== Array.isArray(from)) return from;
  if (Array.isArray(into)) {
    const f = from as Json[];
    into.length = f.length;
    for (let i = 0; i < f.length; i++) into[i] = patch(into[i] ?? null, f[i]!);
    return into;
  }
  const f = from as Record<string, Json>;
  for (const k of Object.keys(into)) if (!(k in f)) delete into[k];
  for (const k of Object.keys(f)) into[k] = k in into ? patch(into[k]!, f[k]!) : f[k]!;
  return into;
}

export class Sim {
  /** The Rust game. */
  readonly h: WasmSim;
  private cache: GameState | null = null;
  /** `JSON.stringify(cache)` as last read from Rust (sync mode only). */
  private seen = '';
  private stale = true;

  constructor(game: GameState | WasmSim) {
    if (game instanceof WasmSim) this.h = game;
    else {
      this.h = newWasmSim(() => WasmSim.fromState(JSON.stringify(game)));
      this.cache = game;
      this.refresh();
    }
  }

  /**
   * A new game. With `tutorial`, it starts with onboarding: only the first step's buildings are
   * unlocked. With `campaign`, buildings unlock round by round (a tutorial game is always a campaign).
   * Without either, it is a sandbox: everything is buildable.
   */
  static create(seed: number, opts: { tutorial?: boolean; campaign?: boolean } = {}): Sim {
    return new Sim(newWasmSim(() => WasmSim.create(seed >>> 0, !!opts.tutorial, !!opts.campaign)));
  }

  /** Load a save, upgrading saves from older builds. */
  static deserialize(json: string): Sim {
    return new Sim(newWasmSim(() => WasmSim.deserialize(json)));
  }

  get state(): GameState {
    if (this.stale) this.refresh();
    return this.cache!;
  }

  serialize(): string {
    return JSON.stringify(this.state);
  }

  /** Read the state back from Rust into the cached copy. */
  private refresh(): void {
    const fresh = JSON.parse(this.h.state()) as GameState;
    this.cache = this.cache ? (patch(this.cache as unknown as Json, fresh as unknown as Json) as unknown as GameState) : fresh;
    this.stale = false;
    if (syncWrites) this.seen = JSON.stringify(this.cache);
  }

  /** Sync mode: send direct edits of `state` to Rust before it runs anything. */
  sync(): void {
    this.push();
  }

  private push(): void {
    if (!syncWrites || this.stale || !this.cache) return;
    const now = JSON.stringify(this.cache);
    if (now !== this.seen) {
      this.h.setState(now);
      this.seen = now;
    }
  }

  /** After the Rust state changed. In sync mode the copy is refreshed at once, so objects a
   * test holds from before keep tracking the game. */
  private changed(): void {
    if (syncWrites) this.refresh();
    else this.stale = true;
  }

  private call<T>(name: string, ...args: unknown[]): T {
    this.push();
    return JSON.parse(this.h.call(name, JSON.stringify(args))) as T;
  }

  // ---------------------------------------------------------------- time

  /** Queue a player action; it is applied at the start of the next tick. */
  queue(action: Action): void {
    this.push();
    this.h.queue(JSON.stringify(action));
    this.changed();
  }

  /** Apply queued actions immediately without advancing time (used for setting up layouts). */
  applyPending(): SimEvent[] {
    this.push();
    const events = JSON.parse(this.h.applyPending()) as SimEvent[];
    this.changed();
    return events;
  }

  run(ticks: number): SimEvent[] {
    this.push();
    const events = JSON.parse(this.h.run(ticks)) as SimEvent[];
    this.changed();
    return events;
  }

  /** Advance one tick. */
  step(): SimEvent[] {
    this.push();
    const events = JSON.parse(this.h.step()) as SimEvent[];
    this.changed();
    return events;
  }

  // ---------------------------------------------------------------- read-only queries

  entity(id: number): Entity | undefined {
    return this.state.entities[id];
  }

  entityAt(x: number, y: number, layer: 'building' | LineType = 'building'): Entity | undefined {
    const id = this.call<number | null>('entityAt', x, y, layer);
    return id === null ? undefined : this.state.entities[id];
  }

  networks(kind: LineType): NetworkInfo[] {
    return this.call('networks', kind);
  }

  networkOf(machineId: number, kind: LineType): NetworkInfo | undefined {
    return this.call<NetworkInfo | null>('networkOf', machineId, kind) ?? undefined;
  }

  /** The network of the power or compute line on cell (x, y), if there is one. */
  lineNetworkAt(x: number, y: number, kind: LineType): NetworkInfo | undefined {
    return this.call<NetworkInfo | null>('lineNetworkAt', x, y, kind) ?? undefined;
  }

  /** The compute network identified by a compute-line cell or a server cell. */
  computeNetworkAt(x: number, y: number): NetworkInfo | undefined {
    return this.call<NetworkInfo | null>('computeNetworkAt', x, y) ?? undefined;
  }

  /** Current speed multiplier (0..1) of a machine: the lowest ratio among the networks it needs. */
  machineSpeed(id: number): number {
    return this.call('machineSpeed', id);
  }

  /** Whether `type` fits with its top-left cell at (x, y): inside the map and on free cells of its layer. */
  canPlace(type: EntityType, x: number, y: number): { ok: boolean; reason?: string } {
    return this.call('canPlace', type, x, y);
  }

  /** Ids of every entity (buildings, belts, lines) with at least one cell in the rectangle, inclusive. */
  entitiesInRect(x0: number, y0: number, x1: number, y1: number): number[] {
    return this.call('entitiesInRect', x0, y0, x1, y1);
  }

  /** Whether the entities in the rectangle can shift by (dx, dy): in bounds, and only onto free cells or their own. */
  canMove(x0: number, y0: number, x1: number, y1: number, dx: number, dy: number): boolean {
    return this.call('canMove', x0, y0, x1, y1, dx, dy);
  }

  /**
   * Dry-run a move: whether it is allowed, and the belts and lines auto-reconnect would lay.
   * Used for the move preview; never changes this game.
   */
  previewMove(x0: number, y0: number, x1: number, y1: number, dx: number, dy: number): { ok: boolean; added: Entity[]; failed: boolean } {
    return this.call('previewMove', x0, y0, x1, y1, dx, dy);
  }

  /** Steps that an `undo` action can revert right now. */
  undoDepth(): number {
    return this.call('undoDepth');
  }

  /** Building and line types the player may place right now (the tutorial unlocks them step by step). */
  buildableTypes(): EntityType[] {
    return this.call('buildableTypes');
  }

  modelsUnlocked(): ModelId[] {
    return [...this.state.unlockedModels];
  }

  newestModel(): ModelId {
    return this.call('newestModel');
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
    product?: ProductProgress;
  } | null {
    return this.call('milestoneProgress');
  }

  availableResearch(): string[] {
    return this.call('availableResearch');
  }

  isComplete(): boolean {
    return this.call('isComplete');
  }

  /** A view or query of this game, by name (see `views.ts`). */
  view<T>(name: string, ...args: unknown[]): T {
    return this.call(name, ...args);
  }
}
