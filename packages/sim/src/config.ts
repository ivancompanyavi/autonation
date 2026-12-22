/**
 * Every tunable number and data table of the game. The data comes from the Rust sim
 * (crates/sim/src/config.rs) through generated/config.json, written by
 * `cargo run -p autonation-sim --bin export-config`; a Rust test fails if that file is out of date.
 * This file only declares the types.
 */
import type { EntityType, ItemKind, StallReason } from './types';
import CONFIG from './generated/config.json';

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const C = CONFIG as any;

/**
 * Every tunable number of the simulation lives here (Technical spec: "no magic constants").
 * Values are stored per tick; the UI converts to per second with TICKS_PER_SECOND.
 */

export const TICKS_PER_SECOND: number = C.TICKS_PER_SECOND;

export const MAP_WIDTH: number = C.MAP_WIDTH;
export const MAP_HEIGHT: number = C.MAP_HEIGHT;

/** A machine's input buffer holds this many cycles' worth of input. */
export const INPUT_BUFFER_CYCLES: number = C.INPUT_BUFFER_CYCLES;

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
  /** Verbose quirk: docs that come out with every code block, on the same port. */
  docsPerBlock: number;
  coder: AgentStats & { dataPerBlock: number };
  reviewer: AgentStats;
}

/**
 * Models are data, not branches: adding model 3.0 means adding an entry here
 * (and a research entry that unlocks it).
 */
export const MODELS: readonly ModelDef[] = C.MODELS;

export const STARTING_MODELS: readonly ModelId[] = C.STARTING_MODELS;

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
export const BELT_TIERS: readonly (TierDef & { ticksPerCell: number })[] = C.BELT_TIERS;
export const POWER_LINE_TIERS: readonly TierDef[] = C.POWER_LINE_TIERS;
export const COMPUTE_LINE_TIERS: readonly TierDef[] = C.COMPUTE_LINE_TIERS;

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

export const RESEARCH: readonly ResearchDef[] = C.RESEARCH;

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
  /** campaign games: what must be shipped during the round, on top of the price */
  requiresProduct?: { kind: ItemKind; count: number };
  /** what closing the round unlocks, one line each, for the player */
  unlocks: readonly string[];
  /** closing this round opens the model designer (Design doc: "Inside the agent") */
  unlocksModelDesigner?: boolean;
  /** what the narrator says when the round closes */
  narration?: Narration;
}

/** Where every game starts, before any funding. */
export const STARTING_ROUND: string = C.STARTING_ROUND;

/**
 * Each round hands one more job to AI (Design doc: "From humans to AI"). In a campaign game,
 * buildings unlock with the milestone in their `requiresMilestone`.
 */
export const MILESTONES: readonly MilestoneDef[] = C.MILESTONES;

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
export const UPGRADES: readonly UpgradeDef[] = C.UPGRADES;

/** Rounds in the design that this build does not have yet; UIs list them as coming soon. */
export const FUTURE_ROUNDS: readonly string[] = C.FUTURE_ROUNDS;

// ------------------------------------------------------------------ humans

/**
 * People are a resource like any other (Design doc: "A new first phase built from people", Ivan
 * 2026-12-19): universities make juniors, offices use them up. They cost nothing to run. Buildings
 * with a human job (senior reviewer, labelling desk, an agent's approver) take developers as a crew:
 * each one works a number of cycles, then is used up.
 */
export const HUMANS: { approverAttentionTicks: number; approverShare: number; workAverage: number; crewBuffer: number; approverCycles: number } = C.HUMANS;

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

export const DEVELOPERS: Record<DeveloperKind, DeveloperDef> = C.DEVELOPERS;

/** Bugs: a defective by-product, like nuclear waste in Satisfactory. */
export const BUGS: { storage: number } = C.BUGS;

/** First names of the people at the desks, picked by building id. */
export const HUMAN_NAMES: readonly string[] = C.HUMAN_NAMES;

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
export const LADDERS: readonly (readonly LadderStep[])[] = C.LADDERS;

// ------------------------------------------------------------------ tutorial and narrator

/**
 * The narrator is the game's AI, quietly using the player to reach the Singularity. Its voice
 * grows more sophisticated as the company progresses: each line says which voice it is written in,
 * and the voice also names the speaker.
 */
export const NARRATOR_VOICES: readonly string[] = C.NARRATOR_VOICES;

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
export const TUTORIAL: readonly TutorialStepDef[] = C.TUTORIAL;

export const TUTORIAL_SKIPPED: Narration = C.TUTORIAL_SKIPPED;

/** The narrator's line the first time a fake-green block jams an assembler. */
export const FAKE_GREEN_NARRATION: Narration = C.FAKE_GREEN_NARRATION;
export const VERBOSE_NARRATION: Narration = C.VERBOSE_NARRATION;

/**
 * One tip per reason a machine can stall, shown once (until dismissed) on the first machine that
 * stalls for that reason long enough to be flagged. Plain words: tips teach, the narrator jokes.
 */
export const STALL_TIPS: Record<StallReason, string> = C.STALL_TIPS;

