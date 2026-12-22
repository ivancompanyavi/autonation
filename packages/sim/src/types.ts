import type { ModelId, PieceType, PlacedPiece } from './config';

/** 0 = north, 1 = east, 2 = south, 3 = west */
export type Dir = 0 | 1 | 2 | 3;

export type ItemKind =
  | 'coal'
  | 'data'
  | 'code'
  | 'feature'
  | 'aiFeature'
  | 'integration'
  | 'app'
  | 'evalReport'
  | 'platform'
  | 'agentSuite'
  | 'company'
  | 'docs'
  | 'story'
  | 'coffee'
  | 'junior'
  | 'intermediate'
  | 'senior'
  | 'bug';

export interface Item {
  id: number;
  kind: ItemKind;
  /** code blocks only */
  model?: ModelId;
  defective?: boolean;
  /** defective but drawn exactly like a good block (hacks-the-tests quirk) */
  fakeGreen?: boolean;
  /** passed a reviewer agent */
  validated?: boolean;
  /** set the first time an assembler refuses it */
  refused?: boolean;
}

export type BuildingType =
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
  | 'summarizer'
  | 'belt';

export type LineType = 'powerLine' | 'computeLine';
export type EntityType = BuildingType | LineType;

interface Base {
  id: number;
  x: number;
  y: number;
  /** Output direction; the input side is the opposite side. */
  dir: Dir;
  /** $ paid for it so far (campaign games): what removing it refunds */
  paid?: number;
}

export interface BeltEntity extends Base {
  type: 'belt';
  tier: number;
  item: Item | null;
  /** ticks the current item has spent on this cell */
  progress: number;
  /** cumulative items that left this belt cell (for throughput stats) */
  passed?: number;
  /** where several belts run into this one: the way the last item came in (they take turns) */
  lastIn?: Dir;
}

export interface LineEntity extends Base {
  type: LineType;
  tier: number;
}

export interface MachineEntity extends Base {
  type: Exclude<BuildingType, 'belt'>;
  /** agents only */
  model?: ModelId;
  /** items waiting to be processed */
  input: Item[];
  /** finished items waiting to leave by the output side (or reject side) */
  output: Item[];
  /** rejects waiting to leave by the reviewer's reject side */
  rejects: Item[];
  /** offices: bugs waiting to leave by the bug port (its bug storage) */
  bugs?: Item[];
  /** crewed buildings: developers waiting to work here */
  crew?: Item[];
  /** crewed buildings: cycles the current developer still works before they are used up */
  shift?: number;
  /** cycle progress in ticks, advanced by the machine's speed */
  progress: number;
  running: boolean;
  /** items consumed by the current cycle */
  working: Item[];
  /** generator: ticks of burn left */
  burn: number;
  /** an agent with a human approver: a person signs off every item it makes (Design: humans to AI) */
  approver?: boolean;
  /** round-robin cursor over output belts */
  rr: number;
  /** true while the assembler refuses a defective block at its input */
  jammed: boolean;
  /** cumulative items taken in and put out, by flow key (for throughput stats) */
  flow?: Flow;
  /** why it is not working right now, if it isn't (set at the end of stage 4) */
  stall?: StallReason;
  /** consecutive ticks with the same `stall` reason */
  stallTicks?: number;
}

/** Why a machine is not working: the answer to "why is this idle?". */
export type StallReason = 'jammed' | 'no-staff' | 'no-power' | 'no-compute' | 'blocked' | 'starved';

/**
 * Flow keys are item kinds, plus 'reject' for a reviewer's reject output.
 * Counts only ever grow; rates come from differences over a time window.
 */
export interface Flow {
  in: Record<string, number>;
  out: Record<string, number>;
}

export type Entity = BeltEntity | LineEntity | MachineEntity;

export type Action = (
  | { kind: 'place'; type: EntityType; x: number; y: number; dir?: Dir; model?: ModelId; /** belts and lines: the tier to lay (default 0) */ tier?: number }
  | { kind: 'remove'; x: number; y: number; layer?: 'building' | LineType }
  | { kind: 'rotate'; x: number; y: number }
  | { kind: 'setModel'; x: number; y: number; model: ModelId }
  | { kind: 'upgrade'; x: number; y: number }
  /** Climb one step of the human-to-AI ladder (LADDERS): the next step replaces this building in place. */
  | { kind: 'automate'; x: number; y: number }
  /** Go back down one step of the ladder: a human takes the job again. */
  | { kind: 'rehire'; x: number; y: number }
  | { kind: 'startTraining'; research: string; x: number; y: number }
  /** Buy an upgrade in the Research view (UPGRADES). */
  | { kind: 'buy'; upgrade: string }
  /** Buy the next funding round's pitch: it closes the round (MILESTONES). */
  | { kind: 'pitch' }
  | { kind: 'clearJam'; x: number; y: number }
  | { kind: 'setFilter'; x: number; y: number; item?: ItemKind }
  /** Move everything touching the rectangle (x0,y0)-(x1,y1), inclusive, by (dx, dy). */
  | {
      kind: 'move';
      x0: number;
      y0: number;
      x1: number;
      y1: number;
      dx: number;
      dy: number;
      /** re-lay belts and lines that cross the selection edge (default true) */
      reconnect?: boolean;
    }
  /** Revert the last undo step: the map goes back to how it was before that step's build actions. */
  | { kind: 'undo' }
  /** Model designer: edit a model's draft blueprint, then apply it to every agent running that model. */
  | { kind: 'blueprintPlace'; model: ModelId; piece: PieceType; x: number; y: number }
  | { kind: 'blueprintRemove'; model: ModelId; x: number; y: number }
  | { kind: 'blueprintApply'; model: ModelId }
  /** Throw the draft away: it goes back to the applied blueprint. */
  | { kind: 'blueprintDiscard'; model: ModelId }
  /** End the tutorial now: every building unlocks. */
  | { kind: 'skipTutorial' }
  /** Hide a tip for good (a StallReason, or 'fake-green'). */
  | { kind: 'dismissTip'; tip: string }
) & {
  /**
   * Build actions that share a group (e.g. every cell of one belt drag) form one undo step.
   * Without a group, each action is its own step.
   */
  group?: number;
};

