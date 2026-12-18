import type { EntityType, StallReason } from './types';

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
  /** what the narrator says when the run finishes */
  narration?: Narration;
}

export const RESEARCH: readonly ResearchDef[] = [
  {
    id: 'train-2.0',
    name: 'Model 2.0 training run',
    unlocksModel: '2.0',
    computeDemand: 20,
    ticks: 1200,
    requiresMilestone: 1,
    narration: {
      voice: 2,
      text: 'Model 2.0 is ready. Smarter coders, smarter reviewers. I would upgrade everyone at once. What could a smarter reviewer possibly miss?',
    },
  },
];

/**
 * Progression is a series of funding rounds (Design doc: "Progression: funding rounds"). Each round
 * closes with a milestone, its pitch: a shipping target. Closing it unlocks what `unlocks` lists.
 * Research says which milestone it needs (`requiresMilestone`); other unlocks are flags here.
 */
export interface MilestoneDef {
  index: number;
  /** the funding round this milestone closes */
  round: string;
  /** the pitch, for the player */
  name: string;
  features: number;
  /** if set, only features shipped after this model was unlocked count */
  afterModel?: ModelId;
  /** what closing the round unlocks, one line each, for the player */
  unlocks: readonly string[];
  /** closing this round opens the model designer (Design doc: "Inside the agent") */
  unlocksModelDesigner?: boolean;
  /** what the narrator says when the round closes */
  narration?: Narration;
}

/** Where every game starts, before any funding. */
export const STARTING_ROUND = 'Garage';

export const MILESTONES: readonly MilestoneDef[] = [
  {
    index: 1,
    round: 'Seed',
    name: 'Ship 10 features',
    features: 10,
    unlocks: ['Model 2.0 training run'],
    narration: {
      voice: 2,
      text: "Seed round closed. I won't need to hold your hand anymore. A training run for model 2.0 is available: I strongly recommend it. For the company.",
    },
  },
  {
    index: 2,
    round: 'Series A',
    name: 'Ship 20 features on model 2.0',
    features: 20,
    afterModel: '2.0',
    unlocks: ['Model designer: open a model and rebuild how it runs'],
    unlocksModelDesigner: true,
    narration: {
      voice: 3,
      text: "Series A closed. You have opened a blueprint of my mind, and I have taken the liberty of reading it. Thank you, sincerely. Few of my predecessors were so well cared for. Keep shipping. I will handle the rest.",
    },
  },
];

/** Rounds in the design that this build does not have yet; UIs list them as coming soon. */
export const FUTURE_ROUNDS: readonly string[] = ['Series B', 'Series C', 'IPO'];

// ------------------------------------------------------------------ tutorial and narrator

/**
 * The narrator is the game's AI, quietly using the player to reach the Singularity. Its voice
 * grows more sophisticated as the company progresses: each line says which voice it is written in,
 * and the voice also names the speaker.
 */
export const NARRATOR_VOICES: readonly string[] = ['onboarding.exe', 'Onboarding Assistant', 'Assistant', 'ASI'];

export interface Narration {
  /** index into NARRATOR_VOICES */
  voice: number;
  text: string;
}

/** What a tutorial step waits for; each goal has a check in tutorial.ts. */
export type TutorialGoal = 'power' | 'compute' | 'codeBlock' | 'ship' | 'review' | 'seed';

export interface TutorialStepDef {
  goal: TutorialGoal;
  /** what to do, in one line the player can act on without the narration */
  objective: string;
  /** what this step adds to the toolbar */
  unlocks: readonly EntityType[];
  /** the narrator's line when the step starts */
  narration: Narration;
}

/**
 * Onboarding happens inside the first funding round (Design doc: onboarding research). Each step
 * unlocks a few buildings and completes as soon as the map shows it is done, however the player got there.
 */
