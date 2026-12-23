/** Types of the views the sim returns: every UI draws these and nothing else. */
import type { AgentRole, LadderStep, MachineType, ModelId, PieceType, PlacedPiece, PortKind } from './config';
import type { Benchmark, Dir, EntityType, GameState, ItemKind, LineType, StallReason } from './types';

// ---------------------------------------------------------------- from world.ts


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

// ---------------------------------------------------------------- from inspect.ts


export interface MachineView {
  speed: number;
  power: { demand: number; connected: boolean; ratio: number } | null;
  compute: { demand: number; connected: boolean; ratio: number } | null;
  /** items waiting in the input buffer, and how many it holds */
  buffer: { count: number; capacity: number; perCycle: number } | null;
  /** what the machine supplies to its network right now (generators, servers) */
  supplies: { amount: number; unit: 'MW' | 'tok/s' } | null;
  /** generators: burning a piece of coal right now */
  burning?: boolean;
  /** coders: the failure rate on the model's spec sheet (quirks not included, by design) */
  failureRate?: number;
  jammed: boolean;
  /** the person working here, if anyone (human jobs, and agents with a human approver) */
  human: HumanView | null;
  /** offices: the developer level at work now (or next), and the bugs in storage */
  office?: { developer: string; bugs: number; bugStorage: number };
}

export interface HumanView {
  name: string;
  /** the job's title on its ladder */
  title: string;
  /** someone is at work now, or waiting to take over */
  staffed: boolean;
  /** cycles the developer at work has left, and developers waiting */
  shiftLeft: number;
  waiting: number;
  /** developer levels this job takes */
  accepts: readonly string[];
  /** approvers: chance they catch a defect, 0..1 (the faster the agent, the lower) */
  catchChance?: number;
}

export interface LadderView {
  /** this building's job, and every step of its ladder from human to AI */
  steps: Array<{ title: string; name: string; current: boolean; unlocked: boolean }>;
  /**
   * the next step up, if there is one: what Automate turns it into, what it costs (0 in a sandbox),
   * and how many seconds of extra revenue pay that back at full speed (null: never)
   */
  automate: { title: string; unlocked: boolean; price: number; paybackSeconds: number | null } | null;
  /** the next step down, if there is one: what Rehire turns it into */
  rehire: { title: string } | null;
}

export interface WorkforceView {
  /** share of recent code written by humans, 0..1 */
  humanWork: number;
  /** developers on the map right now: on belts, waiting in buildings and at work */
  developers: number;
}

export interface NetworkUsage {
  kind: LineType;
  unit: 'MW' | 'tok/s';
  /** what the network can deliver: supply, capped by its weakest line */
  produced: number;
  /** what is actually used: demand, capped by what is produced */
  consumed: number;
  demand: number;
  /** part of the demand that is a training run (compute only) */
  trainingDemand: number;
  /** demand not met */
  shortfall: number;
  satisfied: number;
  capacity: number;
  /** true when the line limit, not supply, caps the network */
  capacityBound: boolean;
  machines: number;
}

export interface TierView {
  tier: number;
  name: string;
  /** items/s for belts, MW or tok/s for lines */
  capacity: number;
  /** $ per cell (0 in a sandbox) */
  price: number;
  open: boolean;
}

export interface PortView extends Port {
  /** a belt or line of the right kind is on the outside cell, facing the right way */
  connected: boolean;
}

export interface BuildingTypeView {
  name: string;
  /** what it does, in a sentence or two */
  summary: string;
  size: number;
  /** at full speed, per minute */
  takes: Array<{ kind: string; perMinute: number }>;
  makes: Array<{ kind: string; perMinute: number }>;
  power: number | null;
  compute: number | null;
  supplies: { amount: number; unit: 'MW' | 'tok/s' } | null;
  /** lines and belts: what one carries */
  carries?: { amount: number; unit: 'items/s' | 'MW' | 'tok/s' };
  /** coders: the failure rate on the model's spec sheet (quirks not included, by design) */
  failureRate?: number;
  /** how many ports of each kind it has */
  ports: Partial<Record<PortKind, number>>;
  /** buildings: what it needs and what it makes, in words (absent for belts and lines) */
  io?: BuildingIoView;
  /** $ to build one (one cell for belts and lines); a sandbox charges nothing, see `cashView` */
  price: number;
}

