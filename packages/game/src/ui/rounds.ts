/** Funding rounds window: every round, its pitch, its progress and what it unlocks. Numbers come from the sim. */
import { fundingRounds } from '@autonation/sim';
import type { Controller } from '../controller';

const ICON = { closed: '✅', current: '🎯', locked: '🔒', 'coming-soon': '⏳' } as const;
const STATUS = { closed: 'Closed', current: 'Pitching now', locked: 'Later', 'coming-soon': 'Coming in a later build' } as const;

export function roundsHtml(ctl: Controller): string {
  const rows = fundingRounds(ctl.sim).map((r) => {
    const pct = r.target ? Math.round((100 * (r.count ?? 0)) / r.target) : 0;
    const pitch = r.pitch
      ? `<div class="pitch">${r.pitch}${r.maxHumans !== undefined ? `, with at most ${r.maxHumans} human${r.maxHumans === 1 ? '' : 's'} at work` : ''} <span class="num">${r.count}/${r.target}</span></div>` +
        (r.status === 'current' ? `<div class="bar"><div style="width:${pct}%"></div></div>` : '')
      : r.status === 'closed'
        ? '<div class="pitch muted">Where every company starts.</div>'
        : '';
    const unlocks = r.unlocks.length ? `<div class="unlocks">Unlocks: ${r.unlocks.join(', ')}</div>` : '';
    return `<li class="round ${r.status}"><div class="roundhead"><span>${ICON[r.status]} <strong>${r.round}</strong></span><span class="muted">${STATUS[r.status]}</span></div>${pitch}${unlocks}</li>`;
  });
  return (
    `<div class="modalhead"><h2>Funding rounds</h2><button data-close>✕</button></div>` +
    `<p class="hint">Each round closes with a pitch: ship what the investors ask for. Later term sheets also cap how many humans may still work here. No deadlines; they will wait. They always do.</p>` +
    `<ol class="rounds">${rows.join('')}</ol>`
  );
}
