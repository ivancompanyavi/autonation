/**
 * Screen layouts, decided in one place. The breakpoints live here only: this sets
 * `<html data-layout="…">` and style.css styles the phone layouts by that attribute,
 * so CSS and TS never disagree on what counts as a phone.
 *
 * - desktop: the default (the game is desktop-first).
 * - phone-portrait: narrow screens; the side panels fold into a bottom sheet.
 * - phone-landscape: short screens; the side panels fold into a drawer on the right.
 */
export const PHONE_MAX_WIDTH = 820;
export const PHONE_MAX_HEIGHT = 500;

export type Layout = 'desktop' | 'phone-portrait' | 'phone-landscape';

const short = matchMedia(`(max-height: ${PHONE_MAX_HEIGHT}px)`);
const narrow = matchMedia(`(max-width: ${PHONE_MAX_WIDTH}px)`);

export function currentLayout(): Layout {
  if (short.matches) return 'phone-landscape';
  if (narrow.matches) return 'phone-portrait';
  return 'desktop';
}

export const isPhoneLayout = (): boolean => currentLayout() !== 'desktop';

/** Keep `<html data-layout>` in step with the screen. Call once, before the UI mounts. */
export function watchLayout(onChange: (layout: Layout) => void = () => undefined): void {
  const apply = () => {
    const layout = currentLayout();
    if (document.documentElement.dataset.layout === layout) return;
    document.documentElement.dataset.layout = layout;
    onChange(layout);
  };
  short.addEventListener('change', apply);
  narrow.addEventListener('change', apply);
  apply();
}
