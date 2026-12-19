/**
 * The company around the factory: its valuation, its production history, a benchmark of each
 * funding round, and the narrator's remarks on how it is going. All of it reacts to what the rest
 * of the tick already did, so it runs last in stage 5 and changes nothing the machines read.
 */
import { CASH, HISTORY, MILESTONES, REMARKS, TICKS_PER_SECOND, VALUATION, remarkVoice, type RemarkTrigger } from './config';
import { isAgent } from './entities';
import { charges, paySalaries } from './cash';
import { narrateOnce } from './tutorial';
import type { CompanyState, GameState, RoundStart } from './types';
import type { World } from './world';

function roundStart(state: GameState, energy: number): RoundStart {
  const s = state.stats;
  return { tick: state.tick, shipped: s.shipped, energy, code: s.produced.code ?? 0, defective: s.defectiveProduced };
}

/** A company with nothing shipped yet; for an old save, one that starts from where the save is. */
export function newCompany(state: GameState): CompanyState {
  return {
    valuation: 0,
    cash: CASH.start,
    shippedValued: state.stats.shipped,
    roundsSeen: state.milestonesReached.length,
    modelsSeen: state.unlockedModels.length,
    energy: 0,
    history: { start: state.tick, every: HISTORY.sampleTicks, shipped: [], valuation: [] },
    roundStart: roundStart(state, 0),
    benchmarks: [],
  };
}

/**
 * How much hype multiplies what a feature is worth right now. Counts the rounds and models the
 * company has already announced, so a feature shipped on the tick a round closes still sells at the old price.
 */
export function hypeMultiple(state: GameState): number {
  const c = state.company;
  return VALUATION.baseMultiple + VALUATION.perRound * c.roundsSeen + VALUATION.perModel * Math.max(0, c.modelsSeen - 1);
}

/** $ one more shipped feature adds to the valuation right now. */
export function featureValue(state: GameState): number {
  return VALUATION.perFeature * hypeMultiple(state);
}

/**
 * End of stage 5: pay salaries, value what shipped (and bank the revenue), react to new rounds
 * (and bank the raise) and models, sample history, remark.
 */
export function updateCompany(w: World): void {
  const st = w.state;
  const c = st.company;

  // Power actually used this tick: what each network served, in MW, over one tick.
  for (const n of w.nets.powerLine) c.energy += Math.min(n.supply, n.demand) / TICKS_PER_SECOND;

  paySalaries(w);
  const paying = charges(st);

  const newShips = st.stats.shipped - c.shippedValued;
  if (newShips > 0) {
    const gain = newShips * featureValue(st);
    c.valuation += gain;
    if (paying) c.cash += gain * CASH.revenueShare;
    c.shippedValued = st.stats.shipped;
  }

  while (c.modelsSeen < st.unlockedModels.length) {
    c.modelsSeen++;
    c.valuation += VALUATION.modelBump;
  }

  while (c.roundsSeen < st.milestonesReached.length) {
    const index = st.milestonesReached[c.roundsSeen]!;
    c.roundsSeen++;
    c.valuation *= VALUATION.roundBump;
    if (paying) c.cash += c.valuation * CASH.raiseShare;
    recordBenchmark(st, MILESTONES.find((m) => m.index === index)?.round ?? `Round ${index}`);
  }

  sampleHistory(st);
  checkRemarks(w);
}

function recordBenchmark(st: GameState, round: string): void {
  const c = st.company;
  const from = c.roundStart;
  const now = roundStart(st, c.energy);
  const seconds = (now.tick - from.tick) / TICKS_PER_SECOND;
  const shipped = now.shipped - from.shipped;
  const code = now.code - from.code;
  c.benchmarks.push({
    round,
    seconds,
    featuresPerMinute: seconds > 0 ? (shipped * 60) / seconds : 0,
    energyPerFeature: shipped > 0 ? (now.energy - from.energy) / shipped : 0,
    defectRate: code > 0 ? (now.defective - from.defective) / code : 0,
  });
  c.roundStart = now;
}

/** Samples on whole intervals; a long game halves its resolution instead of growing the save. */
function sampleHistory(st: GameState): void {
  const h = st.company.history;
  const since = st.tick - h.start;
  if (since % h.every !== 0) return;
  // A sample for this tick may exist already (e.g. two calls in one tick); never record it twice.
  if (h.shipped.length > since / h.every) return;
  h.shipped.push(st.stats.shipped);
  h.valuation.push(st.company.valuation);
  if (h.shipped.length > HISTORY.maxSamples) {
    h.shipped = h.shipped.filter((_, i) => i % 2 === 0);
    h.valuation = h.valuation.filter((_, i) => i % 2 === 0);
    h.every *= 2;
  }
}

function measure(w: World, t: RemarkTrigger): number {
  const st = w.state;
  switch (t.kind) {
    case 'valuation':
      return st.company.valuation;
    case 'shipped':
      return st.stats.shipped;
    case 'trashed':
      return st.stats.trashed;
    case 'agents':
      return w.layout().machines.filter((m) => isAgent(m.type)).length;
  }
}

/** One-off remarks once the player is past onboarding, in the narrator's current voice. */
function checkRemarks(w: World): void {
  if (!w.state.tutorial.done) return;
  const voice = remarkVoice(w.state.milestonesReached.length);
  for (const r of REMARKS) {
    if (w.state.tutorial.narrated.includes(`remark:${r.id}`)) continue;
    if (measure(w, r.trigger) >= r.trigger.atLeast) narrateOnce(w, `remark:${r.id}`, () => w.narrate({ voice, text: r.text }));
  }
}
