/**
 * Notes over the map: the onboarding step (the narrator's line and what to do) and the current
 * tip. Both come from sim views; this only draws them. Elements are built once and patched,
 * so a button under a finger is never replaced (see input.ts on touch).
 */
import { activeTip, entityName, tutorialView } from '@autonation/sim';
import type { Controller } from '../controller';
import { $ } from './format';

export function mountTutorial(ctl: Controller): () => void {
  const game = $('game');

  const card = document.createElement('div');
  card.id = 'tutorial';
  card.className = 'mapnote';
  card.innerHTML =
    '<div class="notehead"><span class="step" title="Fold or unfold this note"></span><button class="skip" title="Unlock every building and end onboarding">Skip tutorial</button></div>' +
    '<p class="narration"><strong class="speaker"></strong> <span class="said"></span></p>' +
    '<p class="objective"></p><p class="unlocked"></p>';
  card.querySelector<HTMLButtonElement>('.skip')!.onclick = () => ctl.skipTutorial();
  // Tap the header to fold the note down to the objective; a new step unfolds it.
  card.querySelector<HTMLElement>('.step')!.onclick = () => card.classList.toggle('folded');
  let shownStep = 0;

  const tipEl = document.createElement('div');
  tipEl.id = 'tip';
  tipEl.className = 'mapnote';
  tipEl.innerHTML = '<p><strong>Tip:</strong> <span class="text"></span></p><div class="row"><button class="where">Show me</button><button class="ok">Got it</button></div>';
  let tipId = '';
  let tipAt = { x: 0, y: 0 };
  tipEl.querySelector<HTMLButtonElement>('.ok')!.onclick = () => ctl.act({ kind: 'dismissTip', tip: tipId });
  tipEl.querySelector<HTMLButtonElement>('.where')!.onclick = () => {
    ctl.setTool({ kind: 'inspect' });
    ctl.selected = { ...tipAt };
    ctl.changed();
  };

  game.append(card, tipEl);
  const set = (sel: string, text: string, root: HTMLElement = card) => {
    const el = root.querySelector<HTMLElement>(sel)!;
    if (el.textContent !== text) el.textContent = text;
  };

  return () => {
    const view = tutorialView(ctl.sim);
    card.hidden = !view;
    if (view) {
      if (view.step !== shownStep) card.classList.remove('folded');
      shownStep = view.step;
      set('.step', `Onboarding · step ${view.step} of ${view.total} ▾`);
      set('.speaker', `${view.speaker}:`);
      set('.said', view.narration);
      card.dataset.voice = String(view.voice);
      set('.objective', `☐ ${view.objective}`);
      set('.unlocked', view.unlocked.length ? `New in your toolbar: ${view.unlocked.map(entityName).join(', ')}` : '');
    }
    const tip = activeTip(ctl.sim);
    tipEl.hidden = !tip;
    if (tip) {
      tipId = tip.tip;
      tipAt = { x: tip.x, y: tip.y };
      set('.text', tip.text, tipEl);
    }
  };
}
