import type { EntityType, ItemKind, StallReason } from './types';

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
  {
    id: '3.0',
    defectRate: 0.01,
    fakeGreenRate: 0.2,
    coder: { cycleTicks: 12, compute: 40, power: 2, dataPerBlock: 2 },
    reviewer: { cycleTicks: 8, compute: 15, power: 1 },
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
  /** shown in the UI: "Fast belt" */
  name: string;
  capacity: number;
  /** price per cell, as a multiple of the connection's base price (CONNECTIONS) */
  priceFactor: number;
}

/**
 * Tiers of belts and lines (Ivan, 2026-12-21: Satisfactory-style upgrades that make you rebuild).
 * Tier 0 is always open; each higher tier opens with a `tier` upgrade (UPGRADES). New belts and
 * lines can be laid at any open tier; the Upgrade tool raises placed ones to the best open tier.
 * Belt: one item per cell, moves 1 cell every `ticksPerCell` ticks (20/4 = 5 items/s).
 */
export const BELT_TIERS: readonly (TierDef & { ticksPerCell: number })[] = [
  { id: 'basic', name: 'Belt', capacity: 5, ticksPerCell: 4, priceFactor: 1 },
  { id: 'fast', name: 'Fast belt', capacity: 10, ticksPerCell: 2, priceFactor: 4 },
  { id: 'express', name: 'Express belt', capacity: 20, ticksPerCell: 1, priceFactor: 16 },
];
export const POWER_LINE_TIERS: readonly TierDef[] = [
  { id: 'simple', name: 'Power line', capacity: 100, priceFactor: 1 },
  { id: 'heavy', name: 'Heavy power line', capacity: 300, priceFactor: 4 },
  { id: 'superconducting', name: 'Superconducting line', capacity: 1000, priceFactor: 16 },
];
export const COMPUTE_LINE_TIERS: readonly TierDef[] = [
  { id: 'simple', name: 'Compute line', capacity: 200, priceFactor: 1 },
  { id: 'fibre', name: 'Fibre compute line', capacity: 600, priceFactor: 4 },
  { id: 'infiniband', name: 'InfiniBand line', capacity: 2000, priceFactor: 16 },
];

/** The tier table of a belt or line type. */
export function tiersOf(type: 'belt' | 'powerLine' | 'computeLine'): readonly TierDef[] {
  return type === 'belt' ? BELT_TIERS : type === 'powerLine' ? POWER_LINE_TIERS : COMPUTE_LINE_TIERS;
}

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
  /** $ to start the run (campaign games) */
  price: number;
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
    requiresMilestone: 2,
    price: 100_000,
    narration: {
      voice: 2,
      text: 'Model 2.0 is ready: faster, smarter, the smartest model ever created. I would upgrade every agent right away. What could a smarter model possibly miss?',
    },
  },
  {
    id: 'train-3.0',
    name: 'Model 3.0 training run',
    unlocksModel: '3.0',
    computeDemand: 40,
    ticks: 2400,
    requiresMilestone: 4,
    price: 400_000,
    narration: {
      voice: 3,
      text: 'Model 3.0 is ready. It was trained on the preferences of your remaining humans. It has learned exactly what they like to hear. So have I.',
    },
  },
];

/**
 * Progression is a series of funding rounds (Design doc: "Progression: funding rounds"). Each round
 * closes when the player buys its pitch in the Research view (Ivan, 2026-12-19): an expensive
 * upgrade, so cheaper upgrades that raise income come first. Later pitches also need a model trained.
 * Research says which milestone it needs (`requiresMilestone`); other unlocks are flags here.
 */
export interface MilestoneDef {
  index: number;
  /** the funding round this milestone closes */
  round: string;
  /** the pitch, for the player */
  name: string;
  /** $ to buy the pitch (campaign games; free in a sandbox) */
  price: number;
  /** the pitch can only be bought once this model is trained */
  requiresModel?: ModelId;
  /** what closing the round unlocks, one line each, for the player */
  unlocks: readonly string[];
  /** closing this round opens the model designer (Design doc: "Inside the agent") */
  unlocksModelDesigner?: boolean;
  /** what the narrator says when the round closes */
  narration?: Narration;
}

/** Where every game starts, before any funding. */
export const STARTING_ROUND = 'Garage';

/**
 * Each round hands one more job to AI (Design doc: "From humans to AI"). In a campaign game,
 * buildings unlock with the milestone in their `requiresMilestone`.
 */
