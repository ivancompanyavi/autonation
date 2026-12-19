/** Top bar: speed controls, clock, milestone, models and training progress. */
import { TICKS_PER_SECOND, cashView, companyView, currentRound, researchView, workforce } from '@autonation/sim';
import type { Controller } from '../controller';
import { isMuted, setMuted } from '../sound';
import { $, money } from './format';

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
  roundEl.title = 'Research: upgrades and the pitch';
  roundEl.onclick = () => {
    ctl.overlay = { kind: 'research' };
    ctl.changed();
  };

  // Valuation: the number that goes up. It pulses when it changes and opens the growth window.
  const valueEl = $('valuation');
  valueEl.classList.add('clickable');
  valueEl.title = 'Company valuation. Click for growth.';
  valueEl.onclick = () => {
    ctl.overlay = { kind: 'growth' };
    ctl.changed();
  };
  let shownValue = '';

  const muteEl = $('mute');
  const showMute = () => {
    muteEl.textContent = isMuted() ? '🔇' : '🔊';
    muteEl.title = isMuted() ? 'Sound off' : 'Sound on';
  };
  muteEl.onclick = () => {
    setMuted(!isMuted());
    showMute();
  };
  showMute();

  return () => {
    const sim = ctl.sim;
    const value = `💰 ${money(companyView(sim).valuation)}`;
    if (value !== shownValue) {
      valueEl.textContent = value;
      if (shownValue) {
        valueEl.classList.remove('pulse');
        void valueEl.offsetWidth; // restart the animation
        valueEl.classList.add('pulse');
      }
      shownValue = value;
    }
    // Cash: the bank. A sandbox has no bank.
    const cash = cashView(sim);
    const cashEl = $('cash');
    cashEl.hidden = !cash;
    if (cash) {
      cashEl.textContent = `🏦 ${money(cash.cash)}`;
      cashEl.title = `Cash in the bank. Each shipped feature brings in ${money(cash.revenuePerFeature)}; closing a round raises more. Spend it in Research.`;
    }
    const st = sim.state;
    for (const b of speedEl.querySelectorAll('button'))
      b.classList.toggle('active', Number((b as HTMLElement).dataset.speed) === ctl.speed);
    const unlocked = sim.modelsUnlocked();
    const secs = Math.floor(st.tick / TICKS_PER_SECOND);
    $('clock').textContent = `⏱ ${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
    const ms = sim.milestoneProgress();
    roundEl.textContent = ms
      ? `💼 ${ms.round} pitch: ${cash ? money(ms.price) : 'free'}${ms.requiresModel ? ` + model ${ms.requiresModel}${ms.modelReady ? ' ✓' : ''}` : ''}`
      : `🏆 ${currentRound(sim)} closed. The company runs itself now. You may watch.`;
    roundEl.title = ms ? `${ms.round}: ${ms.name}. Click to open Research and buy the pitch.` : roundEl.textContent;
    // People: developers on the map, and how much of the work is still human.
    const wf = workforce(sim);
    const wfEl = $('workforce');
    wfEl.textContent = `🧑 ${wf.developers} · ${Math.round(wf.humanWork * 100)}% human`;
    wfEl.title = 'Developers on the map (on belts, waiting and at work), and the share of recent code written by people.';
    $('models').textContent = `🤖 Models: ${unlocked.join(', ')} · Shipped: ${st.stats.shipped}`;
    const train = researchView(sim).training;
    const trainEl = $('training');
    if (train) {
      const pct = Math.floor(train.progress * 100);
      trainEl.innerHTML = `🧠 ${train.name}: <span class="tbar"><span style="width:${pct}%"></span></span> ${pct}%`;
    } else {
      const avail = sim.availableResearch();
      trainEl.textContent = avail.length ? '🧠 A training run is available: start one' : '';
    }
  };
}
