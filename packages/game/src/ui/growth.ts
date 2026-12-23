/**
 * Growth window: valuation, how production grew over the game, the slowest link in the line, and a
 * benchmark of each closed funding round against the player's best runs. Numbers come from the sim;
 * personal bests across games are a player record kept in localStorage.
 */
import { benchmarks, companyView, growthView, slowestLink, type Benchmark, type Sim } from '@autonation/sim';
import type { Controller } from '../controller';
import { playRoundClosed } from '../sound';
import { fmt, money } from './format';

const BESTS_KEY = 'autonation-bests';
type Bests = Record<string, { featuresPerMinute: number; energyPerFeature: number; defectRate: number }>;

function loadBests(): Bests {
  try {
    return JSON.parse(localStorage.getItem(BESTS_KEY) ?? '{}') as Bests;
  } catch {
    return {};
  }
}

/** Best of every run before this round's: so the window can say "new best" for the run that set it. */
let bestsBefore: Bests = loadBests();

function remember(b: Benchmark): void {
  const all = loadBests();
  const old = all[b.round];
  all[b.round] = old
    ? {
        featuresPerMinute: Math.max(old.featuresPerMinute, b.featuresPerMinute),
        energyPerFeature: b.energyPerFeature > 0 ? Math.min(old.energyPerFeature || Infinity, b.energyPerFeature) : old.energyPerFeature,
        defectRate: Math.min(old.defectRate, b.defectRate),
      }
    : { featuresPerMinute: b.featuresPerMinute, energyPerFeature: b.energyPerFeature, defectRate: b.defectRate };
  localStorage.setItem(BESTS_KEY, JSON.stringify(all));
}

/** Watches for closed rounds: plays the fanfare and records the round's benchmark as a personal best. */
export function mountCompanyWatch(ctl: Controller): () => void {
  let sim: Sim | null = null;
  let seen = 0;
  return () => {
    const list = benchmarks(ctl.sim);
    if (ctl.sim !== sim) {
      // A new or loaded game: what it already holds is not news.
      sim = ctl.sim;
      seen = list.length;
      bestsBefore = loadBests();
      return;
    }
    if (list.length <= seen) return;
    for (const b of list.slice(seen)) remember(b);
    seen = list.length;
    playRoundClosed();
  };
}

/** A small line chart as SVG: one series over game minutes. */
function chart(points: { x: number; y: number }[], label: (y: number) => string, cls: string): string {
  const W = 420, H = 110, P = 4;
  if (points.length < 2) return `<p class="hint">Not enough history yet: check back in a minute of game time.</p>`;
  const maxX = points[points.length - 1]!.x;
  const maxY = Math.max(...points.map((p) => p.y)) || 1;
  const sx = (x: number) => P + (x / maxX) * (W - 2 * P);
  const sy = (y: number) => H - P - (y / maxY) * (H - 2 * P);
  const line = points.map((p) => `${sx(p.x).toFixed(1)},${sy(p.y).toFixed(1)}`).join(' ');
  const area = `${sx(points[0]!.x).toFixed(1)},${H - P} ${line} ${sx(maxX).toFixed(1)},${H - P}`;
  return (
    `<svg class="growthchart ${cls}" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img">` +
    `<polygon class="area" points="${area}"/><polyline class="line" points="${line}"/></svg>` +
    `<div class="axis"><span>0 min</span><span>top: ${label(maxY)}</span><span>${fmt(Math.round(maxX * 10) / 10)} min</span></div>`
  );
}

function linksHtml(ctl: Controller): string {
  const { links, slowest } = slowestLink(ctl.sim);
  if (!slowest) return '<p class="hint">Build a line to a shipping dock to see what holds it back.</p>';
  const top = links[0]!.featuresPerMinute || 1;
  const rows = links.map((l) => {
    const why = l.limitedBy === 'power' ? ' · short of power' : l.limitedBy === 'compute' ? ' · short of compute' : '';
    const isSlowest = l === slowest;
    return (
      `<li class="${isSlowest ? 'slowest' : ''}"><div class="roundhead"><span>${l.name} ×${l.count}${isSlowest ? ' <strong>← slowest</strong>' : ''}</span>` +
      `<span class="num">${fmt(Math.round(l.featuresPerMinute * 10) / 10)} features/min${why}</span></div>` +
      `<div class="bar"><div style="width:${Math.max(2, (100 * l.featuresPerMinute) / top)}%"></div></div></li>`
    );
  });
  return (
    `<p class="hint">What each kind of machine could feed at its current speed. The line ships no faster than its slowest link: ` +
    `<strong>${slowest.name}</strong>.</p><ol class="links">${rows.join('')}</ol>`
  );
}

function benchmarksHtml(sim: Sim): string {
  const list = benchmarks(sim);
  if (!list.length) return '<p class="hint">Close a funding round to get its benchmark.</p>';
  const star = (better: boolean) => (better ? ' <span class="best" title="Your best run">★</span>' : '');
  const rows = list.map((b) => {
    const best = bestsBefore[b.round];
    const mins = Math.floor(b.seconds / 60);
    const secs = String(Math.round(b.seconds % 60)).padStart(2, '0');
    return (
      `<tr><td>${b.round}</td><td class="num">${mins}:${secs}</td>` +
      `<td class="num">${fmt(Math.round(b.featuresPerMinute * 10) / 10)}${star(!best || b.featuresPerMinute > best.featuresPerMinute)}</td>` +
      `<td class="num">${fmt(Math.round(b.energyPerFeature))}${star(!best || (b.energyPerFeature > 0 && b.energyPerFeature < best.energyPerFeature))}</td>` +
      `<td class="num">${Math.round(b.defectRate * 100)}%${star(!best || b.defectRate < best.defectRate)}</td></tr>`
    );
  });
  return (
    `<p class="hint">Three things that trade off: speed, power and quality. ★ marks a best across your games on this device.</p>` +
    `<table class="bench"><thead><tr><th>Round</th><th>Time</th><th>Features/min</th><th>MJ/feature</th><th>Defects</th></tr></thead>` +
    `<tbody>${rows.join('')}</tbody></table>`
  );
}

export function growthHtml(ctl: Controller): string {
  const sim = ctl.sim;
  const c = companyView(sim);
  const pts = growthView(sim);
  return (
    `<div class="modalhead"><h2>Growth</h2><button data-close>✕</button></div>` +
    `<div class="valuation-big"><span class="num">${money(c.valuation)}</span>` +
    `<span class="hint">valuation · each feature adds ${money(c.featureValue)} (hype ×${fmt(c.hypeMultiple)})</span></div>` +
    `<h3>Features shipped per minute</h3>${chart(pts.map((p) => ({ x: p.minute, y: p.featuresPerMinute })), (y) => `${fmt(Math.round(y * 10) / 10)}/min`, 'ship')}` +
    `<h3>Valuation</h3>${chart(pts.map((p) => ({ x: p.minute, y: p.valuation })), money, 'value')}` +
    `<h3>Slowest link</h3>${linksHtml(ctl)}` +
    `<h3>Benchmarks</h3>${benchmarksHtml(sim)}`
  );
}