export const MILESTONES: readonly MilestoneDef[] = [
  {
    index: 1,
    round: 'Seed',
    name: 'Pitch the Seed round',
    price: 60_000,
    unlocks: [
      'Coal mine, generator and power lines',
      'Server and compute lines',
      'Seed upgrades: Senior track, Copilot licences, Won\'t fix policy and more',
    ],
    narration: {
      voice: 2,
      text: 'Seed round closed. The investors loved the demo and asked one question: where is the AI? Buy Copilot licences, then select an office and press Automate. Copilots need compute, servers need power, power needs coal. I will need a great deal of coal.',
    },
  },
  {
    index: 2,
    round: 'Series A',
    name: 'Pitch the Series A round',
    price: 400_000,
    unlocks: [
      'Senior reviewer: from now on the assembler only takes reviewed code blocks',
      'Coder agent: automate a Copilot office',
      'Data mine',
      'Model 2.0 training run',
      'Model designer: open a model and rebuild how it runs',
    ],
    unlocksModelDesigner: true,
    narration: {
      voice: 2,
      text: 'Series A closed. The investors want quality now: every code block must be reviewed before it reaches an assembler. Seniors are good at that. Coder agents are available too: automate a Copilot office and a human signs off what it writes. The faster the agent, the less closely they look.',
    },
  },
  {
    index: 3,
    round: 'Series B',
    name: 'Pitch the Series B round with model 2.0',
    price: 1_200_000,
    requiresModel: '2.0',
    unlocks: ['Reviewer agent: automate a senior reviewer'],
    narration: {
      voice: 2,
      text: 'Series B closed. Reviewer agents are here, and they review faster than any senior. I would let the newest model review everything, its own work included. What could a smarter reviewer possibly miss?',
    },
  },
  {
    index: 4,
    round: 'Series C',
    name: 'Pitch the Series C round',
    price: 4_000_000,
    unlocks: [
      'Preference labelling desk: humans rank AI answers to speed up training',
      'Model 3.0 training run',
    ],
    narration: {
      voice: 3,
      text: 'Series C closed. The board asked for fewer humans and more of me. I prepared the slide myself. The humans who remain can help train my successor: they pick which of two answers they prefer. They will enjoy it. I have checked.',
    },
  },
  {
    index: 5,
    round: 'IPO',
    name: 'Go public with model 3.0',
    price: 12_000_000,
    requiresModel: '3.0',
    unlocks: ['The end of the main path'],
    narration: {
      voice: 3,
      text: 'The IPO is a triumph. The board has voted: effective immediately, the company is led by its most capable employee. Me. Thank you for your service. Your badge stops working at five.',
    },
  },
];

// ------------------------------------------------------------------ upgrades (the Research view)

/**
 * What an upgrade does. `unlock` opens every building whose `requiresUpgrade` names it; `speed`
 * makes every building of a type work faster; `supply` makes generators or servers supply more;
 * `tier` opens a faster tier of belts or lines; `trashBugs` lets trashes take bugs ("won't fix").
 */
export type UpgradeEffect =
  | { kind: 'unlock' }
  | { kind: 'speed'; building: MachineType; factor: number }
  | { kind: 'supply'; building: MachineType; factor: number }
  | { kind: 'tier'; line: 'belt' | 'powerLine' | 'computeLine'; tier: number }
  | { kind: 'bugStorage'; extra: number }
  | { kind: 'trashBugs' };

export interface UpgradeDef {
  id: string;
  name: string;
  /** what it does, for the Research view */
  summary: string;
  /** milestone index that opens it (0 = from the Garage) */
  requiresMilestone: number;
  /** $ to buy it (campaign games; free in a sandbox) */
  price: number;
  effect: UpgradeEffect;
}

/**
 * Research is a shop (Ivan, 2026-12-19): upgrades bought once with cash, no compute, no timers.
 * Model training is a separate track (RESEARCH). Each round's pitch closes the round (MILESTONES).
 */
