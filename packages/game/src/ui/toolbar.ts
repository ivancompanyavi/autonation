/** Left sidebar: tool buttons, model picker and controls help. */
import { MODELS } from '@autonation/sim';
import type { Controller, Tool } from '../controller';
import { $ } from './format';
import { TOOLS, sameTool } from './tools';

/** Builds the toolbar; returns its render function. */
export function mountToolbar(ctl: Controller): () => void {
  const toolbar = $('toolbar');
  const buttons: Array<[HTMLButtonElement, Tool]> = [];
  const heading = document.createElement('h3');
  heading.textContent = 'Build';
  toolbar.append(heading);
  for (const t of TOOLS) {
    const b = document.createElement('button');
    b.innerHTML = `${t.label}<span class="key">${t.key}</span>`;
    b.onclick = () => ctl.setTool(t.tool);
    toolbar.append(b);
    buttons.push([b, t.tool]);
  }
  const modelHeading = document.createElement('h3');
  modelHeading.textContent = 'Model for new agents';
  modelHeading.style.marginTop = '10px';
  const modelSelect = document.createElement('select');
  modelSelect.onchange = () => {
    ctl.model = modelSelect.value;
  };
  const hint = document.createElement('p');
  hint.className = 'hint';
  hint.innerHTML =
    'Left click: use tool<br>Right click: remove (while building: stop building)<br>Move (M): drag a box or click a building, then drag it; arrows nudge<br>Drag: paint belts and lines<br>R: rotate · P: pause<br>Ctrl/Cmd+Z: undo<br>WASD / middle drag: pan<br>Wheel: zoom';
  toolbar.append(modelHeading, modelSelect, hint);


  return () => {
    for (const [b, tool] of buttons) b.classList.toggle('active', sameTool(tool, ctl.tool));
    const unlocked = ctl.sim.modelsUnlocked();
    if (modelSelect.options.length !== unlocked.length) {
      modelSelect.innerHTML = MODELS.filter((m) => unlocked.includes(m.id))
        .map((m) => `<option value="${m.id}">Model ${m.id}</option>`)
        .join('');
      if (!unlocked.includes(ctl.model)) ctl.model = unlocked[0]!;
    }
    modelSelect.value = ctl.model;
  };
}