export interface TrainingRun {
  research: string;
  /** a compute-line cell or server cell that identifies the chosen compute network */
  x: number;
  y: number;
  progress: number;
}

export interface Stats {
  produced: Record<string, number>;
  /** products shipped, of every kind together */
  shipped: number;
  /** products shipped, by item kind */
  products: Partial<Record<ItemKind, number>>;
  /** products shipped since each model was unlocked */
  shippedSince: Record<ModelId, number>;
  trashed: number;
  rejected: number;
  fakeGreenProduced: number;
  defectiveProduced: number;
  /**
   * Share of recent code written by humans, 0..1: a moving average over code blocks, each counted
   * by how human its maker is (HUMAN_SHARE). Absent in saves from before humans.
   */
  humanWork?: number;
  /** pairs of answers ranked at labelling desks */
  labelled?: number;
}

/** How a model's agents run (Design doc: "Inside the agent"). */
export interface ModelBlueprint {
  /** what every agent running the model uses */
  applied: PlacedPiece[];
  /** the player's edits, not yet applied (absent: same as applied) */
  draft?: PlacedPiece[];
}

/** Onboarding progress (Design doc: onboarding). */
export interface TutorialState {
  /** index into TUTORIAL of the step to do now */
  step: number;
  /** finished or skipped: every building is unlocked */
  done: boolean;
  /** tips the player dismissed */
  tipsSeen: string[];
  /** one-off narrator lines already said */
  narrated: string[];
}

/** The whole game state. Plain JSON: saving = JSON.stringify, loading = JSON.parse. */
export interface GameState {
  version: 1;
  tick: number;
  width: number;
  height: number;
  rng: number;
  nextId: number;
  entities: Record<string, Entity>;
  pending: Action[];
  unlockedModels: ModelId[];
  completedResearch: string[];
  training: TrainingRun | null;
  milestonesReached: number[];
  /** upgrades bought in the Research view (absent in saves from before them) */
  upgrades?: string[];
  /** blueprints the player has edited, by model; a model missing here runs the default blueprint */
  blueprints: Record<ModelId, ModelBlueprint>;
  tutorial: TutorialState;
  /**
   * A campaign game: buildings unlock round by round (BuildingDef.requiresMilestone). Absent: a
   * sandbox, where everything the tutorial allows is buildable (tests, scenarios, old saves).
   */
  campaign?: boolean;
  stats: Stats;
  /** valuation, growth history and benchmarks (absent in saves from before them: filled on load) */
  company: CompanyState;
}

/** A sample series: values at ticks start, start + every, start + 2 * every, ... */
export interface History {
  /** tick of the first sample */
  start: number;
  /** ticks between samples */
  every: number;
  /** cumulative features shipped at each sample */
  shipped: number[];
  /** valuation in $ at each sample */
  valuation: number[];
}

/** Counters at the moment a funding round opened, so a benchmark can measure just that round. */
export interface RoundStart {
  tick: number;
  shipped: number;
  /** `stats.products` when the round began */
  products: Partial<Record<ItemKind, number>>;
  /** MJ */
  energy: number;
  code: number;
  defective: number;
}

/** How well the line ran during one funding round (Opus Magnum style: three axes that trade off). */
export interface Benchmark {
  round: string;
  /** game seconds the round took */
  seconds: number;
  featuresPerMinute: number;
  /** MJ of power used per shipped feature */
  energyPerFeature: number;
  /** share of code blocks made defective, 0..1 */
  defectRate: number;
}

export interface CompanyState {
  /** $ */
  valuation: number;
  /** $ in the bank (campaign games spend it; a sandbox never does). Never below 0. */
  cash: number;
  /** stats.shipped already turned into valuation */
  shippedValued: number;
  /** how many rounds and models valuation has already reacted to */
  roundsSeen: number;
  modelsSeen: number;
  /** MJ of power used so far (MW served, summed over time) */
  energy: number;
  history: History;
  roundStart: RoundStart;
  /** one per closed round, in order */
  benchmarks: Benchmark[];
}