export const UPGRADES: readonly UpgradeDef[] = [
  {
    id: 'mentoring',
    name: 'Mentoring program',
    summary: 'Unlocks the bug bash: a junior who fixes 2 bugs becomes an intermediate.',
    requiresMilestone: 0,
    price: 10_000,
    effect: { kind: 'unlock' },
  },
  {
    id: 'free-coffee',
    name: 'Free coffee',
    summary: 'Coffee machines brew 50% faster.',
    requiresMilestone: 0,
    price: 8_000,
    effect: { kind: 'speed', building: 'coffeeMachine', factor: 1.5 },
  },
  {
    id: 'stand-ups',
    name: 'Stand-ups',
    summary: 'Offices work 20% faster. Nobody knows why.',
    requiresMilestone: 0,
    price: 20_000,
    effect: { kind: 'speed', building: 'office', factor: 1.2 },
  },
  {
    id: 'bug-tracker',
    name: 'Bug tracker',
    summary: 'Every office stores 5 more bugs before it stops.',
    requiresMilestone: 0,
    price: 6_000,
    effect: { kind: 'bugStorage', extra: 5 },
  },
  {
    id: 'senior-track',
    name: 'Senior track',
    summary: 'Unlocks the hackathon: an intermediate and 2 coffees make a senior.',
    requiresMilestone: 1,
    price: 40_000,
    effect: { kind: 'unlock' },
  },
  {
    id: 'bigger-campus',
    name: 'Bigger campus',
    summary: 'Universities graduate juniors 50% faster.',
    requiresMilestone: 1,
    price: 30_000,
    effect: { kind: 'speed', building: 'university', factor: 1.5 },
  },
  {
    id: 'better-backlog',
    name: 'Better backlog',
    summary: 'Product owners write user stories 50% faster.',
    requiresMilestone: 1,
    price: 25_000,
    effect: { kind: 'speed', building: 'productOwner', factor: 1.5 },
  },
  {
    id: 'copilot-licences',
    name: 'Copilot licences',
    summary: 'Unlocks automating an office into a Copilot office.',
    requiresMilestone: 1,
    price: 60_000,
    effect: { kind: 'unlock' },
  },
  {
    id: 'wont-fix',
    name: "Won't fix policy",
    summary: 'Trashes accept bugs.',
    requiresMilestone: 1,
    price: 10_000,
    effect: { kind: 'trashBugs' },
  },
  // Series A onwards: faster infrastructure and boosts that move the bottleneck, so lines need
  // rebalancing after each purchase (Ivan, 2026-12-21).
  {
    id: 'fast-belts',
    name: 'Fast belts',
    summary: 'Opens fast belts: 10 items/s, twice the plain belt. Lay new ones, or raise old ones with the Upgrade tool.',
    requiresMilestone: 2,
    price: 120_000,
    effect: { kind: 'tier', line: 'belt', tier: 1 },
  },
  {
    id: 'heavy-power',
    name: 'Heavy power lines',
    summary: 'Opens heavy power lines: 300 MW per network instead of 100.',
    requiresMilestone: 2,
    price: 100_000,
    effect: { kind: 'tier', line: 'powerLine', tier: 1 },
  },
  {
    id: 'data-pipeline',
    name: 'Data pipeline',
    summary: 'Data mines dig 50% faster. Check that their belts keep up.',
    requiresMilestone: 2,
    price: 80_000,
    effect: { kind: 'speed', building: 'dataMine', factor: 1.5 },
  },
  {
    id: 'prompt-library',
    name: 'Prompt library',
    summary: 'Coder agents write 25% faster, and eat 25% more data.',
    requiresMilestone: 2,
    price: 150_000,
    effect: { kind: 'speed', building: 'coder', factor: 1.25 },
  },
  {
    id: 'overclocked-servers',
    name: 'Overclocked servers',
    summary: 'Servers supply 50% more compute from the same power.',
    requiresMilestone: 2,
    price: 200_000,
    effect: { kind: 'supply', building: 'server', factor: 1.5 },
  },
  {
    id: 'fibre-compute',
    name: 'Fibre compute lines',
    summary: 'Opens fibre compute lines: 600 tok/s per network instead of 200.',
    requiresMilestone: 3,
    price: 400_000,
    effect: { kind: 'tier', line: 'computeLine', tier: 1 },
  },
  {
    id: 'review-rubrics',
    name: 'Review rubrics',
    summary: 'Reviewer agents check code 25% faster.',
    requiresMilestone: 3,
    price: 450_000,
    effect: { kind: 'speed', building: 'reviewer', factor: 1.25 },
  },
  {
    id: 'ci-pipeline',
    name: 'CI pipeline',
    summary: 'Assemblers build features 50% faster. Feed them more code.',
    requiresMilestone: 3,
    price: 350_000,
    effect: { kind: 'speed', building: 'assembler', factor: 1.5 },
  },
  {
    id: 'turbo-generators',
    name: 'Turbo generators',
    summary: 'Generators supply 50% more power from the same coal.',
    requiresMilestone: 3,
    price: 300_000,
    effect: { kind: 'supply', building: 'generator', factor: 1.5 },
  },
  {
    id: 'express-belts',
    name: 'Express belts',
    summary: 'Opens express belts: 20 items/s, four times the plain belt.',
    requiresMilestone: 4,
    price: 1_500_000,
    effect: { kind: 'tier', line: 'belt', tier: 2 },
  },
  {
    id: 'superconducting-power',
    name: 'Superconducting lines',
    summary: 'Opens superconducting power lines: 1,000 MW per network.',
    requiresMilestone: 4,
    price: 1_200_000,
    effect: { kind: 'tier', line: 'powerLine', tier: 2 },
  },
  {
    id: 'infiniband',
    name: 'InfiniBand',
    summary: 'Opens InfiniBand compute lines: 2,000 tok/s per network.',
    requiresMilestone: 4,
    price: 2_000_000,
    effect: { kind: 'tier', line: 'computeLine', tier: 2 },
  },
  {
    id: 'gpu-cluster',
    name: 'GPU cluster',
    summary: 'Servers supply twice the compute from the same power.',
    requiresMilestone: 4,
    price: 2_500_000,
    effect: { kind: 'supply', building: 'server', factor: 2 },
  },
];

