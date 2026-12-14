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


/**
 * How long (ticks) a machine must stay stalled for the same reason before UIs flag it. Waiting
 * briefly for the next item is normal on a healthy line, so starving needs longer to count.
 */
export const STALL_ALERT_TICKS = { jammed: 0, 'no-power': 0, 'no-compute': 0, blocked: 100, starved: 200 } as const;

/** How many undo steps the simulation remembers. */
export const UNDO_LIMIT = 100;

export type MachineType = 'coalMine' | 'generator' | 'dataMine' | 'server' | 'coder' | 'reviewer' | 'assembler' | 'shipIt' | 'trash';
type ItemKindName = 'coal' | 'data' | 'code' | 'feature';

/**
 * Buildings are data, like models: a new building is a new entry here (plus, only if it does
 * something new, a producer in stages/machines.ts). Agents take their power, compute, cycle and
 * inputs from their model's numbers for `agent`.
 */
export interface BuildingDef {
  name: string;
  /** what it does, for the build card */
  summary: string;
  size: number;
  /** MW drawn from its power network (0 = needs no power) */
  power: number;
  /** ticks per cycle at full speed; generators: ticks one piece of coal burns */
  cycleTicks: number;
  /** what it takes on its input ports and how many per cycle; `buffer` overrides the default buffer */
  input?: { kind: ItemKindName; perCycle: number; buffer?: number };
  /** what one cycle makes */
  output?: ItemKindName;
  agent?: AgentRole;
  /** what it supplies to its network while running */
  supplies?: { amount: number; unit: 'MW' | 'tok/s' };
  /** refuses defective code blocks, which jams its input belt */
  refusesDefective?: boolean;
  /** end of a line: `ship` counts features shipped, `destroy` takes anything */
  sink?: 'ship' | 'destroy';
  ports: readonly PortDef[];
}

const FEATURE_BLOCKS = 5;

export const BUILDINGS: Record<MachineType, BuildingDef> = {
  coalMine: {
    name: 'Coal mine',
    summary: 'Digs coal forever. Needs no power. Alternates between the belts on its output ports.',
    size: 2,
    power: 0,
    cycleTicks: 20,
    output: 'coal',
    ports: [
      { kind: 'out', x: 1, y: 0, side: 1 },
      { kind: 'out', x: 1, y: 1, side: 1 },
    ],
  },
  generator: {
    name: 'Generator',
    summary: 'Burns coal to power its network. Feed it coal on its input port and run a power line from its power port.',
    size: 2,
    power: 0,
    cycleTicks: 40,
    input: { kind: 'coal', perCycle: 1, buffer: 2 },
    supplies: { amount: 10, unit: 'MW' },
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'power', x: 1, y: 1, side: 1 },
    ],
  },
  dataMine: {
    name: 'Data mine',
    summary: 'Scrapes data for coder agents. Needs power.',
    size: 2,
    power: 1,
    cycleTicks: 10,
    output: 'data',
    ports: [
      { kind: 'out', x: 1, y: 0, side: 1 },
      { kind: 'out', x: 1, y: 1, side: 1 },
      { kind: 'power', x: 0, y: 0, side: 0 },
    ],
  },
  server: {
    name: 'Server',
    summary: 'Turns power into compute (tokens) for the agents on its compute network.',
    size: 2,
    power: 3,
    cycleTicks: 0,
    supplies: { amount: 40, unit: 'tok/s' },
    ports: [
      { kind: 'power', x: 0, y: 1, side: 2 },
      { kind: 'compute', x: 1, y: 1, side: 2 },
    ],
  },
  coder: {
    name: 'Coder agent',
    summary: 'An AI agent that turns data into code blocks. Some come out defective, so review them before they reach an assembler.',
    size: 1,
    power: 0,
    cycleTicks: 0,
    input: { kind: 'data', perCycle: 0 },
    output: 'code',
    agent: 'coder',
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'out', x: 0, y: 0, side: 1 },
      { kind: 'power', x: 0, y: 0, side: 0 },
      { kind: 'compute', x: 0, y: 0, side: 0 },
    ],
  },
  reviewer: {
    name: 'Reviewer agent',
    summary:
      'An AI agent that checks code blocks. Validated blocks leave by its output port; defective ones by its reject port, towards a trash.',
    size: 1,
    power: 0,
    cycleTicks: 0,
    input: { kind: 'code', perCycle: 1 },
    output: 'code',
    agent: 'reviewer',
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'out', x: 0, y: 0, side: 1 },
      { kind: 'reject', x: 0, y: 0, side: 2 },
      { kind: 'power', x: 0, y: 0, side: 0 },
      { kind: 'compute', x: 0, y: 0, side: 0 },
    ],
  },
  assembler: {
    name: 'Assembler',
    summary: `Builds a feature from ${FEATURE_BLOCKS} code blocks. A defective block jams it until you clear the jam.`,
    size: 3,
    power: 5,
    cycleTicks: 100,
    input: { kind: 'code', perCycle: FEATURE_BLOCKS },
    output: 'feature',
    refusesDefective: true,
    ports: [
      { kind: 'in', x: 0, y: 1, side: 3 },
      { kind: 'out', x: 2, y: 1, side: 1 },
      { kind: 'power', x: 0, y: 0, side: 3 },
    ],
  },
  shipIt: {
    name: 'Ship it',
    summary: 'Ships features. Each one counts towards the current milestone.',
    size: 2,
    power: 0,
    cycleTicks: 0,
    input: { kind: 'feature', perCycle: 0 },
    sink: 'ship',
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'in', x: 0, y: 1, side: 3 },
    ],
  },
  trash: {
    name: 'Trash',
    summary: 'Destroys whatever a belt brings it, from any side.',
    size: 1,
    power: 0,
    cycleTicks: 0,
    sink: 'destroy',
    ports: [
      { kind: 'in', x: 0, y: 0, side: 0 },
      { kind: 'in', x: 0, y: 0, side: 1 },
      { kind: 'in', x: 0, y: 0, side: 2 },
      { kind: 'in', x: 0, y: 0, side: 3 },
    ],
  },
};

/** Belts and lines: what the build card says about them. */
export const CONNECTIONS = {
  belt: { name: 'Belt', summary: 'Carries items one cell at a time in the direction it faces. Drag to lay a run.' },
  powerLine: {
    name: 'Power line',
    summary: 'Carries power. Touching power lines form one network; a machine joins it through its power port.',
  },
  computeLine: {
    name: 'Compute line',
    summary:
      'Carries tokens from servers to agents. Touching compute lines form one network; an agent joins it through its compute port.',
  },
} as const;
