/** The window over the map: funding rounds or the model designer. Rebuilt only when what it shows changes. */
import type { Controller } from '../controller';
import { designerClick, designerContext, designerHtml, designerPaint } from './designer';
import { $ } from './format';
import { roundsHtml } from './rounds';

export function mountOverlay(ctl: Controller): () => void {
  const el = $('modal');
  let shown = '';
  el.addEventListener('click', (ev) => {
    const t = ev.target as HTMLElement;
    if (t === el || t.closest('[data-close]')) return ctl.closeOverlay();
    const o = ctl.overlay;
    if (o?.kind === 'designer') designerClick(ctl, o.model, t);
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
    const html = !o ? '' : o.kind === 'rounds' ? roundsHtml(ctl) : designerHtml(ctl, o.model);
    el.hidden = !o;
    if (html !== shown) {
      el.innerHTML = `<div class="modalbox">${html}</div>`;
      shown = html;
    }
  };
}
