import {
  BELT_TIERS,
  COMPUTE_LINE_TIERS,
  GENERATOR,
  MAP_HEIGHT,
  MAP_WIDTH,
  MILESTONES,
  MODELS,
  POWER_LINE_TIERS,
  RESEARCH,
  SERVER,
  STARTING_MODELS,
  getModel,
  modelOrder,
  type ModelId,
} from './config';
import {
  computeDemand,
  cycleTicks,
  inputCapacity,
  inputKind,
  inputPerCycle,
  isAgent,
  isLine,
  isSink,
  needsCompute,
  needsPower,
  powerDemand,
  sizeOf,
} from './entities';
import { DX, DY, opposite, rotateCW, sideCells, sideOf } from './grid';
import { nextRandom } from './rng';
import type {
  Action,
  BeltEntity,
  Dir,
  Entity,
  EntityType,
  GameState,
  Item,
  LineEntity,
  LineType,
  MachineEntity,
} from './types';

export interface SimEvent {
  tick: number;
  level: 'info' | 'warn' | 'success';
  text: string;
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

/** Everything derived from the layout. Rebuilt when the layout changes; never saved. */
interface Layout {
  building: Int32Array;
  powerLine: Int32Array;
  computeLine: Int32Array;
  belts: BeltEntity[];
  machines: MachineEntity[];
  networks: Record<LineType, { lines: number[]; machines: number[]; capacity: number }[]>;
  /** cell index -> network index per line layer (-1 = none) */
  netOfCell: Record<LineType, Int32Array>;
  /** machine id -> network index per line layer (-1 = none) */
  netOfMachine: Record<LineType, Map<number, number>>;
}

export function createState(seed: number, width = MAP_WIDTH, height = MAP_HEIGHT): GameState {
  return {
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
}

export class Sim {
  readonly state: GameState;
  private layout: Layout | null = null;
  private nets: Record<LineType, NetworkInfo[]> = { powerLine: [], computeLine: [] };
  private events: SimEvent[] = [];

  constructor(state: GameState) {
    this.state = state;
  }

  static create(seed: number): Sim {
    return new Sim(createState(seed));
  }

  serialize(): string {
    return JSON.stringify(this.state);
  }

  static deserialize(json: string): Sim {
    return new Sim(JSON.parse(json) as GameState);
  }

  /** Queue a player action; it is applied at the start of the next tick. */
  queue(action: Action): void {
    this.state.pending.push(action);
  }

  /** Apply queued actions immediately without advancing time (used for setting up layouts). */
  applyPending(): SimEvent[] {
    this.events = [];
    this.applyActions();
    return this.events;
  }

  run(ticks: number): SimEvent[] {
    const all: SimEvent[] = [];
    for (let i = 0; i < ticks; i++) all.push(...this.step());
    return all;
  }

  /** Advance one tick in the fixed order from the Technical spec. */
  step(): SimEvent[] {
    this.events = [];
    this.applyActions();
    const layout = this.getLayout();
    this.stageGeneration(layout);
    this.stageNetworks(layout);
    this.stageBelts(layout);
    this.stageMachines(layout);
    this.stageConsumption();
    this.state.tick++;
    return this.events;
  }

  // ---------------------------------------------------------------- queries

  entity(id: number): Entity | undefined {
    return this.state.entities[id];
  }

  entityAt(x: number, y: number, layer: 'building' | LineType = 'building'): Entity | undefined {
    if (!this.inBounds(x, y)) return undefined;
    const id = this.getLayout()[layer][this.cell(x, y)]!;
    return id ? this.state.entities[id] : undefined;
  }

  networks(kind: LineType): NetworkInfo[] {
    if (this.nets[kind].length === 0 && this.getLayout().networks[kind].length > 0) {
      this.stageNetworks(this.getLayout());
    }
    return this.nets[kind];
  }

  networkOf(machineId: number, kind: LineType): NetworkInfo | undefined {
    const idx = this.getLayout().netOfMachine[kind].get(machineId);
    return idx === undefined ? undefined : this.networks(kind)[idx];
  }

  /** Ids of every entity (buildings, belts, lines) with at least one cell in the rectangle, inclusive. */
  entitiesInRect(x0: number, y0: number, x1: number, y1: number): number[] {
    const [ax, bx] = [Math.min(x0, x1), Math.max(x0, x1)];
    const [ay, by] = [Math.min(y0, y1), Math.max(y0, y1)];
    const ids: number[] = [];
    for (const e of Object.values(this.state.entities)) {
      const size = sizeOf(e.type);
      if (e.x <= bx && e.x + size - 1 >= ax && e.y <= by && e.y + size - 1 >= ay) ids.push(e.id);
    }
    return ids;
  }

  /** Whether the entities in the rectangle can shift by (dx, dy): in bounds, and only onto free cells or their own. */
  canMove(x0: number, y0: number, x1: number, y1: number, dx: number, dy: number): boolean {
    const ids = this.entitiesInRect(x0, y0, x1, y1);
    if (ids.length === 0) return false;
    const moving = new Set(ids);
    const layout = this.getLayout();
    for (const id of ids) {
      const e = this.state.entities[id]!;
      const size = sizeOf(e.type);
      const layer = isLine(e.type) ? e.type : 'building';
      for (let oy = 0; oy < size; oy++) {
        for (let ox = 0; ox < size; ox++) {
          const x = e.x + ox + dx;
          const y = e.y + oy + dy;
          if (!this.inBounds(x, y)) return false;
          const occupant = layout[layer][this.cell(x, y)]!;
          if (occupant && !moving.has(occupant)) return false;
        }
      }
    }
    return true;
  }

  /** The network of the power or compute line on cell (x, y), if there is one. */
  lineNetworkAt(x: number, y: number, kind: LineType): NetworkInfo | undefined {
    if (!this.inBounds(x, y)) return undefined;
    const idx = this.getLayout().netOfCell[kind][this.cell(x, y)]!;
    return idx >= 0 ? this.networks(kind)[idx] : undefined;
  }

  /** The compute network identified by a compute-line cell or a server cell. */
  computeNetworkAt(x: number, y: number): NetworkInfo | undefined {
    if (!this.inBounds(x, y)) return undefined;
    const layout = this.getLayout();
    const idx = layout.netOfCell.computeLine[this.cell(x, y)]!;
    if (idx >= 0) return this.networks('computeLine')[idx];
    const b = this.entityAt(x, y);
    if (b && b.type === 'server') return this.networkOf(b.id, 'computeLine');
    return undefined;
  }

  /** Current speed multiplier (0..1) of a machine: the lowest ratio among the networks it needs. */
  machineSpeed(id: number): number {
    const m = this.state.entities[id];
    if (!m || m.type === 'belt' || isLine(m.type)) return 1;
    return this.speedOf(m as MachineEntity);
  }

  modelsUnlocked(): ModelId[] {
    return [...this.state.unlockedModels];
  }

  newestModel(): ModelId {
    return [...this.state.unlockedModels].sort((a, b) => modelOrder(b) - modelOrder(a))[0]!;
  }

  milestoneProgress(): { index: number; name: string; count: number; target: number } | null {
    const next = MILESTONES.find((m) => !this.state.milestonesReached.includes(m.index));
    if (!next) return null;
    const count = next.afterModel
      ? (this.state.stats.shippedSince[next.afterModel] ?? 0)
      : this.state.stats.shipped;
    return { index: next.index, name: next.name, count, target: next.features };
  }

  availableResearch(): string[] {
    return RESEARCH.filter(
      (r) =>
        !this.state.completedResearch.includes(r.id) &&
        this.state.milestonesReached.includes(r.requiresMilestone),
    ).map((r) => r.id);
  }

  isComplete(): boolean {
    return MILESTONES.every((m) => this.state.milestonesReached.includes(m.index));
  }

  // ---------------------------------------------------------------- helpers

  private cell(x: number, y: number): number {
    return y * this.state.width + x;
  }

  private inBounds(x: number, y: number): boolean {
    return x >= 0 && y >= 0 && x < this.state.width && y < this.state.height;
  }

  private emit(level: SimEvent['level'], text: string): void {
    this.events.push({ tick: this.state.tick, level, text });
  }

  private invalidate(): void {
    this.layout = null;
    this.nets = { powerLine: [], computeLine: [] };
  }

  private count(m: MachineEntity, dir: 'in' | 'out', key: string, n = 1): void {
    const flow = (m.flow ??= { in: {}, out: {} });
    flow[dir][key] = (flow[dir][key] ?? 0) + n;
  }

  private newItem(kind: Item['kind'], extra: Partial<Item> = {}): Item {
    this.state.stats.produced[kind] = (this.state.stats.produced[kind] ?? 0) + 1;
    return { id: this.state.nextId++, kind, ...extra };
  }

  private getLayout(): Layout {
    if (this.layout) return this.layout;
    const { width, height } = this.state;
    const n = width * height;
    const layout: Layout = {
      building: new Int32Array(n),
      powerLine: new Int32Array(n),
      computeLine: new Int32Array(n),
      belts: [],
      machines: [],
      networks: { powerLine: [], computeLine: [] },
      netOfCell: { powerLine: new Int32Array(n).fill(-1), computeLine: new Int32Array(n).fill(-1) },
      netOfMachine: { powerLine: new Map(), computeLine: new Map() },
    };
    const ids = Object.keys(this.state.entities)
      .map(Number)
      .sort((a, b) => a - b);
    for (const id of ids) {
      const e = this.state.entities[id]!;
      const size = sizeOf(e.type);
      const layer = isLine(e.type) ? e.type : 'building';
      for (let dy = 0; dy < size; dy++)
        for (let dx = 0; dx < size; dx++) layout[layer][this.cell(e.x + dx, e.y + dy)] = id;
      if (e.type === 'belt') layout.belts.push(e);
      else if (!isLine(e.type)) layout.machines.push(e as MachineEntity);
    }
    for (const kind of ['powerLine', 'computeLine'] as const) this.buildNetworks(layout, kind);
    this.layout = layout;
    return layout;
  }

  private buildNetworks(layout: Layout, kind: LineType): void {
    const { width, height } = this.state;
    const lines = layout[kind];
    const netOf = layout.netOfCell[kind];
    const tiers = kind === 'powerLine' ? POWER_LINE_TIERS : COMPUTE_LINE_TIERS;
    for (let c = 0; c < lines.length; c++) {
      if (!lines[c] || netOf[c]! >= 0) continue;
      const index = layout.networks[kind].length;
      const net = { lines: [] as number[], machines: [] as number[], capacity: Infinity };
      const stack = [c];
      netOf[c] = index;
      while (stack.length) {
        const cur = stack.pop()!;
        const line = this.state.entities[lines[cur]!] as LineEntity;
        net.lines.push(line.id);
        net.capacity = Math.min(net.capacity, tiers[line.tier]!.capacity);
        const x = cur % width;
        const y = (cur - x) / width;
        for (let d = 0; d < 4; d++) {
          const nx = x + DX[d]!;
          const ny = y + DY[d]!;
          if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
          const nc = ny * width + nx;
          if (lines[nc] && netOf[nc]! < 0) {
            netOf[nc] = index;
            stack.push(nc);
          }
        }
      }
      layout.networks[kind].push(net);
    }
    // A machine joins the lowest-index network of a line on or orthogonally next to its footprint.
    for (const m of layout.machines) {
      const size = sizeOf(m.type);
      let best = -1;
      for (let dy = -1; dy <= size; dy++) {
        for (let dx = -1; dx <= size; dx++) {
          const corner = (dx === -1 || dx === size) && (dy === -1 || dy === size);
          if (corner) continue;
          const x = m.x + dx;
          const y = m.y + dy;
          if (!this.inBounds(x, y)) continue;
          const idx = netOf[this.cell(x, y)]!;
          if (idx >= 0 && (best < 0 || idx < best)) best = idx;
        }
      }
      if (best >= 0) {
        layout.netOfMachine[kind].set(m.id, best);
        layout.networks[kind][best]!.machines.push(m.id);
      }
    }
  }

  private speedOf(m: MachineEntity): number {
    let speed = 1;
    if (needsPower(m.type)) speed = Math.min(speed, this.networkOf(m.id, 'powerLine')?.ratio ?? 0);
    if (needsCompute(m.type))
      speed = Math.min(speed, this.networkOf(m.id, 'computeLine')?.ratio ?? 0);
    return speed;
  }

  // ---------------------------------------------------------------- actions

  private applyActions(): void {
    const actions = this.state.pending;
    this.state.pending = [];
    for (const a of actions) this.applyAction(a);
  }

  private applyAction(a: Action): void {
    switch (a.kind) {
      case 'place': return this.place(a.type, a.x, a.y, a.dir ?? 1, a.model);
      case 'remove': return this.remove(a.x, a.y, a.layer);
      case 'rotate': {
        const e = this.entityAt(a.x, a.y);
        if (!e) return this.emit('warn', 'Nothing to rotate there.');
        e.dir = rotateCW(e.dir);
        this.invalidate();
        return;
      }
      case 'setModel': {
        const e = this.entityAt(a.x, a.y);
        if (!e || !isAgent(e.type)) return this.emit('warn', 'Only agents run models.');
        if (!this.state.unlockedModels.includes(a.model))
          return this.emit('warn', `Model ${a.model} is not available yet.`);
        (e as MachineEntity).model = a.model;
        return;
      }
      case 'upgrade': {
        const e = this.entityAt(a.x, a.y);
        if (!e || !isAgent(e.type)) return this.emit('warn', 'Only agents can be upgraded.');
        const m = e as MachineEntity;
        const next = this.nextModel(m.model!);
        if (!next) return this.emit('warn', `Model ${m.model} is already the smartest model ever created.`);
        m.model = next;
        return this.emit('info', `Upgraded ${m.type} to model ${next}.`);
      }
      case 'upgradeAll': {
        const newest = this.newestModel();
        let count = 0;
        for (const e of Object.values(this.state.entities)) {
          if (isAgent(e.type) && (e as MachineEntity).model !== newest) {
            (e as MachineEntity).model = newest;
            count++;
          }
        }
        return this.emit(
          'info',
          count ? `Upgraded ${count} agent(s) to model ${newest}. What could go wrong?` : 'Everything already runs the newest model.',
        );
      }
      case 'startTraining': return this.startTraining(a.research, a.x, a.y);
      case 'clearJam': return this.clearJam(a.x, a.y);
      case 'move': {
        if (a.dx === 0 && a.dy === 0) return;
        if (!this.canMove(a.x0, a.y0, a.x1, a.y1, a.dx, a.dy))
          return this.emit('warn', "Can't move there: it's blocked or off the map.");
        // Items on belts and in machine buffers travel with their entity.
        for (const id of this.entitiesInRect(a.x0, a.y0, a.x1, a.y1)) {
          const e = this.state.entities[id]!;
          e.x += a.dx;
          e.y += a.dy;
        }
        const t = this.state.training;
        if (t && this.inBounds(t.x, t.y)) {
          const [ax, bx] = [Math.min(a.x0, a.x1), Math.max(a.x0, a.x1)];
          const [ay, by] = [Math.min(a.y0, a.y1), Math.max(a.y0, a.y1)];
          // Keep the training run pointed at its network if the marked cell moved.
          if (t.x >= ax && t.x <= bx && t.y >= ay && t.y <= by) {
            t.x += a.dx;
            t.y += a.dy;
          }
        }
        this.invalidate();
        return;
      }
    }
  }

  private nextModel(current: ModelId): ModelId | undefined {
    const order = modelOrder(current);
    return MODELS.map((m) => m.id)
      .filter((id) => this.state.unlockedModels.includes(id) && modelOrder(id) > order)
      .sort((a, b) => modelOrder(a) - modelOrder(b))[0];
  }

  private place(type: EntityType, x: number, y: number, dir: Dir, model?: ModelId): void {
    const size = sizeOf(type);
    const layer = isLine(type) ? type : 'building';
    const layout = this.getLayout();
    for (let dy = 0; dy < size; dy++) {
      for (let dx = 0; dx < size; dx++) {
        if (!this.inBounds(x + dx, y + dy)) return this.emit('warn', 'Out of the map.');
        if (layout[layer][this.cell(x + dx, y + dy)]) return this.emit('warn', 'That space is taken.');
      }
    }
    const id = this.state.nextId++;
    let entity: Entity;
    if (type === 'belt') {
      entity = { id, type, x, y, dir, tier: 0, item: null, progress: 0 };
    } else if (isLine(type)) {
      entity = { id, type, x, y, dir, tier: 0 };
    } else {
      let agentModel: ModelId | undefined;
      if (isAgent(type)) {
        agentModel = model ?? this.newestModel();
        if (!this.state.unlockedModels.includes(agentModel))
          return this.emit('warn', `Model ${agentModel} is not available yet.`);
      }
      entity = {
        id,
        type,
        x,
        y,
        dir,
        ...(agentModel ? { model: agentModel } : {}),
        input: [],
        output: [],
        rejects: [],
        progress: 0,
        running: false,
        working: [],
        burn: 0,
        rr: 0,
        jammed: false,
      };
    }
    this.state.entities[id] = entity;
    this.invalidate();
  }

  private remove(x: number, y: number, layer?: 'building' | LineType): void {
    const layers = layer ? [layer] : (['building', 'computeLine', 'powerLine'] as const);
    for (const l of layers) {
      const e = this.entityAt(x, y, l);
      if (e) {
        delete this.state.entities[e.id];
        this.invalidate();
        return;
      }
    }
  }

  private startTraining(researchId: string, x: number, y: number): void {
    const r = RESEARCH.find((r) => r.id === researchId);
    if (!r) return this.emit('warn', `Unknown research ${researchId}.`);
    if (this.state.training) return this.emit('warn', 'A training run is already in progress.');
    if (this.state.completedResearch.includes(r.id)) return this.emit('warn', `${r.name} is already done.`);
    if (!this.state.milestonesReached.includes(r.requiresMilestone))
      return this.emit('warn', `${r.name} needs milestone ${r.requiresMilestone} first.`);
    if (!this.computeNetworkAt(x, y))
      return this.emit('warn', 'Pick a compute line or server to train on.');
    this.state.training = { research: r.id, x, y, progress: 0 };
    this.emit('info', `${r.name} started. Production will slow while the GPUs dream.`);
  }

  private clearJam(x: number, y: number): void {
    const e = this.entityAt(x, y);
    if (!e) return;
    const belts: BeltEntity[] = [];
    if (e.type === 'belt') belts.push(e);
    else if (e.type === 'assembler' || !isLine(e.type)) {
      const m = e as MachineEntity;
      const side = isSink(m.type) ? null : opposite(m.dir);
      for (const s of side === null ? ([0, 1, 2, 3] as Dir[]) : [side]) {
        for (const [cx, cy] of sideCells(m.x, m.y, sizeOf(m.type), s)) {
          const b = this.entityAt(cx, cy);
          if (b && b.type === 'belt' && b.item && b.dir === opposite(s)) belts.push(b);
        }
      }
    }
    for (const b of belts) {
      if (b.item) {
        b.item = null;
        b.progress = 0;
        this.state.stats.trashed++;
      }
    }
    if (e.type === 'assembler') (e as MachineEntity).jammed = false;
  }

  // ---------------------------------------------------------------- stage 1: extraction & generation

  private stageGeneration(layout: Layout): void {
    for (const m of layout.machines) {
      if (m.type === 'coalMine') {
        // Extractors need no power.
        this.advanceCycle(m, 1, () => [this.newItem('coal')]);
      } else if (m.type === 'generator') {
        if (m.burn <= 0 && m.input.length > 0) {
          m.input.shift();
          m.burn = GENERATOR.burnTicks;
        }
      }
    }
  }

  // ---------------------------------------------------------------- stage 2: network balancing

  private stageNetworks(layout: Layout): void {
    const ent = this.state.entities;
    const power: NetworkInfo[] = layout.networks.powerLine.map((n, index) => {
      let supply = 0;
      let demand = 0;
      for (const id of n.machines) {
        const m = ent[id] as MachineEntity;
        if (m.type === 'generator' && m.burn > 0) supply += GENERATOR.supplyMW;
        demand += powerDemand(m);
      }
      return this.netInfo('powerLine', index, n, supply, demand);
    });
    this.nets.powerLine = power;
    const trainingNet = this.state.training ? this.trainingNetworkIndex(layout) : -1;
    const trainingDemand = this.state.training
      ? RESEARCH.find((r) => r.id === this.state.training!.research)!.computeDemand
      : 0;
    this.nets.computeLine = layout.networks.computeLine.map((n, index) => {
      let supply = 0;
      let demand = index === trainingNet ? trainingDemand : 0;
      for (const id of n.machines) {
        const m = ent[id] as MachineEntity;
        if (m.type === 'server') {
          const pIdx = layout.netOfMachine.powerLine.get(m.id);
          const pRatio = pIdx === undefined ? 0 : power[pIdx]!.ratio;
          supply += SERVER.supplyTokS * pRatio;
        }
        demand += computeDemand(m);
      }
      return this.netInfo('computeLine', index, n, supply, demand);
    });
  }

  private netInfo(
    kind: LineType,
    index: number,
    n: { machines: number[]; capacity: number },
    supply: number,
    demand: number,
  ): NetworkInfo {
    const usable = Math.min(supply, n.capacity);
    const ratio = demand <= 0 ? 1 : Math.min(1, usable / demand);
    return { kind, index, supply, demand, capacity: n.capacity, ratio, machines: n.machines };
  }

  private trainingNetworkIndex(layout: Layout): number {
    const t = this.state.training!;
    if (!this.inBounds(t.x, t.y)) return -1;
    const idx = layout.netOfCell.computeLine[this.cell(t.x, t.y)]!;
    if (idx >= 0) return idx;
    const id = layout.building[this.cell(t.x, t.y)]!;
    const e = id ? this.state.entities[id] : undefined;
    if (e && e.type === 'server') return layout.netOfMachine.computeLine.get(e.id) ?? -1;
    return -1;
  }

  // ---------------------------------------------------------------- stage 3: belts

  private stageBelts(layout: Layout): void {
    for (const m of layout.machines) if (m.type === 'assembler') m.jammed = false;
    for (const b of layout.belts) {
      const tpc = BELT_TIERS[b.tier]!.ticksPerCell;
      if (b.item && b.progress < tpc) b.progress++;
    }
    const visited = new Set<number>();
    for (const b of layout.belts) this.advanceBelt(b, layout, visited);
  }

  private advanceBelt(b: BeltEntity, layout: Layout, visited: Set<number>): void {
    if (visited.has(b.id)) return;
    visited.add(b.id);
    if (!b.item || b.progress < BELT_TIERS[b.tier]!.ticksPerCell) return;
    const tx = b.x + DX[b.dir]!;
    const ty = b.y + DY[b.dir]!;
    if (!this.inBounds(tx, ty)) return;
    const tid = layout.building[this.cell(tx, ty)]!;
    if (!tid) return;
    const target = this.state.entities[tid]!;
    if (target.type === 'belt') {
      if (target.dir === opposite(b.dir)) return; // head-on belts never pass items
      if (target.item) this.advanceBelt(target, layout, visited);
      if (target.item) return;
      target.item = b.item;
      target.progress = 0;
      b.item = null;
      b.progress = 0;
      b.passed = (b.passed ?? 0) + 1;
      return;
    }
    const m = target as MachineEntity;
    const side = sideOf(m.x, m.y, sizeOf(m.type), b.x, b.y);
    if (side === null) return;
    if (this.accept(m, b.item, side)) {
      this.count(m, 'in', b.item.kind);
      b.item = null;
      b.progress = 0;
      b.passed = (b.passed ?? 0) + 1;
    }
  }

  /** A machine takes an item from a belt on `side`, or refuses it (the belt then waits: a jam). */
  private accept(m: MachineEntity, item: Item, side: Dir): boolean {
    if (m.type === 'trash') {
      this.state.stats.trashed++;
      return true;
    }
    if (m.type === 'shipIt') {
      if (item.kind !== 'feature') return false;
      this.ship();
      return true;
    }
    if (side !== opposite(m.dir)) return false;
    if (inputKind(m.type) !== item.kind) return false;
    if (m.type === 'assembler' && item.defective) {
      // The assembler refuses defective blocks, fake-green ones included: the line jams.
      m.jammed = true;
      if (!item.refused) {
        item.refused = true;
        this.emit(
          'warn',
          item.fakeGreen
            ? 'Assembler jammed on a block that passed review. Its tests seem to be... missing.'
            : 'Assembler jammed on a defective code block. Clear the jam.',
        );
      }
      return false;
    }
    if (m.input.length >= inputCapacity(m)) return false;
    m.input.push(item);
    return true;
  }

  private ship(): void {
    const s = this.state.stats;
    s.shipped++;
    for (const model of Object.keys(s.shippedSince)) s.shippedSince[model]!++;
  }

  // ---------------------------------------------------------------- stage 4: agents, assemblers, sinks

  private stageMachines(layout: Layout): void {
    for (const m of layout.machines) {
      switch (m.type) {
        case 'dataMine':
          this.advanceCycle(m, this.speedOf(m), () => [this.newItem('data')]);
          break;
        case 'coder':
          this.advanceCycle(m, this.speedOf(m), () => [this.codeBlock(m.model!)]);
          break;
        case 'reviewer':
          this.advanceCycle(m, this.speedOf(m), (consumed) => {
            const block = consumed[0]!;
            if (this.reviewerRejects(m.model!, block)) {
              this.state.stats.rejected++;
              m.rejects.push(block);
              return [];
            }
            return [{ ...block, validated: true }];
          });
          break;
        case 'assembler':
          this.advanceCycle(m, this.speedOf(m), () => [this.newItem('feature')]);
          break;
      }
    }
    for (const m of layout.machines) {
      this.pushOut(m, m.output, m.dir, layout, null);
      if (m.type === 'reviewer') this.pushOut(m, m.rejects, rotateCW(m.dir), layout, 'reject');
    }
  }

  private codeBlock(model: ModelId): Item {
    const def = getModel(model);
    const r = nextRandom(this.state);
    const defective = r < def.defectRate + def.fakeGreenRate;
    const fakeGreen = defective && r >= def.defectRate;
    if (defective) this.state.stats.defectiveProduced++;
    if (fakeGreen) this.state.stats.fakeGreenProduced++;
    return this.newItem('code', {
      model,
      ...(defective ? { defective: true } : {}),
      ...(fakeGreen ? { fakeGreen: true } : {}),
    });
  }

  /**
   * A reviewer rejects every normal defective block. It rejects a fake-green block
   * only when its model differs from the model of the coder that made it.
   */
  private reviewerRejects(reviewerModel: ModelId, block: Item): boolean {
    if (!block.defective) return false;
    if (!block.fakeGreen) return true;
    return block.model !== reviewerModel;
  }

  /**
   * Generic cycle: start when inputs are buffered and outputs are clear, progress by `speed`
   * per tick, produce when progress reaches the cycle length.
   */
  private advanceCycle(m: MachineEntity, speed: number, produce: (consumed: Item[]) => Item[]): void {
    if (!m.running) {
      const need = inputPerCycle(m);
      if (m.input.length < need || m.output.length > 0 || m.rejects.length > 0) return;
      m.working = m.input.splice(0, need);
      m.running = true;
      m.progress = 0;
    }
    m.progress += speed;
    if (m.progress >= cycleTicks(m)) {
      m.output.push(...produce(m.working));
      m.working = [];
      m.running = false;
      m.progress = 0;
    }
  }

  /** Move finished items onto empty belts on `side`, round-robin, never onto a belt pointing back in. */
  private pushOut(m: MachineEntity, items: Item[], side: Dir, layout: Layout, key: string | null): void {
    if (items.length === 0) return;
    const cells = sideCells(m.x, m.y, sizeOf(m.type), side);
    const belts: BeltEntity[] = [];
    for (const [cx, cy] of cells) {
      if (!this.inBounds(cx, cy)) continue;
      const id = layout.building[this.cell(cx, cy)]!;
      const e = id ? this.state.entities[id] : undefined;
      if (e && e.type === 'belt' && e.dir !== opposite(side)) belts.push(e);
    }
    if (belts.length === 0) return;
    for (let i = 0; i < belts.length && items.length > 0; i++) {
      const b = belts[(m.rr + i) % belts.length]!;
      if (b.item) continue;
      b.item = items.shift()!;
      b.progress = 0;
      this.count(m, 'out', key ?? b.item.kind);
      m.rr = (m.rr + i + 1) % belts.length;
      break;
    }
  }

  // ---------------------------------------------------------------- stage 5: consumption & training

  private stageConsumption(): void {
    for (const m of this.layout!.machines) if (m.type === 'generator' && m.burn > 0) m.burn--;

    const t = this.state.training;
    if (t) {
      const r = RESEARCH.find((r) => r.id === t.research)!;
      const idx = this.trainingNetworkIndex(this.layout!);
      const ratio = idx >= 0 ? this.nets.computeLine[idx]!.ratio : 0;
      t.progress += ratio;
      if (t.progress >= r.ticks) {
        this.state.training = null;
        this.state.completedResearch.push(r.id);
        if (!this.state.unlockedModels.includes(r.unlocksModel)) {
          this.state.unlockedModels.push(r.unlocksModel);
          this.state.stats.shippedSince[r.unlocksModel] = 0;
        }
        this.emit('success', `Model ${r.unlocksModel} is ready: the smartest model ever created.`);
      }
    }

    for (const ms of MILESTONES) {
      if (this.state.milestonesReached.includes(ms.index)) continue;
      const count = ms.afterModel
        ? this.state.stats.shippedSince[ms.afterModel]
        : this.state.stats.shipped;
      if (count !== undefined && count >= ms.features) {
        this.state.milestonesReached.push(ms.index);
        this.emit('success', `Milestone ${ms.index} reached: ${ms.name}.`);
      }
    }
  }
}

