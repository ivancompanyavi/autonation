/** Top bar: speed controls, clock, milestone, models and training progress. */
import { RESEARCH, TICKS_PER_SECOND, currentRound } from '@autonation/sim';
import type { Controller } from '../controller';
import { $ } from './format';

/** Builds the speed buttons; returns the top bar's render function. */
export function mountTopbar(ctl: Controller): () => void {
  // Speed controls
  const speedEl = $('speed');
  for (const [label, s] of [['⏸', 0], ['1×', 1], ['2×', 2], ['4×', 4], ['8×', 8]] as const) {
    const b = document.createElement('button');
    b.textContent = label;
    b.dataset.speed = String(s);
    b.onclick = () => {
      ctl.speed = s;
      ctl.changed();
    };
    speedEl.append(b);
  }

  const roundEl = $('milestone');
  roundEl.classList.add('clickable');
  roundEl.title = 'Funding rounds';
  roundEl.onclick = () => {
    ctl.overlay = { kind: 'rounds' };
    ctl.changed();
  };

  return () => {
    const sim = ctl.sim;
    const st = sim.state;
    for (const b of speedEl.querySelectorAll('button'))
      b.classList.toggle('active', Number((b as HTMLElement).dataset.speed) === ctl.speed);
    const unlocked = sim.modelsUnlocked();
    const secs = Math.floor(st.tick / TICKS_PER_SECOND);
    $('clock').textContent = `⏱ ${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
    const ms = sim.milestoneProgress();
    roundEl.textContent = ms
      ? `💼 ${ms.round} pitch: ${ms.name} (${ms.count}/${ms.target})`
      : `🏆 ${currentRound(sim)} closed. Investors are thrilled. They want more AI.`;
    $('models').textContent = `🤖 Models: ${unlocked.join(', ')} · Shipped: ${st.stats.shipped}`;
    if (st.training) {
      const r = RESEARCH.find((r) => r.id === st.training!.research)!;
      $('training').innerHTML = `🧠 ${r.name}: ${Math.floor((100 * st.training.progress) / r.ticks)}%`;
    } else {
      const avail = sim.availableResearch();
      $('training').textContent = avail.length ? '🧠 Research available: start a training run' : '';
    }
  };
}
