/**
 * The Research view's shop (Design doc: "Research: a shop of upgrades bought with cash", Ivan
 * 2026-12-19): upgrades bought once with cash, and each funding round's pitch, which closes the
 * round. Model training is a separate track (`startTraining`).
 */
import { BUGS, MILESTONES, UPGRADES, tiersOf, type MachineType, type MilestoneDef, type UpgradeDef } from './config';
import { money, pay } from './cash';
import type { GameState } from './types';
import type { World } from './world';

export function ownsUpgrade(state: GameState, id: string): boolean {
  return !!state.upgrades?.includes(id);
}

/**
 * Whether an upgrade's gate is open: bought in a campaign, always in a sandbox (a sandbox has
 * every unlock; boosts still need buying, so a sandbox line runs at its plain speed).
 */
export function upgradeUnlocked(state: GameState, id: string): boolean {
  return !state.campaign || ownsUpgrade(state, id);
}

function owned(state: GameState): UpgradeDef[] {
  return UPGRADES.filter((u) => ownsUpgrade(state, u.id));
}

/** How much faster bought upgrades make every building of `type` (1 = no boost). */
export function upgradeSpeed(state: GameState, type: MachineType): number {
  let factor = 1;
  for (const u of owned(state)) if (u.effect.kind === 'speed' && u.effect.building === type) factor *= u.effect.factor;
  return factor;
}

/** How much more bought upgrades make every generator or server of `type` supply (1 = no boost). */
export function upgradeSupply(state: GameState, type: MachineType): number {
  let factor = 1;
  for (const u of owned(state)) if (u.effect.kind === 'supply' && u.effect.building === type) factor *= u.effect.factor;
  return factor;
}

export type ConnectionType = 'belt' | 'powerLine' | 'computeLine';

/**
 * Whether belts or lines of `tier` can be laid: tier 0 always; a higher tier once an upgrade that
 * opens it (or a higher one) is bought. A sandbox has every tier, like every other unlock.
 */
export function tierOpen(state: GameState, type: ConnectionType, tier: number): boolean {
  if (tier <= 0) return true;
  if (tier >= tiersOf(type).length) return false;
  if (!state.campaign) return true;
  return owned(state).some((u) => u.effect.kind === 'tier' && u.effect.line === type && u.effect.tier >= tier);
}

/** The fastest open tier of belts or lines: what the build tool lays and the Upgrade tool raises to. */
export function bestTier(state: GameState, type: ConnectionType): number {
  let t = 0;
  while (tierOpen(state, type, t + 1)) t++;
  return t;
}

/** Bugs an office stores before it stops. */
export function bugStorage(state: GameState): number {
  let n = BUGS.storage;
  for (const u of owned(state)) if (u.effect.kind === 'bugStorage') n += u.effect.extra;
  return n;
}

/** Whether trashes take bugs ("won't fix"): after the upgrade in a campaign, always in a sandbox. */
export function trashTakesBugs(state: GameState): boolean {
  if (!state.campaign) return true;
  return owned(state).some((u) => u.effect.kind === 'trashBugs');
}

/** Whether `u` can be bought now: its round is open and it is not owned yet. */
export function upgradeAvailable(state: GameState, u: UpgradeDef): boolean {
  return (u.requiresMilestone === 0 || state.milestonesReached.includes(u.requiresMilestone)) && !ownsUpgrade(state, u.id);
}

export function buyUpgrade(w: World, id: string): void {
  const u = UPGRADES.find((x) => x.id === id);
  if (!u) return w.emit('warn', `Unknown upgrade ${id}.`);
  if (ownsUpgrade(w.state, id)) return w.emit('warn', `${u.name} is already bought.`);
  if (!upgradeAvailable(w.state, u)) return w.emit('warn', `${u.name} opens with the ${roundName(u.requiresMilestone)} round.`);
  if (!pay(w, u.price, u.name)) return;
  (w.state.upgrades ??= []).push(id);
  w.invalidate();
  w.emit('success', `${u.name} bought${w.state.campaign ? ` for ${money(u.price)}` : ''}: ${u.summary}`);
}

/** The next funding round's pitch, or undefined once every round is closed. */
export function nextPitch(state: GameState): MilestoneDef | undefined {
  return MILESTONES.find((m) => !state.milestonesReached.includes(m.index));
}

/** Whether the pitch's model requirement is met. */
export function pitchModelReady(state: GameState, m: MilestoneDef): boolean {
  return !m.requiresModel || state.unlockedModels.includes(m.requiresModel);
}

/** Buy the next round's pitch: it closes the round and unlocks what the round lists. */
export function buyPitch(w: World): void {
  const m = nextPitch(w.state);
  if (!m) return w.emit('warn', 'Every funding round is closed.');
  if (!pitchModelReady(w.state, m)) return w.emit('warn', `${m.name}: train model ${m.requiresModel} first.`);
  if (!pay(w, m.price, m.name)) return;
  closeRound(w, m);
}

/** Close a funding round: the company reacts at the end of the tick (valuation, raise, benchmark). */
export function closeRound(w: World, m: MilestoneDef): void {
  if (w.state.milestonesReached.includes(m.index)) return;
  w.state.milestonesReached.push(m.index);
  w.invalidate();
  const unlocks = m.unlocks.length ? ` Unlocked: ${m.unlocks.join(', ')}.` : '';
  w.emit('success', `${m.round} round closed: ${m.name}.${unlocks}`);
  if (m.narration) w.narrate(m.narration);
}

function roundName(index: number): string {
  return MILESTONES.find((m) => m.index === index)?.round ?? `milestone ${index}`;
}
