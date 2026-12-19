/** The window over the map: funding rounds, research, growth or the model designer. Rebuilt only when what it shows changes. */
import type { Controller } from '../controller';
import { designerClick, designerContext, designerHtml, designerPaint } from './designer';
import { $ } from './format';
import { growthHtml } from './growth';
import { researchClick, researchHtml } from './research';
import { roundsHtml } from './rounds';

export function mountOverlay(ctl: Controller): () => void {
  const el = $('modal');
  let shown = '';
  el.addEventListener('click', (ev) => {
    const t = ev.target as HTMLElement;
    if (t === el || t.closest('[data-close]')) return ctl.closeOverlay();
    const o = ctl.overlay;
    if (o?.kind === 'designer') designerClick(ctl, o.model, t);
    else if (o?.kind === 'research') researchClick(ctl, t);
  });
  // Tap or drag across blueprint cells to lay pieces and cables, like dragging a line on the map.
  let painting: string | null = null;
  const cellAt = (ev: PointerEvent) =>
    (document.elementFromPoint(ev.clientX, ev.clientY) as HTMLElement | null)?.closest<HTMLElement>('.bpcell') ?? null;
  const paint = (ev: PointerEvent) => {
    const o = ctl.overlay;
    const cell = cellAt(ev);
    if (o?.kind !== 'designer' || !cell) return;
    const key = `${cell.dataset.x},${cell.dataset.y}`;
    if (key === painting) return;
    painting = key;
    designerPaint(ctl, o.model, cell);
  };
  el.addEventListener('pointerdown', (ev) => {
    if (ev.button !== 0 || !cellAt(ev)) return;
    ev.preventDefault();
    painting = '';
    paint(ev);
  });
  el.addEventListener('pointermove', (ev) => {
    if (painting !== null) paint(ev);
  });
  window.addEventListener('pointerup', () => (painting = null));
  window.addEventListener('pointercancel', () => (painting = null));
  el.addEventListener('contextmenu', (ev) => {
    const o = ctl.overlay;
    if (o?.kind === 'designer' && designerContext(ctl, o.model, ev.target as HTMLElement)) ev.preventDefault();
  });
  window.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape' && ctl.overlay) ctl.closeOverlay();
  });

  return () => {
    const o = ctl.overlay;
    const html = !o ? '' : o.kind === 'rounds' ? roundsHtml(ctl) : o.kind === 'growth' ? growthHtml(ctl) : o.kind === 'research' ? researchHtml(ctl) : designerHtml(ctl, o.model);
    el.hidden = !o;
    if (html !== shown) {
      patch(el, `<div class="modalbox">${html}</div>`);
      shown = html;
    }
  };
}

/**
 * Updates `el` to `html` but keeps every top-level part of the window that did not change, so a
 * button under a finger (such as ✕) is not swapped out while the window's numbers tick.
 */
function patch(el: HTMLElement, html: string): void {
  const next = document.createElement('div');
  next.innerHTML = html;
  const oldBox = el.firstElementChild;
  const newBox = next.firstElementChild!;
  if (!oldBox || oldBox.className !== newBox.className) {
    el.replaceChildren(newBox);
    return;
  }
  const olds = Array.from(oldBox.children);
  const news = Array.from(newBox.children);
  news.forEach((n, i) => {
    const o = olds[i];
    if (!o) oldBox.append(n);
    else if (!o.isEqualNode(n)) o.replaceWith(n);
  });
  olds.slice(news.length).forEach((o) => o.remove());
}
