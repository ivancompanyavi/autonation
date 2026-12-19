/** Funding rounds window: every round, its pitch, its progress and what it unlocks. Numbers come from the sim. */
import { fundingRounds } from '@autonation/sim';
import type { Controller } from '../controller';
import { money } from './format';

const ICON = { closed: '✅', current: '🎯', locked: '🔒', 'coming-soon': '⏳' } as const;
const STATUS = { closed: 'Closed', current: 'Pitching now', locked: 'Later', 'coming-soon': 'Coming in a later build' } as const;

export function roundsHtml(ctl: Controller): string {
  const rows = fundingRounds(ctl.sim).map((r) => {
    const pitch = r.pitch
      ? `<div class="pitch">${r.pitch}${r.requiresModel ? `, with model ${r.requiresModel} trained` : ''} <span class="num">${r.price ? money(r.price) : ''}</span></div>`
      : r.status === 'closed'
        ? '<div class="pitch muted">Where every company starts.</div>'
        : '';
    const unlocks = r.unlocks.length ? `<div class="unlocks">Unlocks: ${r.unlocks.join(', ')}</div>` : '';
    return `<li class="round ${r.status}"><div class="roundhead"><span>${ICON[r.status]} <strong>${r.round}</strong></span><span class="muted">${STATUS[r.status]}</span></div>${pitch}${unlocks}</li>`;
  });
  return (
    `<div class="modalhead"><h2>Funding rounds</h2><button data-close>✕</button></div>` +
    `<p class="hint">Each round closes when you buy its pitch in Research. Pitches are expensive on purpose: buy upgrades that make money first. Later pitches also want a newer model trained. No deadlines; they will wait. They always do.</p>` +
    `<ol class="rounds">${rows.join('')}</ol>`
  );
}
