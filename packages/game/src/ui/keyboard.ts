/** Keyboard shortcuts (tools, rotate, pause, undo, nudge). Pan keys live with the map input. */
import type { Controller } from '../controller';
import { TOOLS } from './tools';

export function mountKeyboard(ctl: Controller): void {
  const shift = (e: KeyboardEvent) => (ctl.keepTool = e.shiftKey);
  window.addEventListener('keyup', shift);
  window.addEventListener('blur', () => (ctl.keepTool = false));
  window.addEventListener('keydown', (e) => {
    shift(e);
    if (e.target instanceof HTMLSelectElement) return;
    const k = e.key.toUpperCase();
    // Ctrl+Z (Cmd+Z on macOS) undoes the last build step; it must not also pick the Power line tool.
    if (e.ctrlKey || e.metaKey) {
      if (k === 'Z' && !e.shiftKey) {
        e.preventDefault();
        ctl.undo();
      }
      return;
    }
    const t = TOOLS.find((t) => t.key === k);
    if (t) return ctl.setTool(t.tool);
    if (k === 'R') ctl.rotate();
    if (k === 'P') {
      ctl.speed = ctl.speed === 0 ? 1 : 0;
      ctl.changed();
    }
    if (k === 'ESCAPE') {
      if (ctl.tool.kind === 'move' && ctl.selection) ctl.clearSelection();
      else ctl.setTool({ kind: 'inspect' });
    }
    if (ctl.tool.kind === 'move' && ctl.selection) {
      const arrows: Record<string, [number, number]> = { ARROWUP: [0, -1], ARROWDOWN: [0, 1], ARROWLEFT: [-1, 0], ARROWRIGHT: [1, 0] };
      const d = arrows[k];
      if (d) {
        e.preventDefault();
        ctl.nudge(d[0], d[1]);
      }
    }
  });
}
