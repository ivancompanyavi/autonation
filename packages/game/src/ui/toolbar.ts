/** Left sidebar: tool buttons, model picker and controls help. */
import { MODELS, cashView, connectionTiers, describeBuildingType, isLine } from '@autonation/sim';
import type { Controller, Tool } from '../controller';
import { $, money } from './format';
import { TOOLS, sameTool } from './tools';

/** Builds the toolbar; returns its render function. */
export function mountToolbar(ctl: Controller): () => void {
  const toolbar = $('toolbar');
  const buttons: Array<[HTMLButtonElement, Tool]> = [];
  // Buttons for what is otherwise only a key, so touch screens can do it too.
  const quick = document.createElement('div');
  quick.className = 'row quick';
  const mk = (label: string, title: string, fn: () => void) => {
    const b = document.createElement('button');
    b.textContent = label;
    b.title = title;
    b.onclick = fn;
    quick.append(b);
  };
  mk('⟳ Rotate', 'Rotate the building you are placing, or the one last pointed at (R)', () => ctl.rotate());
  mk('↶ Undo', 'Undo the last build step (Ctrl/Cmd+Z)', () => ctl.undo());
  const heading = document.createElement('h3');
  heading.textContent = 'Build';
  toolbar.append(quick, heading);
  for (const t of TOOLS) {
    const b = document.createElement('button');
    b.className = 'tool';
    b.innerHTML = `<span class="label">${t.label}</span><span class="price"></span><span class="key">${t.key}</span>`;
    b.onclick = () => ctl.setTool(t.tool);
    if (t.tool.kind === 'place') b.title = buildingTooltip(t.tool.type);
    else if (t.tool.kind === 'upgrade') b.title = 'Raise an agent to the newest model, or a belt or line to the fastest tier bought in Research. Drag along a belt to raise it all.';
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
  hint.innerHTML = matchMedia('(pointer: coarse)').matches
    ? 'Tap: use tool (a building is placed once, then back to Inspect)<br>Drag: pan the map (paints with belts, lines, Remove and Move)<br>Two fingers: pan and pinch to zoom<br>Flick to glide · + − ⤢ buttons zoom<br>Remove tool: delete things'
    : 'Left click: use tool (a building is placed once; hold Shift to place several)<br>Right click: remove (while building: stop building)<br>Move (M): drag a box or click a building, then drag it; arrows nudge<br>Drag: paint belts and lines<br>R: rotate · P: pause<br>Ctrl/Cmd+Z: undo<br>WASD / middle drag: pan<br>Wheel or trackpad pinch: zoom at the pointer';
  toolbar.append(modelHeading, modelSelect, hint);


  // On phones the toolbar is one strip that scrolls sideways; fade the edge where more tools hide.
  const markEdges = () => {
    const more = toolbar.scrollWidth - toolbar.clientWidth;
    toolbar.classList.toggle('more-left', more > 1 && toolbar.scrollLeft > 1);
    toolbar.classList.toggle('more-right', more > 1 && toolbar.scrollLeft < more - 1);
  };
  toolbar.addEventListener('scroll', markEdges, { passive: true });

  return () => {
    markEdges();
    // Onboarding locks the toolbar: only what the sim says is buildable shows.
    const buildable = ctl.sim.buildableTypes();
    const cash = cashView(ctl.sim);
    for (const [b, tool] of buttons) {
      b.classList.toggle('active', sameTool(tool, ctl.tool));
      b.hidden = tool.kind === 'place' && !buildable.includes(tool.type);
      if (tool.kind !== 'place') continue;
      // Campaign games show each price and grey out what the bank can't pay for (it stays clickable).
      // Belts and lines show the tier they are laid at now (bought in Research).
      const tier = tool.type === 'belt' || isLine(tool.type) ? connectionTiers(ctl.sim, tool.type).lay : 0;
      const v = describeBuildingType(tool.type, undefined, null, tier);
      const label = b.querySelector<HTMLElement>('.label')!;
      if (label.textContent !== v.name) label.textContent = v.name;
      const price = cash ? v.price : 0;
      const tag = b.querySelector<HTMLElement>('.price')!;
      const text = price > 0 ? money(price) : '';
      if (tag.textContent !== text) tag.textContent = text;
      b.classList.toggle('unaffordable', !!cash && cash.cash < price);
    }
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

/** Hover text for a build button: what it does, what it needs and what it makes, from the sim. */
function buildingTooltip(type: Parameters<typeof describeBuildingType>[0]): string {
  const v = describeBuildingType(type);
  const lines = [v.summary];
  if (v.io) {
    lines.push('', 'Needs:', ...v.io.needs.map((l) => `• ${l.text}`));
    lines.push('', 'Makes:', ...v.io.makes.map((l) => `• ${l.text}`));
  }
  return lines.join('\n');
}
