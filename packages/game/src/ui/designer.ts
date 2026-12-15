/**
 * Model designer window ("Inside the agent"): a model's blueprint on a small grid of inference pieces.
 * Everything shown comes from the sim's `modelDesigner` view; edits are queued as actions.
 */
import { modelDesigner, type ModelDesignerView, type PieceType } from '@autonation/sim';
import type { Controller } from '../controller';
import { fmt } from './format';

function statsTable(v: ModelDesignerView): string {
  const cell = (now: number, draft: number | undefined, unit: string, lowerIsBetter: boolean) => {
    if (draft === undefined || Math.abs(draft - now) < 1e-9) return `<td class="num">${fmt(now)} ${unit}</td>`;
    const better = lowerIsBetter ? draft < now : draft > now;
    return `<td class="num">${fmt(now)} → <span class="${better ? 'ok' : 'bad'}">${fmt(draft)}</span> ${unit}</td>`;
  };
  const rows = v.roles.map((r) => {
    const d = r.draft ?? undefined;
    return (
      `<tr><th>${r.name}</th>` +
      cell(Math.round(r.now.perMinute * 10) / 10, d && Math.round(d.perMinute * 10) / 10, '/min', false) +
      cell(r.now.compute, d?.compute, 'tok/s', true) +
      cell(r.now.power, d?.power, 'MW', true) +
      `</tr>`
    );
  });
  return (
    `<table class="bpstats"><tr><th></th><th>Speed</th><th>Compute</th><th>Power</th></tr>${rows.join('')}</table>` +
    `<p class="hint">Failure rate stays at ${fmt(v.failureRate * 100)}%: inference pieces make a model faster or cheaper, never smarter. Smarter takes a training run.</p>`
  );
}

export function designerHtml(ctl: Controller, model: string): string {
  const v = modelDesigner(ctl.sim, model);
  const models = ctl.sim.modelsUnlocked();
  const tabs = models
    .map((m) => `<button data-model="${m}" class="${m === model ? 'active' : ''}">Model ${m}</button>`)
    .join('');
  const byCell = new Map(v.pieces.map((p) => [`${p.x},${p.y}`, p]));
  const cells: string[] = [];
  for (let y = 0; y < v.height; y++) {
    for (let x = 0; x < v.width; x++) {
      const p = byCell.get(`${x},${y}`);
      const label = !p ? '' : p.piece === 'cable' ? cableSvg(byCell, x, y) : p.name;
      cells.push(
        `<div class="bpcell${p ? ` piece-${p.piece}` : ''}" data-x="${x}" data-y="${y}" title="${p ? p.name : 'Empty'}">${label}</div>`,
      );
    }
  }
  const palette = v.palette
    .map(
      (p) =>
        `<button data-piece="${p.piece}" class="piece-${p.piece}${ctl.designerPiece === p.piece ? ' active' : ''}">` +
        `${p.name} <span class="muted">${p.piece === 'cable' ? p.used : `${p.used}/${p.max}`}</span></button>`,
    )
    .join('');
  const eraser = `<button data-piece="" class="${ctl.designerPiece === null ? 'active' : ''}">🧽 Remove</button>`;
  const chosen = v.palette.find((p) => p.piece === ctl.designerPiece);
  const about = chosen
    ? `<h3>${chosen.name}</h3><p>${chosen.summary}</p><p class="hint"><strong>How it really works:</strong> ${chosen.reality}</p>`
    : `<p class="hint">Tap or drag over pieces and cables to remove them.</p>`;
  const problems = [
    ...v.draft.errors.map((e) => `<li class="bad">${e}</li>`),
    ...v.draft.notes.map((n) => `<li class="muted">${n}</li>`),
  ];
  return (
    `<div class="modalhead"><h2>Inside the agent</h2><div class="row">${tabs}</div><button data-close>✕</button></div>` +
    `<p class="hint">One blueprint per model: every agent running model ${model} uses it. Pieces connect only through cables, like lines on the map. Pick a piece or Cable, then tap or drag across cells.</p>` +
    `<div class="designer"><div class="palette">${palette}${eraser}</div>` +
    `<div class="bpwrap"><div class="bpgrid" style="grid-template-columns: repeat(${v.width}, minmax(0, 1fr))">${cells.join('')}</div>` +
    `<div class="bpflow muted">task → tokens → … → code</div>` +
    (problems.length ? `<ul class="bpissues">${problems.join('')}</ul>` : `<p class="ok bpissues">Blueprint works.</p>`) +
    statsTable(v) +
    `<div class="row"><button data-apply ${v.changed && v.draft.valid ? '' : 'disabled'}>Apply to every model ${model} agent</button>` +
    `<button data-discard ${v.changed ? '' : 'disabled'}>Discard changes</button></div></div>` +
    `<div class="about">${about}</div></div>`
  );
}

/** Clicks inside the designer: pick a piece, place or remove it, switch model, apply or discard. */
export function designerClick(ctl: Controller, model: string, t: HTMLElement): void {
  const b = t.closest('button');
  if (!b) return;
  if (b.dataset.model) {
    ctl.overlay = { kind: 'designer', model: b.dataset.model };
  } else if (b.dataset.piece !== undefined) {
    ctl.designerPiece = b.dataset.piece || null;
  } else if ('apply' in b.dataset) {
    ctl.act({ kind: 'blueprintApply', model });
  } else if ('discard' in b.dataset) {
    ctl.act({ kind: 'blueprintDiscard', model });
  } else return;
  ctl.changed();
}

/** Draw a cable cell: a line from its centre towards every neighbouring cable or piece. */
function cableSvg(byCell: Map<string, { piece: string }>, x: number, y: number): string {
  const arms = [
    [0, -1, '50,50 50,0'],
    [1, 0, '50,50 100,50'],
    [0, 1, '50,50 50,100'],
    [-1, 0, '50,50 0,50'],
  ] as const;
  const lines = arms
    .filter(([dx, dy]) => byCell.has(`${x + dx},${y + dy}`))
    .map(([, , pts]) => `<polyline points="${pts}"/>`)
    .join('');
  return `<svg viewBox="0 0 100 100" preserveAspectRatio="none">${lines}<circle cx="50" cy="50" r="9"/></svg>`;
}

/** Place the chosen piece (or remove, with the eraser) on the cell under a pointer. */
export function designerPaint(ctl: Controller, model: string, cell: HTMLElement): void {
  const x = Number(cell.dataset.x);
  const y = Number(cell.dataset.y);
  const occupied = cell.classList.length > 1;
  if (ctl.designerPiece) {
    if (cell.classList.contains(`piece-${ctl.designerPiece}`)) return;
    ctl.act({ kind: 'blueprintPlace', model, piece: ctl.designerPiece as PieceType, x, y });
  } else if (occupied) ctl.act({ kind: 'blueprintRemove', model, x, y });
  ctl.changed();
}

/** Right-click a placed piece to remove it, as on the map. */
export function designerContext(ctl: Controller, model: string, t: HTMLElement): boolean {
  const b = t.closest<HTMLElement>('.bpcell');
  if (!b) return false;
  ctl.act({ kind: 'blueprintRemove', model, x: Number(b.dataset.x), y: Number(b.dataset.y) });
  ctl.changed();
  return true;
}
