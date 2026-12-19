/** Top bar: speed controls, clock, milestone, models and training progress. */
import { RESEARCH, TICKS_PER_SECOND, cashView, companyView, currentRound, workforce } from '@autonation/sim';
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
  roundEl.title = 'Funding rounds';
  roundEl.onclick = () => {
    ctl.overlay = { kind: 'rounds' };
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
    // Cash: the bank and what the humans cost per minute. A sandbox has no bank.
    const cash = cashView(sim);
    const cashEl = $('cash');
    cashEl.hidden = !cash;
    if (cash) {
      cashEl.textContent = `🏦 ${money(cash.cash)}${cash.salariesPerMinute > 0 ? ` · −${money(cash.salariesPerMinute)}/min` : ''}`;
      cashEl.classList.toggle('bad', cash.unpaid);
      cashEl.title =
        `Cash in the bank. Salaries: ${money(cash.salariesPerMinute)} per minute. Each shipped feature brings in ${money(cash.revenuePerFeature)}; closing a round raises more.` +
        (cash.unpaid ? ' The bank is empty: your humans work unpaid, at tired speed.' : '');
    }
    const st = sim.state;
    for (const b of speedEl.querySelectorAll('button'))
      b.classList.toggle('active', Number((b as HTMLElement).dataset.speed) === ctl.speed);
    const unlocked = sim.modelsUnlocked();
    const secs = Math.floor(st.tick / TICKS_PER_SECOND);
    $('clock').textContent = `⏱ ${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
    const ms = sim.milestoneProgress();
    const termSheet = ms?.maxHumans !== undefined ? ` · ≤${ms.maxHumans} humans` : '';
    roundEl.textContent = ms
      ? `💼 ${ms.round} pitch: ${ms.name}${termSheet} (${ms.count}/${ms.target})`
      : `🏆 ${currentRound(sim)} closed. The company runs itself now. You may watch.`;
    roundEl.title = `Funding rounds: ${roundEl.textContent}`;
    // People: how much of the work is still human, and the headcount against the term sheet.
    const wf = workforce(sim);
    const over = wf.maxHumans !== null && wf.humans > wf.maxHumans;
    const wfEl = $('workforce');
    wfEl.textContent = `🧑 ${wf.humans}${wf.maxHumans !== null ? `/${wf.maxHumans}` : ''} · ${Math.round(wf.humanWork * 100)}% human`;
    wfEl.classList.toggle('bad', over);
    wfEl.title = `Humans at work${wf.maxHumans !== null ? ` (the term sheet allows ${wf.maxHumans})` : ''}, and the share of recent code written by people, and people at work (seats: ${wf.seats}, wanted: ${wf.wanted}).${over ? ' Too many humans for this round\'s term sheet: automate some jobs.' : ''}`;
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
