/**
 * Humans (Design doc: "From humans to AI"): seats supplied by consultancies, coffee, and the
 * ladder each job climbs from a person at a desk to an agent nobody watches.
 */
import { BUILDINGS, HUMANS, HUMAN_NAMES, LADDERS, type LadderStep, type MachineType } from './config';
import { drinksCoffee, hasHuman } from './entities';
import { UNPAID_SPEED, unpaid } from './cash';
import type { Layout } from './layout';
import type { GameState, MachineEntity } from './types';
import type { World } from './world';

/** Who has a seat this tick. Derived from the layout; never saved. */
export interface Staffing {
  /** seats the consultancies supply */
  supply: number;
  /** humans the map asks for: desks plus approvers */
  demand: number;
  /** ids of the machines whose human has a seat */
  seated: Set<number>;
}

/** Seats go to the oldest buildings first (lowest id), so a new desk never unseats an old one. */
export function computeStaffing(layout: Layout): Staffing {
  let supply = 0;
  const wanting: number[] = [];
  for (const m of layout.machines) {
    supply += BUILDINGS[m.type].staffSupply ?? 0;
    if (hasHuman(m)) wanting.push(m.id);
  }
  // layout.machines is already in id order
  return { supply, demand: wanting.length, seated: new Set(wanting.slice(0, supply)) };
}

/** The name of the person at a building: stable for the building's life, whatever its ladder step. */
export function humanName(id: number): string {
  return HUMAN_NAMES[(id * 5) % HUMAN_NAMES.length]!;
}

/**
 * How fast the human part of a machine lets it work, 0..1: 0 without a seat, `tiredSpeed` for a
 * desk out of coffee or a human working unpaid (empty bank), 1 otherwise (and for machines with no human).
 */
export function humanSpeed(w: World, m: MachineEntity): number {
  if (!hasHuman(m)) return 1;
  if (!w.staffing().seated.has(m.id)) return 0;
  if (drinksCoffee(m.type) && m.burn <= 0) return HUMANS.tiredSpeed;
  if (unpaid(w.state)) return UNPAID_SPEED;
  return 1;
}

/** Stage 1: a desk whose human ran out of coffee drinks the next cup. */
export function drinkCoffee(w: World, m: MachineEntity): void {
  if (!drinksCoffee(m.type) || m.burn > 0 || !m.coffee?.length) return;
  m.coffee.shift();
  m.burn = HUMANS.coffeeTicks;
  w.state.stats.coffeeDrunk = (w.state.stats.coffeeDrunk ?? 0) + 1;
}

/** Stage 5: coffee wears off while the human works (like a generator burning coal). */
export function burnCoffee(m: MachineEntity): void {
  if (drinksCoffee(m.type) && m.running && m.burn > 0) m.burn--;
}

/** Chance that a human approver catches a defect the agent made or missed: the faster the agent, the less they look. */
export function approverCatchChance(agentCycleTicks: number): number {
  return Math.min(1, agentCycleTicks / HUMANS.approverAttentionTicks);
}

/** Count one code block into the moving average of human work. */
export function recordWork(state: GameState, humanShare: number): void {
  const prev = state.stats.humanWork ?? 1;
  state.stats.humanWork = prev + (humanShare - prev) * HUMANS.workAverage;
}

/** How much of a block made by `m` counts as human work. */
export function humanShareOf(m: MachineEntity): number {
  return (BUILDINGS[m.type].humanShare ?? 0) + (m.approver ? HUMANS.approverShare : 0);
}

// ------------------------------------------------------------------ the ladder

export interface LadderPosition {
  ladder: readonly LadderStep[];
  index: number;
}

/** Where a machine stands on a job ladder, if it is on one. */
export function ladderPosition(m: Pick<MachineEntity, 'type' | 'approver'>): LadderPosition | null {
  for (const ladder of LADDERS) {
    const index = ladder.findIndex((s) => s.type === m.type && !!s.approver === !!m.approver);
    if (index >= 0) return { ladder, index };
  }
  return null;
}

/** Turn `m` into a ladder step in place: same id, place and person; new job. */
export function becomeStep(w: World, m: MachineEntity, step: LadderStep): void {
  m.type = step.type as MachineType & MachineEntity['type'];
  if (step.approver) m.approver = true;
  else delete m.approver;
  if (BUILDINGS[step.type].agent && !m.model) m.model = w.newestModel();
  if (!BUILDINGS[step.type].agent) delete m.model;
  // Work in progress and buffers belong to the old job; items in them are dropped.
  m.input = [];
  m.working = [];
  m.running = false;
  m.progress = 0;
  m.jammed = false;
  if (drinksCoffee(step.type)) m.coffee ??= [];
  else {
    delete m.coffee;
    m.burn = 0;
  }
  w.invalidate();
}
