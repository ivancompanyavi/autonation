/** The DOM side panels around the map. Each panel lives in ui/; this wires them to the controller. */
import type { Controller } from './controller';
import { mountCompany } from './ui/company';
import { mountCompanyWatch } from './ui/growth';
import { mountInspectorClicks, renderInspector } from './ui/inspector';
import { mountKeyboard } from './ui/keyboard';
import { mountOverlay } from './ui/overlay';
import { mountSheet } from './ui/sheet';
import { logRenderer, renderNetworks } from './ui/networks';
import { mountToolbar } from './ui/toolbar';
import { mountTopbar } from './ui/topbar';
import { mountTutorial } from './ui/tutorial';

export function mountUI(ctl: Controller): void {
  const panels = [
    mountToolbar(ctl),
    mountTopbar(ctl),
    mountCompany(ctl),
    () => renderNetworks(ctl),
    logRenderer(ctl),
    () => renderInspector(ctl),
    mountOverlay(ctl),
    mountTutorial(ctl),
    mountSheet(ctl),
    mountCompanyWatch(ctl),
  ];
  mountKeyboard(ctl);
  mountInspectorClicks(ctl);
  const render = () => panels.forEach((p) => p());
  ctl.onChange(render);
  setInterval(render, 150);
  render();
}