export interface IoLine {
  /** what flows: an item kind, power, compute, developers for a human job, training progress, ... */
  what: 'item' | 'crew' | 'power' | 'compute' | 'training' | 'ship' | 'nothing';
  /** item kind, for `item` */
  kind?: ItemKind;
  /** per minute for items and developers, MW or tok/s for power and compute */
  amount?: number;
  /** where it connects, if through a port */
  port?: PortKind;
  /** one line for the player */
  text: string;
}

/** What a building needs to run and what it gives back: the answer to "what does this do?". */
export interface BuildingIoView {
  needs: IoLine[];
  makes: IoLine[];
}

export interface MachineStatus {
  /** `working` and `slow` are live; the others are stall reasons tracked by the simulation */
  state: StallReason | 'working' | 'slow';
  /** one line for the player: what is wrong and what to do */
  message: string;
  /** how long it has been in this state, in game seconds (stalls only) */
  seconds: number;
  /** a UI should flag it on the map: stalled long enough that it is not just waiting for the next item */
  alert: boolean;
}

export interface FundingRoundView {
  round: string;
  /** closed: pitch met · current: the pitch to work on now · locked: a later pitch · coming-soon: not in this build */
  status: 'closed' | 'current' | 'locked' | 'coming-soon';
  /** the pitch (none for the starting round and rounds coming soon) */
  pitch?: string;
  /** $ to buy the pitch, and the model it needs trained first, if any */
  price?: number;
  requiresModel?: ModelId;
  requiresProduct?: { kind: ItemKind; count: number };
  unlocks: readonly string[];
}

export interface AgentNumbers {
  cycleTicks: number;
  /** items made per minute at full speed */
  perMinute: number;
  compute: number;
  power: number;
}

export interface ModelDesignerView {
  model: ModelId;
  unlocked: boolean;
  width: number;
  height: number;
  /** the draft being edited, with display names */
  pieces: Array<PlacedPiece & { name: string }>;
  draft: BlueprintCheck;
  /** the draft differs from what agents run now */
  changed: boolean;
  /** per agent role: what agents run now, and what they would run with the draft */
  roles: Array<{ role: AgentRole; name: string; now: AgentNumbers; draft: AgentNumbers | null }>;
  /** the model's defect rate: blueprints never change it */
  failureRate: number;
  palette: Array<{ piece: PieceType; name: string; summary: string; reality: string; max: number; used: number }>;
}

export interface TutorialView {
  /** 1-based step number, and how many there are */
  step: number;
  total: number;
  objective: string;
  /** the narrator's line for this step, the name of the voice it speaks in, and that voice's index (0 = crudest) */
  speaker: string;
  voice: number;
  narration: string;
  /** what this step added to the toolbar */
  unlocked: readonly EntityType[];
}

export interface TipView {
  /** pass to the dismissTip action */
  tip: string;
  text: string;
  /** the machine it is about */
  machine: number;
  x: number;
  y: number;
}

export interface CompanyView {
  /** $ */
  valuation: number;
  /** how much hype multiplies a feature's value now */
  hypeMultiple: number;
  /** $ the next shipped feature adds */
  featureValue: number;
}

export interface CashView {
  /** $ in the bank */
  cash: number;
  /** $ the next shipped feature brings in */
  revenuePerFeature: number;
  /** $ to start each training run, by research id */
  research: Record<string, number>;
}

export interface GrowthPoint {
  /** game minutes since the start */
  minute: number;
  /** features shipped per minute, averaged over the minute (HISTORY.rateWindowTicks) ending here */
  featuresPerMinute: number;
  /** $ */
  valuation: number;
}

