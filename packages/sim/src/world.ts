/**
 * The simulation's shared working context: the saved game state plus everything derived from it
 * (layout, networks) and the events of the current step. The stage and action modules all work on
 * a World; `Sim` is the public face that owns one.
 */
import { BUILDINGS, NARRATOR_VOICES, modelOrder, type ModelId, type Narration } from './config';
import { isLine, needsCompute, needsPower } from './entities';
import { computeStaffing, humanSpeed, type Staffing } from './humans';
import { buildLayout, type Layout } from './layout';
import { stageNetworks, trainingNetworkIndex } from './stages/networks';
import type { Entity, GameState, Item, LineType, MachineEntity } from './types';

export interface SimEvent {
  tick: number;
  level: 'info' | 'warn' | 'success';
  text: string;
  /** set when the narrator says it: the name of its current voice */
  speaker?: string;
}

export interface NetworkInfo {
  kind: LineType;
  index: number;
  supply: number;
  demand: number;
  capacity: number;
  ratio: number;
  /** machine ids attached to this network */
  machines: number[];
}

export class World {
  private cached: Layout | null = null;
  private staffed: Staffing | null = null;
  /** network supply ratios for this tick, set by stage 2 */
  nets: Record<LineType, NetworkInfo[]> = { powerLine: [], computeLine: [] };
  events: SimEvent[] = [];

  constructor(readonly state: GameState) {}

  layout(): Layout {
    return (this.cached ??= buildLayout(this.state));
  }

  /** Call after any change to what is where; the layout and networks are rebuilt on next use. */
  invalidate(): void {
    this.cached = null;
    this.staffed = null;
    this.nets = { powerLine: [], computeLine: [] };
  }

  /** Who has a seat at a desk (consultancies supply the seats). */
  staffing(): Staffing {
    return (this.staffed ??= computeStaffing(this.layout()));
  }

  emit(level: SimEvent['level'], text: string): void {
    this.events.push({ tick: this.state.tick, level, text });
  }

  /** The narrator says a line, in the voice it was written in. */
  narrate(n: Narration, level: SimEvent['level'] = 'info'): void {
    this.events.push({ tick: this.state.tick, level, text: n.text, speaker: NARRATOR_VOICES[n.voice] });
  }

  cell(x: number, y: number): number {
    return y * this.state.width + x;
  }

  inBounds(x: number, y: number): boolean {
    return x >= 0 && y >= 0 && x < this.state.width && y < this.state.height;
  }

  entityAt(x: number, y: number, layer: 'building' | LineType = 'building'): Entity | undefined {
    if (!this.inBounds(x, y)) return undefined;
    const id = this.layout()[layer][this.cell(x, y)]!;
    return id ? this.state.entities[id] : undefined;
  }

  networks(kind: LineType): NetworkInfo[] {
    if (this.nets[kind].length === 0 && this.layout().networks[kind].length > 0) stageNetworks(this, this.layout());
    return this.nets[kind];
  }

  networkOf(machineId: number, kind: LineType): NetworkInfo | undefined {
    const idx = this.layout().netOfMachine[kind].get(machineId);
    return idx === undefined ? undefined : this.networks(kind)[idx];
  }

  /** The compute network identified by a compute-line cell or a server cell. */
  computeNetworkAt(x: number, y: number): NetworkInfo | undefined {
    if (!this.inBounds(x, y)) return undefined;
    const idx = this.layout().netOfCell.computeLine[this.cell(x, y)]!;
    if (idx >= 0) return this.networks('computeLine')[idx];
    const b = this.entityAt(x, y);
    if (b && this.isMachine(b) && BUILDINGS[b.type].supplies?.unit === 'tok/s') return this.networkOf(b.id, 'computeLine');
    return undefined;
  }

  /** The compute network the training run draws on, or -1. */
  trainingNetwork(): number {
    return trainingNetworkIndex(this, this.layout());
  }

  /**
   * Speed multiplier (0..1): the lowest supply ratio among the networks the machine needs, times
   * how fast its human can go (no seat: 0; out of coffee: slower).
   */
  speedOf(m: MachineEntity): number {
    let speed = humanSpeed(this, m);
    if (needsPower(m.type)) speed = Math.min(speed, this.networkOf(m.id, 'powerLine')?.ratio ?? 0);
    if (needsCompute(m.type)) speed = Math.min(speed, this.networkOf(m.id, 'computeLine')?.ratio ?? 0);
    return speed;
  }

  isMachine(e: Entity | undefined): e is MachineEntity {
    return !!e && e.type !== 'belt' && !isLine(e.type);
  }

  newestModel(): ModelId {
    return [...this.state.unlockedModels].sort((a, b) => modelOrder(b) - modelOrder(a))[0]!;
  }

  /** Count an item into or out of a machine, for throughput rates. */
  count(m: MachineEntity, dir: 'in' | 'out', key: string, n = 1): void {
    const flow = (m.flow ??= { in: {}, out: {} });
    flow[dir][key] = (flow[dir][key] ?? 0) + n;
  }

  newItem(kind: Item['kind'], extra: Partial<Item> = {}): Item {
    this.state.stats.produced[kind] = (this.state.stats.produced[kind] ?? 0) + 1;
    return { id: this.state.nextId++, kind, ...extra };
  }
}
