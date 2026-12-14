/**
 * Every tunable number of the simulation lives here (Technical spec: "no magic constants").
 * Values are stored per tick; the UI converts to per second with TICKS_PER_SECOND.
 */

export const TICKS_PER_SECOND = 20;

export const MAP_WIDTH = 64;
export const MAP_HEIGHT = 64;

/** A machine's input buffer holds this many cycles' worth of input. */
export const INPUT_BUFFER_CYCLES = 2;

export type ModelId = string;
export type AgentRole = 'coder' | 'reviewer';

export interface AgentStats {
  cycleTicks: number;
  /** tok/s demanded on the compute network */
  compute: number;
  /** MW demanded on the power network */
  power: number;
}

export interface ModelDef {
  id: ModelId;
  /** Probability a code block comes out defective (drawn red). */
  defectRate: number;
  /** Hacks-the-tests quirk: extra probability of a fake-green block (defective, drawn as good). */
  fakeGreenRate: number;
  coder: AgentStats & { dataPerBlock: number };
  reviewer: AgentStats;
}

/**
 * Models are data, not branches: adding model 3.0 means adding an entry here
 * (and a research entry that unlocks it).
 */
export const MODELS: readonly ModelDef[] = [
  {
    id: '1.0',
    defectRate: 0.05,
    fakeGreenRate: 0,
    coder: { cycleTicks: 40, compute: 20, power: 1, dataPerBlock: 2 },
    reviewer: { cycleTicks: 10, compute: 10, power: 1 },
  },
  {
    id: '2.0',
    defectRate: 0.02,
    fakeGreenRate: 0.15,
    coder: { cycleTicks: 20, compute: 30, power: 1, dataPerBlock: 2 },
    reviewer: { cycleTicks: 10, compute: 10, power: 1 },
  },
];

export const STARTING_MODELS: readonly ModelId[] = ['1.0'];

export function getModel(id: ModelId): ModelDef {
  const m = MODELS.find((x) => x.id === id);
  if (!m) throw new Error(`Unknown model ${id}`);
  return m;
}

/** Order of models from oldest to newest, used by "upgrade". */
export function modelOrder(id: ModelId): number {
  return MODELS.findIndex((m) => m.id === id);
}

export const COAL_MINE = { size: 2, cycleTicks: 20 } as const;
export const GENERATOR = { size: 2, burnTicks: 40, supplyMW: 10, coalBuffer: 2 } as const;
export const DATA_MINE = { size: 2, cycleTicks: 10, power: 1 } as const;
export const SERVER = { size: 2, supplyTokS: 40, power: 3 } as const;
export const ASSEMBLER = { size: 3, blocksPerFeature: 5, cycleTicks: 100, power: 5 } as const;
export const SHIP_IT = { size: 2 } as const;
export const TRASH = { size: 1 } as const;
export const AGENT = { size: 1 } as const;

export interface TierDef {
  id: string;
  capacity: number;
}

/** Belt: one item per cell, moves 1 cell every `ticksPerCell` ticks (20/4 = 5 items/s). */
export const BELT_TIERS: readonly (TierDef & { ticksPerCell: number })[] = [
  { id: 'basic', capacity: 5, ticksPerCell: 4 },
];
export const POWER_LINE_TIERS: readonly TierDef[] = [{ id: 'simple', capacity: 100 }];
export const COMPUTE_LINE_TIERS: readonly TierDef[] = [{ id: 'simple', capacity: 200 }];

export interface ResearchDef {
  id: string;
  name: string;
  unlocksModel: ModelId;
  /** tok/s reserved on the chosen compute network while training */
  computeDemand: number;
  /** ticks of full-speed training */
  ticks: number;
  /** milestone index (1-based) that must be reached first */
  requiresMilestone: number;
}

export const RESEARCH: readonly ResearchDef[] = [
  {
    id: 'train-2.0',
    name: 'Model 2.0 training run',
    unlocksModel: '2.0',
    computeDemand: 20,
    ticks: 1200,
    requiresMilestone: 1,
  },
];

export interface MilestoneDef {
  index: number;
  name: string;
  features: number;
  /** if set, only features shipped after this model was unlocked count */
  afterModel?: ModelId;
}

export const MILESTONES: readonly MilestoneDef[] = [
  { index: 1, name: 'Ship 10 features', features: 10 },
  { index: 2, name: 'Ship 20 features on model 2.0', features: 20, afterModel: '2.0' },
];

/**
 * Where each building connects, on specific cells. Defined for a building facing east (dir 1);
 * rotating the building rotates its ports. (x, y) is the cell inside the footprint, `side` the
 * edge of that cell the port sits on: a belt or line must be on the neighbouring cell outside.
 * - in / out / reject: items, via belts (reject = the reviewer's second output)
 * - power / compute: the cell where a power or compute line plugs in
 */
export type PortKind = 'in' | 'out' | 'reject' | 'power' | 'compute';
export interface PortDef {
  kind: PortKind;
  x: number;
  y: number;
  /** 0 = north, 1 = east, 2 = south, 3 = west (for an east-facing building) */
  side: 0 | 1 | 2 | 3;
}

export const PORTS: Record<
  'coalMine' | 'generator' | 'dataMine' | 'server' | 'coder' | 'reviewer' | 'assembler' | 'shipIt' | 'trash',
  readonly PortDef[]
> = {
  coalMine: [
    { kind: 'out', x: 1, y: 0, side: 1 },
    { kind: 'out', x: 1, y: 1, side: 1 },
  ],
  generator: [
    { kind: 'in', x: 0, y: 0, side: 3 },
    { kind: 'power', x: 1, y: 1, side: 1 },
  ],
  dataMine: [
    { kind: 'out', x: 1, y: 0, side: 1 },
    { kind: 'out', x: 1, y: 1, side: 1 },
    { kind: 'power', x: 0, y: 0, side: 0 },
  ],
  server: [
    { kind: 'power', x: 0, y: 1, side: 2 },
    { kind: 'compute', x: 1, y: 1, side: 2 },
  ],
  coder: [
    { kind: 'in', x: 0, y: 0, side: 3 },
    { kind: 'out', x: 0, y: 0, side: 1 },
    { kind: 'power', x: 0, y: 0, side: 0 },
    { kind: 'compute', x: 0, y: 0, side: 0 },
  ],
  reviewer: [
    { kind: 'in', x: 0, y: 0, side: 3 },
    { kind: 'out', x: 0, y: 0, side: 1 },
    { kind: 'reject', x: 0, y: 0, side: 2 },
    { kind: 'power', x: 0, y: 0, side: 0 },
    { kind: 'compute', x: 0, y: 0, side: 0 },
  ],
  assembler: [
    { kind: 'in', x: 0, y: 1, side: 3 },
    { kind: 'out', x: 2, y: 1, side: 1 },
    { kind: 'power', x: 0, y: 0, side: 3 },
  ],
  shipIt: [
    { kind: 'in', x: 0, y: 0, side: 3 },
    { kind: 'in', x: 0, y: 1, side: 3 },
  ],
  trash: [
    { kind: 'in', x: 0, y: 0, side: 0 },
    { kind: 'in', x: 0, y: 0, side: 1 },
    { kind: 'in', x: 0, y: 0, side: 2 },
    { kind: 'in', x: 0, y: 0, side: 3 },
  ],
};

/** How many undo steps the simulation remembers. */
export const UNDO_LIMIT = 100;
