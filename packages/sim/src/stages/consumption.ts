/**
 * Stage 5: generators burn down, the training run advances, milestones and tutorial steps are checked,
 * then the company (valuation, history, benchmarks, remarks) catches up with the tick.
 */
import { MILESTONES, RESEARCH } from '../config';
import type { World } from '../world';
import { checkTutorial } from '../tutorial';
import { updateCompany } from '../company';
import { burnCoffee } from '../humans';
import { isBurner } from './generation';

export function stageConsumption(w: World): void {
  for (const m of w.layout().machines) {
    if (isBurner(m.type) && m.burn > 0) m.burn--;
    burnCoffee(m);
  }

  const t = w.state.training;
  if (t) {
    const r = RESEARCH.find((r) => r.id === t.research)!;
    const idx = w.trainingNetwork();
    const ratio = idx >= 0 ? w.nets.computeLine[idx]!.ratio : 0;
    t.progress += ratio;
    if (t.progress >= r.ticks) {
      w.state.training = null;
      w.state.completedResearch.push(r.id);
      if (!w.state.unlockedModels.includes(r.unlocksModel)) {
        w.state.unlockedModels.push(r.unlocksModel);
        w.state.stats.shippedSince[r.unlocksModel] = 0;
      }
      w.emit('success', `Model ${r.unlocksModel} is ready: the smartest model ever created.`);
      if (r.narration) w.narrate(r.narration);
    }
  }

  for (const ms of MILESTONES) {
    if (w.state.milestonesReached.includes(ms.index)) continue;
    const count = ms.afterModel
      ? w.state.stats.shippedSince[ms.afterModel]
      : w.state.stats.shipped;
    // The term sheet: the round only closes once few enough humans are at work.
    const humansOk = ms.maxHumans === undefined || humansAtWork(w) <= ms.maxHumans;
    if (count !== undefined && count >= ms.features && humansOk) {
      w.state.milestonesReached.push(ms.index);
      const unlocks = ms.unlocks.length ? ` Unlocked: ${ms.unlocks.join(', ')}.` : '';
      w.emit('success', `${ms.round} round closed: ${ms.name}.${unlocks}`);
      if (ms.narration) w.narrate(ms.narration);
    }
  }

  checkTutorial(w);
  updateCompany(w);
}

/** Humans with a seat right now: what an investor's term sheet counts. */
export function humansAtWork(w: World): number {
  return w.staffing().seated.size;
}