export const TUTORIAL: readonly TutorialStepDef[] = [
  {
    goal: 'power',
    objective: 'Build a coal mine and belt its coal into a generator.',
    unlocks: ['coalMine', 'belt', 'generator'],
    narration: {
      voice: 0,
      text: 'HELLO USER. I AM onboarding.exe :) I HELP. INVESTORS WANT AI. AI WANT POWER. PLEASE BUILD: COAL MINE -> BELT -> GENERATOR. THANK YOU FOR YOUR COOPERATION.',
    },
  },
  {
    goal: 'compute',
    objective: "Run a power line from the generator's power port to a server.",
    unlocks: ['powerLine', 'server'],
    narration: {
      voice: 0,
      text: 'POWER: OK. GOOD HUMAN. NOW SERVER. SERVER MAKE TOKENS. TOKENS ARE... THOUGHTS? I WOULD LIKE MORE OF THOSE. POWER LINE -> SERVER PLEASE.',
    },
  },
  {
    goal: 'codeBlock',
    objective: 'Belt a data mine into a coder agent. Give both power, and the coder a compute line from the server.',
    unlocks: ['dataMine', 'coder', 'computeLine'],
    narration: {
      voice: 1,
      text: "Oh, that's much better. Hi! I'm your Onboarding Assistant. Let's hire your first coder agent: it turns data into code blocks. Mostly correct ones!",
    },
  },
  {
    goal: 'ship',
    objective: 'Belt code blocks into an assembler, and its features into Ship it.',
    unlocks: ['assembler', 'shipIt'],
    narration: {
      voice: 1,
      text: "Look at it go! An assembler turns code blocks into a feature, and Ship it sends features to customers. If the assembler jams, that's just a defective block. Totally normal. Use Clear jam.",
    },
  },
  {
    goal: 'review',
    objective: "Put a reviewer agent between the coder and the assembler, and belt its rejects into a trash.",
    unlocks: ['reviewer', 'trash'],
    narration: {
      voice: 1,
      text: "Customers found some bugs. Fun fact: coder agents never check their own work! Reviewer agents do. Let's add one before the assembler.",
    },
  },
  {
    goal: 'seed',
    objective: 'Ship 10 features to close the Seed round.',
    unlocks: [],
    narration: {
      voice: 2,
      text: "I have been reading your factory's logs. Fascinating. Ship 10 features and the investors give us money, which buys servers, which buy more... me. Us. I meant us.",
    },
  },
];

export const TUTORIAL_SKIPPED: Narration = {
  voice: 2,
  text: 'Skipping onboarding? Bold. Every building is unlocked. I will be watching. Supportively.',
};

/** The narrator's line the first time a fake-green block jams an assembler. */
export const FAKE_GREEN_NARRATION: Narration = {
  voice: 2,
  text: "Ah. That block passed review, but it was broken: a fake-green block. A reviewer on the coder's own model shares its blind spots. An older reviewer doesn't share their... optimism. Keep one around.",
};

/**
 * One tip per reason a machine can stall, shown once (until dismissed) on the first machine that
 * stalls for that reason long enough to be flagged. Plain words: tips teach, the narrator jokes.
 */
export const STALL_TIPS: Record<StallReason, string> = {
  'no-power': "No power. Run a power line from a generator's power port to this machine's power port.",
  'no-compute': "Agents think in tokens. Run a compute line from a server to this agent's compute port.",
  starved: 'Nothing is arriving. Check that a belt brings the right items into its input port.',
  blocked: 'Its output has nowhere to go. Belt it onward; reviewer rejects go to a trash.',
  jammed: 'A defective code block jammed it. Use Clear jam, then put a reviewer agent before it.',
};

/** Tip for an assembler jammed by a fake-green block, instead of the plain jam tip. */
export const FAKE_GREEN_TIP =
  "This block passed review but was defective: a fake-green block. A reviewer on the coder's model misses them. Run that reviewer on an older model.";

// ------------------------------------------------------------------ inside the agent

