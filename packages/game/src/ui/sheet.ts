/**
 * On phones the side panels (networks, inspector, company) and the log fold away into a
 * sheet over the map: a bottom sheet in portrait, a drawer on the right in landscape.
 * The arrows on the handle come from style.css, since they point a different way per layout.
 * Folded, only its handle shows, with the latest log line so news is not missed.
 * On desktop the sheet is invisible to layout (style.css) and this does nothing.
 */
import type { Controller } from '../controller';
import { isPhoneLayout } from '../layout';
import { $ } from './format';

export function mountSheet(ctl: Controller): () => void {
  const sheet = $('sheet');
  const handle = $('sheet-handle') as HTMLButtonElement;
  const label = document.createElement('span');
  label.className = 'label';
  const news = document.createElement('span');
  news.className = 'news';
  handle.append(label, news);

  const setOpen = (open: boolean) => {
    sheet.classList.toggle('open', open);
    handle.setAttribute('aria-expanded', String(open));
    ctl.changed();
  };
  handle.onclick = () => setOpen(!sheet.classList.contains('open'));
  // A close bar on top of the open sheet, where the eye is, besides the handle below it.
  $('sheet-bar').onclick = () => setOpen(false);

  let lastSelected = ctl.selected;
  let lastNews: unknown = null;
  return () => {
    // Inspecting something on the map unfolds the sheet to show it.
    if (ctl.selected !== lastSelected) {
      lastSelected = ctl.selected;
      if (ctl.selected && isPhoneLayout()) {
        if (!sheet.classList.contains('open')) setOpen(true);
        $('inspector').scrollIntoView({ block: 'nearest' });
      }
    }
    const open = sheet.classList.contains('open');
    const text = open ? 'Hide panels' : 'Panels';
    if (label.textContent !== text) label.textContent = text;
    const last = ctl.log[ctl.log.length - 1];
    if (last !== lastNews) {
      lastNews = last;
      news.textContent = last ? `${last.speaker ? `${last.speaker}: ` : ''}${last.text}` : '';
      news.className = `news ${last?.level ?? ''}`;
    }
  };
}
