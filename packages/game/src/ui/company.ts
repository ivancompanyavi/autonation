/** Company actions: training run, save/load, sample line, new game. Upgrades are manual, one agent at a time (Ivan, Dec 18). */
import { cashView, modelDesignerUnlocked } from '@autonation/sim';
import type { Controller } from '../controller';
import { $, money } from './format';

/** Builds the company buttons; returns their render function. */
export function mountCompany(ctl: Controller): () => void {
  // Side actions
  const actions = $('actions');
  actions.innerHTML = '<h3>Company</h3>';
  const row = document.createElement('div');
  row.className = 'row';
  const mk = (label: string, fn: () => void) => {
    const b = document.createElement('button');
    b.textContent = label;
    b.onclick = fn;
    row.append(b);
    return b;
  };
  const train = mk('Start training run…', () => {
    ctl.setTool({ kind: 'train' });
    ctl.say('Click a compute line or server: that network will train the next model.');
  });
  mk('Research', () => {
    ctl.overlay = { kind: 'research' };
    ctl.changed();
  }).title = 'Buy upgrades with cash, and the pitch that closes the round.';
  mk('Funding rounds', () => {
    ctl.overlay = { kind: 'rounds' };
    ctl.changed();
  });
  mk('Growth', () => {
    ctl.overlay = { kind: 'growth' };
    ctl.changed();
  }).title = 'Valuation, production over time, the slowest link and round benchmarks.';
  const designer = mk('Model designer', () => ctl.openDesigner(ctl.sim.newestModel()));
  designer.title = 'Open a model and rebuild how it runs. Opens at Series A.';
  mk('Save', () => ctl.save());
  mk('Load', () => ctl.load());
  mk('Sample line', () => ctl.loadSampleLine()).title = 'A Series A line, people and AI together, built for you in a sandbox.';
  mk('Garage line', () => ctl.loadGarageLine()).title = 'The people-run first phase, built for you in a sandbox.';
  mk('New game', () => ctl.newGame());
  actions.append(row);

  return () => {
    const st = ctl.sim.state;
    const next = ctl.sim.availableResearch()[0];
    const cash = cashView(ctl.sim);
    const price = next && cash ? (cash.research[next] ?? 0) : 0;
    train.disabled = !!st.training || !next || (!!cash && cash.cash < price);
    const label = price > 0 && !st.training ? `Start training run… ${money(price)}` : 'Start training run…';
    if (train.textContent !== label) train.textContent = label;
    train.title = cash && next && cash.cash < price ? `Not enough cash: the next training run costs ${money(price)}.` : '';
    designer.classList.toggle('locked', !modelDesignerUnlocked(st));
  };
}
