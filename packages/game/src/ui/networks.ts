/** Networks panel and the event log. */
import { NARRATOR_VOICES, TICKS_PER_SECOND } from '@autonation/sim';
import type { Controller } from '../controller';
import { $, fmt } from './format';

export function renderNetworks(ctl: Controller): void {
  const sim = ctl.sim;
  // Networks
  const nets = $('networks');
  const lines: string[] = ['<h3>Networks</h3>'];
  for (const kind of ['powerLine', 'computeLine'] as const) {
    sim.networks(kind).forEach((n, i) => {
      const unit = kind === 'powerLine' ? 'MW' : 'tok/s';
      const icon = kind === 'powerLine' ? '⚡' : '🧮';
      const cls = n.ratio < 1 ? 'bad' : 'ok';
      lines.push(
        `<div class="net"><span>${icon} #${i + 1} ${fmt(n.supply)}/${fmt(n.demand)} ${unit}</span><span class="${cls}">${Math.round(n.ratio * 100)}%</span></div>`,
      );
    });
  }
  if (lines.length === 1) lines.push('<p class="hint">No power or compute lines yet.</p>');
  nets.innerHTML = lines.join('');
}

/** Returns a render function that redraws the log only when a new event arrived. */
export function logRenderer(ctl: Controller): () => void {
  let lastLog: unknown = null;
  return () => {
    if (ctl.log[ctl.log.length - 1] !== lastLog) {
      lastLog = ctl.log[ctl.log.length - 1];
      const log = $('log');
      log.innerHTML = ctl.log
        .slice(-60)
        .map((ev) => {
          const who = ev.speaker
            ? `<strong class="speaker" data-voice="${NARRATOR_VOICES.indexOf(ev.speaker)}">${ev.speaker}:</strong> `
            : '';
          return `<div class="${ev.level}${ev.speaker ? ' narrator' : ''}"><span class="tick">[${Math.floor(ev.tick / TICKS_PER_SECOND)}s]</span>${who}${ev.text}</div>`;
        })
        .join('');
      log.scrollTop = log.scrollHeight;
    }
  };
}
