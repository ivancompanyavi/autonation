/**
 * Research window (Design doc: "Research: a shop of upgrades bought with cash"): the next round's
 * pitch, the model training run's progress, and the upgrades to buy. Every number comes from the
 * sim's researchView; buttons only queue actions.
 */
import { researchView, type UpgradeView } from '@autonation/sim';
import type { Controller } from '../controller';
import { clock, money } from './format';

const price = (n: number) => (n > 0 ? money(n) : 'free');

function upgradeRow(u: UpgradeView): string {
  const button =
    u.status === 'owned'
      ? '<span class="ok">✓ Bought</span>'
      : u.status === 'locked'
        ? `<span class="muted">🔒 ${u.round}</span>`
        : `<button data-buy="${u.id}" ${u.affordable ? '' : 'disabled'}>Buy ${price(u.price)}</button>`;
  return `<li class="upgrade ${u.status}"><div><strong>${u.name}</strong><div class="hint">${u.summary}</div></div>${button}</li>`;
}

export function researchHtml(ctl: Controller): string {
  const v = researchView(ctl.sim);
  const parts: string[] = [
    `<div class="modalhead"><h2>Research</h2>${v.cash !== null ? `<span class="num">🏦 ${money(v.cash)}</span>` : ''}<button data-close>✕</button></div>`,
  ];
  if (v.pitch) {
    const p = v.pitch;
    const why = !p.modelReady ? `Train model ${p.requiresModel} first.` : p.product && !p.product.ready ? `Ship ${p.product.count} of these this round first: ${p.product.name} (${p.product.shipped} so far).` : p.affordable ? '' : 'Not enough cash yet: buy upgrades that make money faster.';
    parts.push(
      `<section class="pitchbox"><div class="roundhead"><span>🎯 <strong>${p.round}</strong>: ${p.name}</span>` +
        `<button data-pitch ${p.affordable ? '' : 'disabled'}>Pitch ${price(p.price)}</button></div>` +
        (why ? `<div class="hint">${why}</div>` : '') +
        `<div class="unlocks">Unlocks: ${p.unlocks.join(', ')}</div></section>`,
    );
  } else {
    parts.push('<section class="pitchbox"><div class="hint">Every funding round is closed. The company runs itself now.</div></section>');
  }
  if (v.training) {
    const t = v.training;
    parts.push(
      `<section class="trainbox"><div class="roundhead"><span>🧠 ${t.name}</span><span class="num">${Math.floor(t.progress * 100)}%` +
        `${t.secondsLeft !== null ? ` · ${clock(t.secondsLeft)} left` : ' · no compute'}</span></div>` +
        `<div class="bar"><div style="width:${(t.progress * 100).toFixed(1)}%"></div></div></section>`,
    );
  }
  parts.push(`<ul class="upgrades">${v.upgrades.map(upgradeRow).join('')}</ul>`);
  return parts.join('');
}

/** A click in the Research window: buy an upgrade or the pitch. */
export function researchClick(ctl: Controller, t: HTMLElement): void {
  const buy = t.closest<HTMLElement>('[data-buy]');
  if (buy) ctl.act({ kind: 'buy', upgrade: buy.dataset.buy! });
  else if (t.closest('[data-pitch]')) ctl.act({ kind: 'pitch' });
  else return;
  ctl.changed();
}
