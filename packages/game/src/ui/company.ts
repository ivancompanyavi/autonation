/** Company actions: upgrade all, training run, save/load, sample line, new game. */
import { modelDesignerUnlocked } from '@autonation/sim';
import type { Controller } from '../controller';
import { $ } from './format';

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
  const upgradeAll = mk('Upgrade all', () => ctl.act({ kind: 'upgradeAll' }));
  upgradeAll.title = 'Switch every agent to the newest model. Surely fine.';
  const train = mk('Start training run…', () => {
    ctl.setTool({ kind: 'train' });
    ctl.say('Click a compute line or server: that network will train the next model.');
  });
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
  mk('Sample line', () => ctl.loadSampleLine());
  mk('New game', () => ctl.newGame());
  actions.append(row);

  return () => {
    const st = ctl.sim.state;
    train.disabled = !!st.training || ctl.sim.availableResearch().length === 0;
    designer.classList.toggle('locked', !modelDesignerUnlocked(st));
  };
}