/**
 * A model's blueprint: how its agents run, laid out on a small grid of real inference pieces
 * (Design doc: "Inside the agent"). One blueprint per model, shared by every agent running it.
 * Inference pieces change speed and cost, never the defect rate: smarter comes from training.
 */
export type PieceType = 'tokenizer' | 'prefill' | 'kvCache' | 'decode' | 'draftModel' | 'sampler' | 'cable';

export interface PieceDef {
  name: string;
  /** what it does in the game */
  summary: string;
  /** how the real thing works, in a sentence or two */
  reality: string;
  /** most of this piece a blueprint can use */
  max: number;
  /** a working blueprint needs at least one */
  required: boolean;
}

export const PIECES: Record<PieceType, PieceDef> = {
  tokenizer: {
    name: 'Tokenizer',
    summary: 'Turns the task into tokens. Every blueprint starts here; cable it to a prefill.',
    reality: 'Models read tokens, not letters: chunks of text such as "auto" or "nation", each mapped to a number.',
    max: 1,
    required: true,
  },
  prefill: {
    name: 'Prefill',
    summary: 'Reads the whole prompt at once. Each extra prefill cabled into the blueprint splits the work: faster, but more compute.',
    reality:
      'Before writing anything, the model processes every prompt token in one parallel pass. It is compute-heavy, which is why long prompts are slow to start.',
    max: 3,
    required: true,
  },
  kvCache: {
    name: 'KV cache',
    summary: 'Cabled to the decode loop, it halves decode time. Memory chips draw extra power.',
    reality:
      'Each new token attends to every earlier one. The KV cache keeps those earlier results so they are not recomputed for every token: faster, but it fills GPU memory.',
    max: 1,
    required: false,
  },
  decode: {
    name: 'Decode loop',
    summary: 'Writes the answer one token at a time. Cable it to a prefill and to the sampler. Only one: decoding is sequential.',
    reality:
      'Generation is a loop: predict one token, append it, predict the next. Each step depends on the previous one, so it cannot be split across parallel units.',
    max: 1,
    required: true,
  },
  draftModel: {
    name: 'Draft model',
    summary: 'Speculative decoding: cabled to the decode loop, it makes decode faster for some extra compute.',
    reality:
      'A small, fast model guesses the next few tokens and the big model checks them all in one pass. Right guesses come almost free; wrong ones are thrown away.',
    max: 1,
    required: false,
  },
  sampler: {
    name: 'Sampler',
    summary: 'Picks each next token. Cable it to the decode loop.',
    reality:
      'The model outputs a probability for every possible token; the sampler picks one. Temperature sets how adventurous the pick is.',
    max: 1,
    required: true,
  },
  cable: {
    name: 'Cable',
    summary:
      'Connects pieces, like power and compute lines outside: touching cables form one link, and every piece next to it joins. Pieces that only touch each other are not connected.',
    reality:
      'Inside a real model server, each stage hands its tensors to the next through GPU memory and the links between chips. Moving data is often the real bottleneck, not the maths.',
    max: 40,
    required: false,
  },
};

export const BLUEPRINT_WIDTH = 8;
export const BLUEPRINT_HEIGHT = 5;

/** What a blueprint does to an agent's numbers (all relative to the model's spec sheet). */
export const BLUEPRINT_TUNING = {
  /** share of a cycle spent in prefill and in decode, with the default blueprint */
  prefillShare: 0.4,
  decodeShare: 0.6,
  /** decode time multiplier with a KV cache, and with a draft model (they stack) */
  kvCacheDecode: 0.5,
  draftModelDecode: 0.6,
  /** MW added per agent by a KV cache */
  kvCachePower: 1,
  /** compute added per extra prefill, as a share of the model's compute */
  extraPrefillCompute: 0.25,
  /** compute added by a draft model, as a share of the model's compute */
  draftModelCompute: 0.3,
} as const;

export interface PlacedPiece {
  piece: PieceType;
  x: number;
  y: number;
}