export interface UpgradeView {
  id: string;
  name: string;
  summary: string;
  /** $ (0 in a sandbox) */
  price: number;
  /** the round that opens it */
  round: string;
  /** bought · available: its round is open · locked: a later round */
  status: 'owned' | 'available' | 'locked';
  /** available and the bank can pay for it */
  affordable: boolean;
}

export interface ProductProgress {
  kind: ItemKind;
  name: string;
  count: number;
  /** shipped since the round began, never more than `count` */
  shipped: number;
  ready: boolean;
}

export interface PitchView {
  round: string;
  name: string;
  /** $ (0 in a sandbox) */
  price: number;
  requiresModel: ModelId | null;
  /** the model it needs is trained (or it needs none) */
  modelReady: boolean;
  /** products the pitch still wants shipped (campaign games) */
  product?: ProductProgress;
  /** model ready, products shipped and the bank can pay for it */
  affordable: boolean;
  unlocks: readonly string[];
}

export interface TrainingView {
  /** the run's name and the model it unlocks */
  name: string;
  model: ModelId;
  /** 0..1 */
  progress: number;
  /** game seconds left at the current compute supply, or null while it gets none */
  secondsLeft: number | null;
}

export interface ResearchView {
  /** $ in the bank (null in a sandbox: everything is free) */
  cash: number | null;
  /** every upgrade, in table order */
  upgrades: UpgradeView[];
  /** the next round's pitch, or null when every round is closed */
  pitch: PitchView | null;
  /** the model training track (Ivan, 2026-12-19): the run in progress, if any */
  training: TrainingView | null;
}

// ---------------------------------------------------------------- from rates.ts


export interface Rates {
  /** items per minute, by flow key */
  in: Record<string, number>;
  out: Record<string, number>;
  /** game seconds the average covers (less than the window early on) */
  seconds: number;
}

/** One kind of machine on the way to the shipping dock, and how many features per minute it could feed. */
export interface LinkView {
  type: MachineType;
  name: string;
  /** machines of this type on the map */
  count: number;
  /** features per minute all of them could support at their current speed, inputs never short */
  featuresPerMinute: number;
  /** what slows them below full speed right now, if anything */
  limitedBy: 'power' | 'compute' | null;
}

// ---------------------------------------------------------------- from blueprint.ts


/** Anything that holds blueprints: the game state, or nothing for spec-sheet numbers. */
export type BlueprintSource = Pick<GameState, 'blueprints'> | null;

export interface BlueprintCheck {
  /** every required piece is there and connected: agents can run it */
  valid: boolean;
  /** what stops it from working */
  errors: string[];
  /** pieces that are placed but do nothing */
  notes: string[];
  /** prefill pieces working in parallel */
  prefillLanes: number;
  kvCache: boolean;
  draftModel: boolean;
}

export interface BlueprintEffect {
  /** multiplier on the model's cycle ticks */
  cycle: number;
  /** multiplier on the model's compute */
  compute: number;
  /** MW added on top of the model's power */
  power: number;
}

// ---------------------------------------------------------------- from ports.ts


export interface Port {
  kind: PortKind;
  /** the cell inside the building */
  x: number;
  y: number;
  /** the edge of that cell the port is on */
  side: Dir;
  /** the neighbouring cell outside, where a belt or line must be */
  ox: number;
  oy: number;
}

// ---------------------------------------------------------------- from humans.ts


export interface LadderPosition {
  ladder: readonly LadderStep[];
  index: number;
}

// ---------------------------------------------------------------- from upgrades.ts


export type ConnectionType = 'belt' | 'powerLine' | 'computeLine';

// ---------------------------------------------------------------- from scenarios.ts


export interface BasicLineOptions {
  seed?: number;
  coderModel?: ModelId;
  /** false builds the line without a reviewer (coder belts straight to the assembler) */
  reviewer?: boolean;
  reviewerModel?: ModelId;
  /** models to unlock up front (for tests that skip the training run) */
  unlock?: ModelId[];
}

export interface GarageLineOptions {
  seed?: number;
  /** false leaves out the bug bash: bugs pile up and the office stops */
  bugBash?: boolean;
}