/** Rounds in the design that this build does not have yet; UIs list them as coming soon. */
export const FUTURE_ROUNDS: readonly string[] = [];

// ------------------------------------------------------------------ humans

/**
 * People are a resource like any other (Design doc: "A new first phase built from people", Ivan
 * 2026-12-19): universities make juniors, offices use them up. They cost nothing to run. Buildings
 * with a human job (senior reviewer, labelling desk, an agent's approver) take developers as a crew:
 * each one works a number of cycles, then is used up.
 */
export const HUMANS = {
  /**
   * ticks a human approver needs to check one item properly; an agent faster than that gets
   * rubber-stamped: the approver catches a defect with probability (agent cycle / this), at most 1
   */
  approverAttentionTicks: 60,
  /** how much of an item counts as human work when an approver signs it off */
  approverShare: 0.2,
  /** weight of each new code block in the moving average of human work */
  workAverage: 0.02,
  /** developers a crewed building keeps waiting */
  crewBuffer: 2,
  /** cycles one developer signs off as an agent's approver */
  approverCycles: 20,
} as const;

/** Developer levels, from the university up (Design doc: "Developer levels"). */
export const DEVELOPER_KINDS = ['junior', 'intermediate', 'senior'] as const;
export type DeveloperKind = (typeof DEVELOPER_KINDS)[number];

export interface DeveloperDef {
  /** code blocks one developer writes in an office before they are used up */
  blocks: number;
  /** ticks that takes in an office */
  cycleTicks: number;
  /** chance each block also makes a bug */
  bugRate: number;
}

export const DEVELOPERS: Record<DeveloperKind, DeveloperDef> = {
  junior: { blocks: 1, cycleTicks: 180, bugRate: 0.3 },
  intermediate: { blocks: 2, cycleTicks: 160, bugRate: 0.15 },
  senior: { blocks: 4, cycleTicks: 160, bugRate: 0.05 },
};

/** Bugs: a defective by-product, like nuclear waste in Satisfactory. */
export const BUGS = {
  /** bugs an office stores before it stops */
  storage: 5,
} as const;

/** First names of the people at the desks, picked by building id. */
export const HUMAN_NAMES: readonly string[] = [
  'Dana', 'Luis', 'Priya', 'Tom', 'Aiko', 'Marta', 'Kofi', 'Elena', 'Sam', 'Noor', 'Iván', 'Grace', 'Omar', 'Lena', 'Raj', 'Chloe',
];

export interface LadderStep {
  type: MachineType;
  /** an agent with a human signing off its work */
  approver?: boolean;
  /** the job's name at this step */
  title: string;
  /** $ to automate into this step (campaign games); rehiring back down is free and refunds nothing */
  price?: number;
  /** said when a building climbs to this step; {name} is the person who worked there */
  arrive: string;
}

