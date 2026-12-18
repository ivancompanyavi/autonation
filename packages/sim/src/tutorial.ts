/**
 * Onboarding inside the first funding round: a few steps, each unlocking a few buildings and
 * completing as soon as the map shows it is done. The steps are the TUTORIAL table in config;
 * this module holds the goal checks and the building lock.
 */
import { BUILDINGS, TUTORIAL, TUTORIAL_SKIPPED, type MachineType, type TutorialGoal } from './config';
import type { EntityType, GameState, MachineEntity, TutorialState } from './types';
import type { World } from './world';

/** Every type the toolbar can build, in no particular order. */
const ALL_TYPES: readonly EntityType[] = [...(Object.keys(BUILDINGS) as MachineType[]), 'belt', 'powerLine', 'computeLine'];

/** A game that starts without the tutorial (tests, scenarios, old saves): everything is unlocked. */
export function finishedTutorial(): TutorialState {
  return { step: TUTORIAL.length, done: true, tipsSeen: [], narrated: [] };
}

export function newTutorial(): TutorialState {
  return { step: 0, done: false, tipsSeen: [], narrated: [] };
}

/** What the player may build right now. */
export function unlockedTypes(state: GameState): EntityType[] {
  const t = state.tutorial;
  if (t.done) return [...ALL_TYPES];
  return TUTORIAL.slice(0, t.step + 1).flatMap((s) => s.unlocks);
}

export function isUnlocked(state: GameState, type: EntityType): boolean {
  return unlockedTypes(state).includes(type);
}

const machines = (w: World, type: MachineType): MachineEntity[] =>
  w.layout().machines.filter((m) => m.type === type);

/** Whether the map shows a step's goal is met. Read at the end of the tick (stage 5). */
const GOALS: Record<TutorialGoal, (w: World) => boolean> = {
  power: (w) => machines(w, 'generator').some((m) => m.burn > 0),
  compute: (w) => machines(w, 'server').some((m) => (w.networkOf(m.id, 'powerLine')?.ratio ?? 0) > 0),
  codeBlock: (w) => (w.state.stats.produced.code ?? 0) > 0,
  ship: (w) => w.state.stats.shipped > 0,
  review: (w) => machines(w, 'reviewer').some((m) => (m.flow?.out.code ?? 0) + (m.flow?.out.reject ?? 0) > 0),
  seed: (w) => w.state.milestonesReached.includes(1),
};

/** Stage 5: advance past every step whose goal is met; the narrator introduces the next one. */
export function checkTutorial(w: World): void {
  const t = w.state.tutorial;
  if (t.done) return;
  let advanced = false;
  while (t.step < TUTORIAL.length && GOALS[TUTORIAL[t.step]!.goal](w)) {
    t.step++;
    advanced = true;
  }
  if (!advanced) return;
  if (t.step >= TUTORIAL.length) {
    t.done = true;
    w.emit('success', 'Onboarding complete: every building is unlocked.');
    return;
  }
  const next = TUTORIAL[t.step]!;
  w.narrate(next.narration);
  w.emit('info', `Next: ${next.objective}`);
}

export function skipTutorial(w: World): void {
  const t = w.state.tutorial;
  if (t.done) return w.emit('info', 'Onboarding is already over.');
  t.done = true;
  t.step = TUTORIAL.length;
  w.narrate(TUTORIAL_SKIPPED);
}

/** Say a one-off narrator line once per game. */
export function narrateOnce(w: World, key: string, say: () => void): void {
  const t = w.state.tutorial;
  if (t.narrated.includes(key)) return;
  t.narrated.push(key);
  say();
}
