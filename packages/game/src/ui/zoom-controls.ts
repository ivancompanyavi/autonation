/** On-screen zoom buttons over the map: zoom in, zoom out, and fit the whole map. */
import type { MapInput } from '../input';

export function mountZoomControls(parent: HTMLElement, input: MapInput): void {
  parent.querySelector('.zoomctl')?.remove();
  const box = document.createElement('div');
  box.className = 'zoomctl';
  const buttons: [string, string, () => void][] = [
    ['+', 'Zoom in', () => input.zoomBy(1.25)],
    ['−', 'Zoom out', () => input.zoomBy(0.8)],
    ['⤢', 'Show the whole map', () => input.fitMap()],
  ];
  for (const [label, title, run] of buttons) {
    const b = document.createElement('button');
    b.textContent = label;
    b.title = title;
    b.setAttribute('aria-label', title);
    b.addEventListener('click', run);
    box.append(b);
  }
  parent.append(box);
}
