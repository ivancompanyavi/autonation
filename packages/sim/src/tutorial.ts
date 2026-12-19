/**
 * Onboarding inside the first funding round: a few steps, each unlocking a few buildings and
 * completing as soon as the map shows it is done. The steps are the TUTORIAL table in config;
 * this module holds the goal checks and the building lock.
 */
import { BUILDINGS, CONNECTIONS, TUTORIAL, TUTORIAL_SKIPPED, type MachineType, type TutorialGoal } from './config';
import { isLine } from './entities';
import { upgradeUnlocked } from './upgrades';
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

/** What the player may build right now: what onboarding has shown so far, and, in a campaign, what the funding rounds unlocked. */
export function unlockedTypes(state: GameState): EntityType[] {
  const t = state.tutorial;
  const shown = t.done ? [...ALL_TYPES] : TUTORIAL.slice(0, t.step + 1).flatMap((s) => s.unlocks);
  if (!state.campaign) return shown;
  return shown.filter((type) => {
    const needs = requiredMilestone(type);
    const upgrade = isLine(type) || type === 'belt' ? undefined : BUILDINGS[type as MachineType].requiresUpgrade;
    return (!needs || state.milestonesReached.includes(needs)) && (!upgrade || upgradeUnlocked(state, upgrade));
  });
}

/** The milestone a campaign needs before `type` can be built (0 = from the Garage). */
export function requiredMilestone(type: EntityType): number {
  if (type === 'belt') return 0;
  return (isLine(type) ? CONNECTIONS[type].requiresMilestone : BUILDINGS[type as MachineType].requiresMilestone) ?? 0;
}

export function isUnlocked(state: GameState, type: EntityType): boolean {
  return unlockedTypes(state).includes(type);
}

const machines = (w: World, type: MachineType): MachineEntity[] =>
  w.layout().machines.filter((m) => m.type === type);

/** Whether the map shows a step's goal is met. Read at the end of the tick (stage 5). */
const GOALS: Record<TutorialGoal, (w: World) => boolean> = {
  code: (w) => (w.state.stats.produced.code ?? 0) > 0,
  ship: (w) => w.state.stats.shipped > 0,
  bugs: (w) => machines(w, 'bugBash').some((m) => (m.flow?.out.intermediate ?? 0) > 0),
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
    w.emit('success', 'Onboarding complete: every Garage building is unlocked. Funding rounds unlock the rest.');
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