/** Tip for an assembler jammed by a fake-green block, instead of the plain jam tip. */
export const FAKE_GREEN_TIP: string = C.FAKE_GREEN_TIP;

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

export const PIECES: Record<PieceType, PieceDef> = C.PIECES;

export const BLUEPRINT_WIDTH: number = C.BLUEPRINT_WIDTH;
export const BLUEPRINT_HEIGHT: number = C.BLUEPRINT_HEIGHT;

/** What a blueprint does to an agent's numbers (all relative to the model's spec sheet). */
export const BLUEPRINT_TUNING: {
  prefillShare: number;
  decodeShare: number;
  kvCacheDecode: number;
  draftModelDecode: number;
  kvCachePower: number;
  extraPrefillCompute: number;
  draftModelCompute: number;
} = C.BLUEPRINT_TUNING;

export interface PlacedPiece {
  piece: PieceType;
  x: number;
  y: number;
}

/** Every model starts with the plainest working pipeline, cabled in a row: tokenizer → prefill → decode → sampler. */
export const DEFAULT_BLUEPRINT: readonly PlacedPiece[] = C.DEFAULT_BLUEPRINT;

/**
 * Where each building connects, on specific cells. Defined for a building facing east (dir 1);
 * rotating the building rotates its ports. (x, y) is the cell inside the footprint, `side` the
 * edge of that cell the port sits on: a belt or line must be on the neighbouring cell outside.
 * - in / out / reject: items, via belts (reject = the reviewer's second output)
 * - bug: an office's by-product output, for bugs
 * - filter: a filter splitter's output for the chosen kind
 * - power / compute: the cell where a power or compute line plugs in
 */
export type PortKind = 'in' | 'out' | 'reject' | 'bug' | 'pass' | 'filter' | 'power' | 'compute';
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
export const STALL_ALERT_TICKS: Record<StallReason, number> = C.STALL_ALERT_TICKS;

/** How many undo steps the simulation remembers. */
export const UNDO_LIMIT: number = C.UNDO_LIMIT;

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
  | 'labelDesk'
  | 'splitter'
  | 'merger'
  | 'filterSplitter'
  | 'aiLab'
  | 'integrationDesk'
  | 'appStudio'
  | 'evalBench'
  | 'platformTeam'
  | 'fineTuningRig'
  | 'boardroom'
  | 'summarizer';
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
  /** eval benches: code blocks tested per report */
  testsCode?: number;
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
  /** it only works once this model is trained */
  requiresModel?: ModelId;
  /** a cycle ends in a sale: it ships one of these itself */
  sells?: ItemKind;
  ports: readonly PortDef[];
}


export const BUILDINGS: Record<MachineType, BuildingDef> = C.BUILDINGS;

/** Belts and lines: what the build card says about them. */
export interface ConnectionDef {
  requiresMilestone?: number;
  price: number;
  name: string;
  summary: string;
}
export const CONNECTIONS: Record<'belt' | 'powerLine' | 'computeLine', ConnectionDef> = C.CONNECTIONS;

// ------------------------------------------------------------------ company: valuation, growth, benchmarks, remarks

/**
 * The company's valuation, the number that goes up (Design doc: fun research, proposal 1). Each
 * shipped feature adds `perFeature` times the hype multiple; hype grows with every closed round and
 * every new model, so valuation runs ahead of what the line actually ships. That is the joke.
 */
export const VALUATION: { perFeature: number; baseMultiple: number; perRound: number; perModel: number; roundBump: number; modelBump: number } = C.VALUATION;

/**
 * Cash (Design doc: "Costs", Ivan 2026-12-19): campaign games pay for buildings, automation,
 * upgrades, pitches and training runs. People cost nothing to run. Cash is separate from
 * valuation: shipping earns a share of what a feature adds to the valuation, and closing a round
 * raises a share of the new valuation.
 */
export const CASH: { start: number; revenueShare: number; raiseShare: number } = C.CASH;

/** Production history kept in the save for the growth graph (proposal 6). */
export const HISTORY: { sampleTicks: number; maxSamples: number; rateWindowTicks: number } = C.HISTORY;

/** One-off narrator remarks on how the company is doing (proposal 8). Checked at the end of each tick. */
export type RemarkTrigger =
  | { kind: 'valuation'; atLeast: number }
  | { kind: 'shipped'; atLeast: number }
  | { kind: 'agents'; atLeast: number }
  | { kind: 'trashed'; atLeast: number }
  | { kind: 'minutes'; round: number; atLeast: number }
  | { kind: 'product'; product: string; atLeast: number }
  | { kind: 'area'; area: string }
  | { kind: 'layoffs'; atLeast: number }
  | { kind: 'built'; building: string; atLeast: number };

export interface RemarkDef {
  id: string;
  trigger: RemarkTrigger;
  /** said in the narrator's current voice */
  text: string;
}

export const REMARKS: readonly RemarkDef[] = C.REMARKS;

/** The narrator voice for remarks: one step smarter per closed round, never past the last voice. */
export function remarkVoice(roundsClosed: number): number {
  return Math.min(NARRATOR_VOICES.length - 1, 1 + roundsClosed);
}