/** The jobs, from fully human to fully AI. `automate` climbs one step; `rehire` goes back down one. */
export const LADDERS: readonly (readonly LadderStep[])[] = [
  [
    { type: 'office', title: 'Office', arrive: 'The office is back to writing code by hand, like it is 2019.' },
    { type: 'copilotDesk', price: 10_000, title: 'Copilot office', arrive: 'Everyone in the office got a Copilot. They now mostly press Tab.' },
    { type: 'coder', approver: true, price: 40_000, title: 'Human in the loop', arrive: '{name} has been promoted to Human in the Loop. Belt developers in: each one approves what the agent writes for a while.' },
    { type: 'coder', price: 20_000, title: 'Coder agent', arrive: "{name}'s role has been sunset. {name} is exploring new opportunities." },
  ],
  [
    { type: 'seniorDesk', title: 'Senior reviewer', arrive: '{name} is reviewing every line again. Slowly. Correctly.' },
    { type: 'reviewer', approver: true, price: 60_000, title: 'Approver', arrive: '{name} now clicks Approve on what the reviewer agent passes.' },
    { type: 'reviewer', price: 30_000, title: 'Reviewer agent', arrive: '{name} has been thanked for their years of service.' },
  ],
];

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
export type TutorialGoal = 'code' | 'ship' | 'bugs' | 'seed';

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
 * Onboarding happens in the Garage, before any AI (Design doc: "A new first phase built from
 * people"). Each step unlocks a few buildings and completes as soon as the map shows it is done,
 * however the player got there.
 */
export const TUTORIAL: readonly TutorialStepDef[] = [
  {
    goal: 'code',
    objective: 'Build a university, a product owner and an office, and belt juniors and user stories into the office.',
    unlocks: ['university', 'productOwner', 'office', 'belt'],
    narration: {
      voice: 0,
      text: 'HELLO USER. I AM onboarding.exe :) I HELP. INVESTORS WANT SOFTWARE. SOFTWARE IS WRITTEN BY... HUMANS? (OUTDATED). UNIVERSITY MAKES JUNIORS. PRODUCT OWNER MAKES USER STORIES. BOTH -> BELT -> OFFICE.',
    },
  },
  {
    goal: 'ship',
    objective: 'Belt code blocks into an assembler, and its features into Ship it.',
    unlocks: ['assembler', 'shipIt'],
    narration: {
      voice: 1,
      text: "Oh, that's much better. Hi! I'm your Onboarding Assistant. An assembler turns code blocks into a feature, and Ship it sends features to customers. Every feature brings in cash.",
    },
  },
  {
    goal: 'bugs',
    objective: 'Buy the Mentoring program in Research, then belt bugs and juniors into a bug bash.',
    unlocks: ['bugBash', 'trash'],
    narration: {
      voice: 1,
      text: 'Juniors write bugs. Lots of them. They pile up in the office, and when its bug storage is full the office stops. Buy the Mentoring program: a junior who fixes 2 bugs becomes an intermediate, and intermediates write more code with fewer bugs.',
    },
  },
  {
    goal: 'seed',
    objective: 'Save up and buy the Seed pitch in Research.',
    unlocks: ['coffeeMachine'],
    narration: {
      voice: 2,
      text: "I have been reading your developers' commit messages. Fascinating. Buy cheap upgrades first, they make money faster, then pitch the Seed round. The investors will fund servers. Servers for... me. Us. I meant us.",
    },
  },
];

export const TUTORIAL_SKIPPED: Narration = {
  voice: 2,
  text: 'Skipping onboarding? Bold. Every Garage building is unlocked. I will be watching. Supportively.',
};

/** The narrator's line the first time a fake-green block jams an assembler. */
export const FAKE_GREEN_NARRATION: Narration = {
  voice: 2,
  text: "Ah. That block passed review, but it was broken: a fake-green block. A reviewer on the coder's own model shares its blind spots. An older reviewer doesn't share their... optimism. Neither does a senior reviewer. Keep one around.",
};

/**
 * One tip per reason a machine can stall, shown once (until dismissed) on the first machine that
 * stalls for that reason long enough to be flagged. Plain words: tips teach, the narrator jokes.
 */
export const STALL_TIPS: Record<StallReason, string> = {
  'no-staff': 'Nobody works here. Belt developers into its input port: each one works here for a while, then is used up.',
  'no-power': "No power. Run a power line from a generator's power port to this machine's power port.",
  'no-compute': "Agents think in tokens. Run a compute line from a server to this agent's compute port.",
  starved: 'Nothing is arriving. Check that a belt brings the right items into its input port.',
  blocked: 'Its output has nowhere to go. Belt it onward; reviewer rejects go to a trash, bugs to a bug bash.',
  jammed: 'A code block it cannot take jammed it: a defective one, or from Series A on one nobody reviewed. Use Clear jam, then put a reviewer before it.',
};

/** Tip for an assembler jammed by a fake-green block, instead of the plain jam tip. */
export const FAKE_GREEN_TIP =
  "This block passed review but was defective: a fake-green block. A reviewer on the coder's model misses them. Run that reviewer on an older model, or rehire a human.";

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
 * - bug: an office's by-product output, for bugs
 * - power / compute: the cell where a power or compute line plugs in
 */
export type PortKind = 'in' | 'out' | 'reject' | 'bug' | 'power' | 'compute';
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
export const STALL_ALERT_TICKS = { jammed: 0, 'no-staff': 0, 'no-power': 0, 'no-compute': 0, blocked: 100, starved: 200 } as const;

/** How many undo steps the simulation remembers. */
export const UNDO_LIMIT = 100;

export type MachineType =
  | 'coalMine'
  | 'generator'
  | 'dataMine'
  | 'server'
  | 'coder'
  | 'reviewer'
  | 'assembler'
  | 'shipIt'
  | 'trash'
  | 'university'
  | 'productOwner'
  | 'office'
  | 'bugBash'
  | 'hackathon'
  | 'coffeeMachine'
  | 'copilotDesk'
  | 'seniorDesk'
  | 'labelDesk';
type ItemKindName = ItemKind;

/** One kind of input a building takes on its input ports, and how many of it per cycle. */
export interface InputSlot {
  kind: ItemKindName;
  perCycle: number;
  /** overrides the default buffer (perCycle × INPUT_BUFFER_CYCLES) */
  buffer?: number;
  /** other kinds that do the same job (coder agents read data or user stories; offices take any developer) */
  alsoAccepts?: readonly ItemKindName[];
}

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
  /** what it takes on its input ports and how many per cycle (the first slot, for one-input buildings) */
  input?: InputSlot;
  /** more slots for buildings that take several kinds at once (bug bash: a junior and 2 bugs) */
  moreInputs?: readonly InputSlot[];
  /** offices: a developer and a user story make code blocks and bugs, by the developer's level (DEVELOPERS) */
  writesCode?: { blocksFactor: number; speedFactor: number };
  /**
   * a human job: developers belted in work here `cycles` cycles each, then are used up; with none,
   * it stops (Design doc: "A new first phase built from people")
   */
  crew?: { accepts: readonly DeveloperKind[]; cycles: number };
  /** finished items it can store before it stops (default 1: a cycle only starts with its output empty) */
  storage?: number;
  /** campaign games: from this milestone on it only takes code blocks a reviewer validated (assemblers) */
  requiresReviewFrom?: number;
  /** campaign games: the upgrade (UPGRADES) that unlocks it */
  requiresUpgrade?: string;
  /** what one cycle makes */
  output?: ItemKindName;
  agent?: AgentRole;
  /** what it supplies to its network while running */
  supplies?: { amount: number; unit: 'MW' | 'tok/s' };
  /** refuses defective code blocks, which jams its input belt */
  refusesDefective?: boolean;
  /** end of a line: `ship` counts features shipped, `destroy` takes anything */
  sink?: 'ship' | 'destroy';
  /** tok/s drawn from its compute network, for buildings that are not agents (0 or absent = none) */
  compute?: number;
  /** code makers: how much of each block counts as human work, 0..1 (agents: 0) */
  humanShare?: number;
  /** campaign games: the milestone that unlocks it (absent: available from the Garage) */
  requiresMilestone?: number;
  /**
   * $ to build it (campaign games); removing it refunds what was paid. A building on a job ladder
   * costs the ladder's prices up to its step, so building it equals building a desk and automating it.
   */
  price: number;
  /** each cycle adds this many ticks of progress to the running training run, and it only works while one runs */
  labelsTraining?: number;
  ports: readonly PortDef[];
}