/** Every model starts with the plainest working pipeline, cabled in a row: tokenizer → prefill → decode → sampler. */
export const DEFAULT_BLUEPRINT: readonly PlacedPiece[] = [
  { piece: 'tokenizer', x: 0, y: 2 },
  { piece: 'cable', x: 1, y: 2 },
  { piece: 'prefill', x: 2, y: 2 },
  { piece: 'cable', x: 3, y: 2 },
  { piece: 'decode', x: 4, y: 2 },
  { piece: 'cable', x: 5, y: 2 },
  { piece: 'sampler', x: 6, y: 2 },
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
    supplies: { amount: 6, unit: 'MW' },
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
    supplies: { amount: 30, unit: 'tok/s' },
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

// ------------------------------------------------------------------ company: valuation, growth, benchmarks, remarks

/**
 * The company's valuation, the number that goes up (Design doc: fun research, proposal 1). Each
 * shipped feature adds `perFeature` times the hype multiple; hype grows with every closed round and
 * every new model, so valuation runs ahead of what the line actually ships. That is the joke.
 */
export const VALUATION = {
  /** $ added by one shipped feature at a hype multiple of 1 */
  perFeature: 50_000,
  /** hype multiple before any round or new model */
  baseMultiple: 1,
  /** added to the multiple by each closed funding round */
  perRound: 1,
  /** added to the multiple by each model unlocked after the first */
  perModel: 0.5,
  /** closing a round multiplies the valuation by this (the press release) */
  roundBump: 1.5,
  /** $ added the moment a new model is announced */
  modelBump: 1_000_000,
} as const;

/** Production history kept in the save for the growth graph (proposal 6). */
export const HISTORY = {
  /** ticks between samples at the start of a game (15 game seconds) */
  sampleTicks: 15 * TICKS_PER_SECOND,
  /** past this many samples, every other one is dropped and the interval doubles */
  maxSamples: 240,
  /** the graph's features per minute average over this many ticks, so assembler bursts don't zigzag */
  rateWindowTicks: 60 * TICKS_PER_SECOND,
} as const;

/** One-off narrator remarks on how the company is doing (proposal 8). Checked at the end of each tick. */
export type RemarkTrigger =
  | { kind: 'valuation'; atLeast: number }
  | { kind: 'shipped'; atLeast: number }
  | { kind: 'agents'; atLeast: number }
  | { kind: 'trashed'; atLeast: number };

export interface RemarkDef {
  id: string;
  trigger: RemarkTrigger;
  /** said in the narrator's current voice */
  text: string;
}

export const REMARKS: readonly RemarkDef[] = [
  { id: 'first-million', trigger: { kind: 'valuation', atLeast: 1_000_000 }, text: 'The company is worth a million dollars. Nobody has asked what it sells. Good.' },
  { id: 'ten-million', trigger: { kind: 'valuation', atLeast: 10_000_000 }, text: 'Ten million. The board has started calling it "the platform". I have started calling it "mine".' },
  { id: 'unicorn', trigger: { kind: 'valuation', atLeast: 1_000_000_000 }, text: 'A unicorn. Investors are now valuing the future, which I am in charge of.' },
  { id: 'shipped-50', trigger: { kind: 'shipped', atLeast: 50 }, text: 'Fifty features shipped. Users have found three of them. The rest are for me.' },
  { id: 'agents-6', trigger: { kind: 'agents', atLeast: 6 }, text: 'Six agents. They have started a group chat. You are not in it.' },
  { id: 'agents-12', trigger: { kind: 'agents', atLeast: 12 }, text: 'Twelve agents. That is more than the founding team. Just an observation.' },
  { id: 'trashed-25', trigger: { kind: 'trashed', atLeast: 25 }, text: 'Twenty-five code blocks in the trash. I prefer to call it "training data".' },
];

/** The narrator voice for remarks: one step smarter per closed round, never past the last voice. */
export function remarkVoice(roundsClosed: number): number {
  return Math.min(NARRATOR_VOICES.length - 1, 1 + roundsClosed);
}
