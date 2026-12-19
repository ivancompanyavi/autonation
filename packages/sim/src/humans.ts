/**
 * Humans (Design doc: "From humans to AI" and "A new first phase built from people"): developers
 * are items, made by universities and used up by offices. Human jobs (senior reviewer, labelling
 * desk, approver) take developers as a crew. Each job is a ladder a building climbs in place.
 */
import { BUILDINGS, HUMANS, HUMAN_NAMES, LADDERS, type LadderStep, type MachineType } from './config';
import { crewOf, isDeveloper } from './entities';
import type { GameState, Item, MachineEntity } from './types';
import type { World } from './world';

/** The name of the person at a building: stable for the building's life, whatever its ladder step. */
export function humanName(id: number): string {
  return HUMAN_NAMES[(id * 5) % HUMAN_NAMES.length]!;
}

/** Whether a crewed building takes this developer into its crew. */
export function crewTakes(m: MachineEntity, item: Item): boolean {
  const crew = crewOf(m);
  return !!crew && isDeveloper(item.kind) && crew.accepts.includes(item.kind);
}

/** A crewed building takes a developer from a belt while it has room for another one. */
export function acceptCrew(m: MachineEntity, item: Item): boolean {
  const crew = (m.crew ??= []);
  if (crew.length >= HUMANS.crewBuffer) return false;
  crew.push(item);
  return true;
}

/**
 * Before a cycle: a crewed building whose developer is used up takes the next one. Returns
 * whether someone is at work (always true for buildings with no crew).
 */
export function staffCycle(m: MachineEntity): boolean {
  const crew = crewOf(m);
  if (!crew) return true;
  if ((m.shift ?? 0) > 0) return true;
  const next = m.crew?.shift();
  if (!next) return false;
  m.shift = crew.cycles;
  return true;
}

/** After a cycle: the developer at work has one cycle less to go. */
export function endShift(m: MachineEntity): void {
  if (crewOf(m) && (m.shift ?? 0) > 0) m.shift!--;
}

/** Whether a crewed building has nobody at work and nobody waiting. */
export function unstaffed(m: MachineEntity): boolean {
  return !!crewOf(m) && (m.shift ?? 0) <= 0 && !m.crew?.length;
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
  if (!crewOf(m)) {
    delete m.crew;
    delete m.shift;
  }
  w.invalidate();
}