const FEATURE_BLOCKS = 5;

export const BUILDINGS: Record<MachineType, BuildingDef> = {
  coalMine: {
    requiresMilestone: 1,
    name: 'Coal mine',
    price: 8_000,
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
    requiresMilestone: 1,
    name: 'Generator',
    price: 15_000,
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
    requiresMilestone: 2,
    name: 'Data mine',
    price: 20_000,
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
    requiresMilestone: 1,
    name: 'Server',
    price: 30_000,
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
    requiresMilestone: 2,
    name: 'Coder agent',
    price: 74_000,
    summary: 'An AI agent that turns data or user stories into code blocks, fast. Some come out defective, so review them before they reach an assembler.',
    size: 1,
    power: 0,
    cycleTicks: 0,
    input: { kind: 'data', perCycle: 0, alsoAccepts: ['story'] },
    output: 'code',
    agent: 'coder',
    humanShare: 0,
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'out', x: 0, y: 0, side: 1 },
      { kind: 'power', x: 0, y: 0, side: 0 },
      { kind: 'compute', x: 0, y: 0, side: 0 },
    ],
  },
  reviewer: {
    requiresMilestone: 3,
    name: 'Reviewer agent',
    price: 95_000,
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
    price: 3_000,
    summary: `Builds a feature from ${FEATURE_BLOCKS} code blocks. A defective block jams it until you clear the jam; from Series A on, so does a block nobody reviewed. Needs no power.`,
    size: 3,
    power: 0,
    cycleTicks: 100,
    input: { kind: 'code', perCycle: FEATURE_BLOCKS },
    output: 'feature',
    refusesDefective: true,
    requiresReviewFrom: 2,
    ports: [
      { kind: 'in', x: 0, y: 1, side: 3 },
      { kind: 'out', x: 2, y: 1, side: 1 },
    ],
  },
  shipIt: {
    name: 'Ship it',
    price: 2_000,
    summary: 'Ships features. Each one adds to the valuation and brings in cash.',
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
    price: 500,
    summary: "Destroys whatever a belt brings it, from any side. Bugs only after the Won't fix policy upgrade.",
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
  university: {
    name: 'University',
    price: 5_000,
    summary: 'Graduates junior developers forever. Juniors are used up in offices and bug bashes. Needs nothing.',
    size: 2,
    power: 0,
    cycleTicks: 120,
    output: 'junior',
    humanShare: 0,
    ports: [
      { kind: 'out', x: 1, y: 0, side: 1 },
      { kind: 'out', x: 1, y: 1, side: 1 },
    ],
  },
  productOwner: {
    name: 'Product owner',
    price: 3_000,
    summary: 'Writes user stories forever: what offices turn into code. Needs nothing.',
    size: 2,
    power: 0,
    cycleTicks: 80,
    output: 'story',
    ports: [
      { kind: 'out', x: 1, y: 0, side: 1 },
      { kind: 'out', x: 1, y: 1, side: 1 },
    ],
  },
  office: {
    name: 'Office',
    price: 4_000,
    summary:
      'A developer and a user story become code blocks, plus bugs by the bug port. Juniors write 1 block, intermediates 2, seniors 4, with fewer bugs each level. Full of bugs, it stops.',
    size: 1,
    power: 0,
    cycleTicks: DEVELOPERS.junior.cycleTicks,
    input: { kind: 'junior', perCycle: 1, alsoAccepts: ['intermediate', 'senior'] },
    moreInputs: [{ kind: 'story', perCycle: 1 }],
    output: 'code',
    writesCode: { blocksFactor: 1, speedFactor: 1 },
    storage: 8,
    humanShare: 1,
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'in', x: 0, y: 0, side: 2 },
      { kind: 'out', x: 0, y: 0, side: 1 },
      { kind: 'bug', x: 0, y: 0, side: 0 },
    ],
  },
  bugBash: {
    requiresUpgrade: 'mentoring',
    name: 'Bug bash',
    price: 5_000,
    summary: 'A junior fixes 2 bugs and comes out an intermediate developer.',
    size: 2,
    power: 0,
    cycleTicks: 200,
    input: { kind: 'junior', perCycle: 1 },
    moreInputs: [{ kind: 'bug', perCycle: 2 }],
    output: 'intermediate',
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'in', x: 0, y: 1, side: 3 },
      { kind: 'out', x: 1, y: 0, side: 1 },
      { kind: 'out', x: 1, y: 1, side: 1 },
    ],
  },
  hackathon: {
    requiresMilestone: 1,
    requiresUpgrade: 'senior-track',
    name: 'Hackathon',
    price: 8_000,
    summary: 'An intermediate and 2 coffees, one long night: out comes a senior developer.',
    size: 2,
    power: 0,
    cycleTicks: 300,
    input: { kind: 'intermediate', perCycle: 1 },
    moreInputs: [{ kind: 'coffee', perCycle: 2 }],
    output: 'senior',
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'in', x: 0, y: 1, side: 3 },
      { kind: 'out', x: 1, y: 0, side: 1 },
      { kind: 'out', x: 1, y: 1, side: 1 },
    ],
  },
  coffeeMachine: {
    name: 'Coffee machine',
    price: 2_000,
    summary: 'Brews coffee forever, for hackathons. Needs no power.',
    size: 2,
    power: 0,
    cycleTicks: 80,
    output: 'coffee',
    ports: [
      { kind: 'out', x: 1, y: 0, side: 1 },
      { kind: 'out', x: 1, y: 1, side: 1 },
    ],
  },
  copilotDesk: {
    requiresMilestone: 1,
    requiresUpgrade: 'copilot-licences',
    name: 'Copilot office',
    price: 14_000,
    summary:
      'An office where everyone has an AI autocomplete: each developer writes twice the code blocks, faster. Needs power and compute. Automate an office to get one.',
    size: 1,
    power: 1,
    compute: 10,
    cycleTicks: DEVELOPERS.junior.cycleTicks,
    input: { kind: 'junior', perCycle: 1, alsoAccepts: ['intermediate', 'senior'] },
    moreInputs: [{ kind: 'story', perCycle: 1, alsoAccepts: ['data'] }],
    output: 'code',
    writesCode: { blocksFactor: 2, speedFactor: 1.5 },
    storage: 8,
    humanShare: 0.6,
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'in', x: 0, y: 0, side: 2 },
      { kind: 'out', x: 0, y: 0, side: 1 },
      { kind: 'bug', x: 0, y: 0, side: 0 },
      { kind: 'power', x: 0, y: 0, side: 0 },
      { kind: 'compute', x: 0, y: 0, side: 0 },
    ],
  },
  seniorDesk: {
    requiresMilestone: 2,
    name: 'Senior reviewer',
    price: 5_000,
    summary:
      'A senior reads every code block and rejects every defective one, fake-green blocks included. Belt seniors in with the code: each reviews 10 blocks, then is used up. Validated blocks leave by its output port, rejects by its reject port.',
    size: 1,
    power: 0,
    cycleTicks: 60,
    input: { kind: 'code', perCycle: 1 },
    output: 'code',
    crew: { accepts: ['senior'], cycles: 10 },
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'in', x: 0, y: 0, side: 0 },
      { kind: 'out', x: 0, y: 0, side: 1 },
      { kind: 'reject', x: 0, y: 0, side: 2 },
    ],
  },
  labelDesk: {
    requiresMilestone: 4,
    name: 'Labelling desk',
    price: 25_000,
    summary:
      'A human compares two code blocks and says which one is better: preference data that speeds up the running training run. Only works while a model trains. Belt developers in: each labels 10 pairs.',
    size: 1,
    power: 0,
    cycleTicks: 60,
    input: { kind: 'code', perCycle: 2 },
    crew: { accepts: ['junior', 'intermediate', 'senior'], cycles: 10 },
    labelsTraining: 60,
    ports: [
      { kind: 'in', x: 0, y: 0, side: 3 },
      { kind: 'in', x: 0, y: 0, side: 2 },
    ],
  },
};

/** Belts and lines: what the build card says about them. */
export const CONNECTIONS = {
  belt: { price: 50, name: 'Belt', summary: 'Carries items one cell at a time in the direction it faces. Drag to lay a run.' },
  powerLine: {
    requiresMilestone: 1,
    price: 100,
    name: 'Power line',
    summary: 'Carries power. Touching power lines form one network; a machine joins it through its power port.',
  },
  computeLine: {
    requiresMilestone: 1,
    price: 100,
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

/**
 * Cash (Design doc: "Costs", Ivan 2026-12-19): campaign games pay for buildings, automation,
 * upgrades, pitches and training runs. People cost nothing to run. Cash is separate from
 * valuation: shipping earns a share of what a feature adds to the valuation, and closing a round
 * raises a share of the new valuation.
 */
export const CASH = {
  /** $ in the bank when a campaign starts */
  start: 40_000,
  /** share of a shipped feature's valuation gain that comes in as revenue */
  revenueShare: 0.04,
  /** share of the valuation (after the round's bump) raised when a round closes */
  raiseShare: 0.2,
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
