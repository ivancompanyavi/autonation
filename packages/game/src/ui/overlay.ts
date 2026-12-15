/** The window over the map: funding rounds or the model designer. Rebuilt only when what it shows changes. */
import type { Controller } from '../controller';
import { designerClick, designerContext, designerHtml } from './designer';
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
