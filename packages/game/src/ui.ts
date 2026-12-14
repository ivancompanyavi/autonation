import {
  MODELS,
  RESEARCH,
  TICKS_PER_SECOND,
  describeBuildingType,
  describeMachine,
  isAgent,
  isLine,
  lineCapacity,
  maxRates,
  networkUsage,
  type Entity,
  type LineEntity,
  type EntityType,
  type MachineEntity,
  type ModelId,
  type NetworkInfo,
} from '@autonation/sim';
import type { Controller, Tool } from './controller';

interface ToolButton {
  label: string;
  key: string;
  tool: Tool;
}

const PLACE_TOOLS: Array<[EntityType, string, string]> = [
  ['belt', 'Belt', '1'],
  ['coalMine', 'Coal mine', '2'],
  ['generator', 'Generator', '3'],
  ['dataMine', 'Data mine', '4'],
  ['server', 'Server', '5'],
  ['coder', 'Coder agent', '6'],
  ['reviewer', 'Reviewer agent', '7'],
  ['assembler', 'Assembler', '8'],
  ['shipIt', 'Ship it', '9'],
  ['trash', 'Trash', '0'],
  ['powerLine', 'Power line', 'Z'],
  ['computeLine', 'Compute line', 'C'],
];

const TOOLS: ToolButton[] = [
  { label: 'Inspect', key: 'Q', tool: { kind: 'inspect' } },
  ...PLACE_TOOLS.map(([type, label, key]) => ({ label, key, tool: { kind: 'place', type } as Tool })),
  { label: 'Move', key: 'M', tool: { kind: 'move' } },
  { label: 'Remove', key: 'X', tool: { kind: 'remove' } },
  { label: 'Clear jam', key: 'J', tool: { kind: 'clearJam' } },
  { label: 'Upgrade agent', key: 'U', tool: { kind: 'upgrade' } },
];

const FLOW_LABELS: Record<string, string> = {
  coal: 'Coal',
  data: 'Data',
  code: 'Code blocks',
  feature: 'Features',
  reject: 'Rejects',
  item: 'Items',
};

/**
 * Throughput table: average items/min over the last 60 game seconds, next to the full-speed maximum.
 * For a reviewer, "Code blocks" out are the validated ones and rejects are listed apart.
 */
function throughput(ctl: Controller, e: Entity): string {
  const sim = ctl.sim;
  const r = ctl.rates.rates(sim, e.id);
  const max = maxRates(e);
  const rows: string[] = [];
  for (const dir of ['in', 'out'] as const) {
    const keys = new Set([...Object.keys(max?.[dir] ?? {}), ...Object.keys(r?.[dir] ?? {})]);
    if (e.type === 'reviewer' && dir === 'out') keys.add('reject');
    for (const k of keys) {
      const actual = r ? (r[dir][k] ?? 0) : null;
      const cap = max?.[dir][k];
      const value = actual === null ? '…' : String(Math.round(actual));
      const pct = actual !== null && cap ? Math.min(100, (100 * actual) / cap) : null;
      rows.push(
        `<div class="flowrow"><div class="flowhead"><span><span class="muted">${dir === 'in' ? 'In' : 'Out'}</span> ${FLOW_LABELS[k] ?? k}</span>` +
          `<span class="num">${value}${cap === undefined ? '' : `<span class="muted"> / ${Math.round(cap)}</span>`}</span></div>` +
          (cap === undefined
            ? ''
            : `<div class="bar flowbar" title="${pct === null ? '' : `${Math.round(pct)}% of maximum`}"><div style="width:${pct ?? 0}%"></div></div>`) +
          `</div>`,
      );
    }
  }
  if (!rows.length) return '';
  const span = r ? `last ${Math.round(r.seconds)} s` : 'collecting…';
  return `<h3 style="margin-top:10px">Throughput · items/min (${span})</h3>${rows.join('')}`;
}

/**
 * Network panel for a power or compute line: what the network produces against what it consumes.
 * Consumption is capped by supply; when demand exceeds it, the bar turns red and every machine slows.
 */
function networkBars(ctl: Controller, net: NetworkInfo): string {
  const u = networkUsage(ctl.sim, net);
  const title = u.kind === 'powerLine' ? 'Power network' : 'Compute network';
  const short = u.shortfall > 1e-9;
  const pct = u.produced > 0 ? Math.min(100, (100 * u.consumed) / u.produced) : short ? 100 : 0;
  return (
    `<h3 style="margin-top:10px">${title} #${net.index + 1}</h3>` +
    `<div class="flowrow"><div class="flowhead"><span>Consumed / produced</span><span class="num">${fmt(u.consumed)}<span class="muted"> / ${fmt(u.produced)} ${u.unit}</span></span></div>` +
    `<div class="bar flowbar${short ? ' short' : ''}"><div style="width:${pct}%"></div></div></div>` +
    `<dl><dt>Demand</dt><dd>${fmt(u.demand)} ${u.unit}${u.trainingDemand ? ` (incl. ${u.trainingDemand} training run)` : ''}</dd>` +
    `<dt>Satisfied</dt><dd class="${short ? 'bad' : ''}">${Math.round(u.satisfied * 100)}%${short ? ` · short ${fmt(u.shortfall)} ${u.unit}` : ''}</dd>` +
    `<dt>Machines</dt><dd>${u.machines}</dd>` +
    `<dt>Line limit</dt><dd>${fmt(u.capacity)} ${u.unit}${u.capacityBound ? ' (binding)' : ''}</dd></dl>`
  );
}

const $ = (id: string) => document.getElementById(id)!;

function sameTool(a: Tool, b: Tool): boolean {
  return a.kind === b.kind && (a.kind !== 'place' || (b.kind === 'place' && a.type === b.type));
}

const PORT_NAMES: Record<string, [string, string]> = {
  in: ['input', 'inputs'],
  out: ['output', 'outputs'],
  reject: ['reject output', 'reject outputs'],
  power: ['power input', 'power inputs'],
  compute: ['compute input', 'compute inputs'],
};

/** The build-mode card: everything the sim says about a building type. */
function buildingInfo(type: EntityType, model: ModelId): string {
  const v = describeBuildingType(type, model);
  const rows: string[] = [];
  const list = (xs: Array<{ kind: string; perMinute: number }>) =>
    xs.map((x) => `${fmt(x.perMinute)} ${x.kind}/min`).join(', ');
  rows.push(`<dt>Size</dt><dd>${v.size}×${v.size}</dd>`);
  if (isAgent(type)) rows.push(`<dt>Model</dt><dd>${model}</dd>`);
  if (v.failureRate !== undefined) rows.push(`<dt>Failure rate</dt><dd>${fmt(v.failureRate * 100)}% (spec sheet)</dd>`);
  if (v.takes.length) rows.push(`<dt>Takes</dt><dd>${list(v.takes)}</dd>`);
  if (v.makes.length) rows.push(`<dt>Makes</dt><dd>${list(v.makes)}</dd>`);
  if (v.supplies) rows.push(`<dt>Supplies</dt><dd>${fmt(v.supplies.amount)} ${v.supplies.unit}</dd>`);
  if (v.carries) rows.push(`<dt>Carries</dt><dd>up to ${fmt(v.carries.amount)} ${v.carries.unit}</dd>`);
  rows.push(`<dt>Power</dt><dd>${v.power === null ? 'none' : `${fmt(v.power)} MW`}</dd>`);
  if (v.compute !== null) rows.push(`<dt>Compute</dt><dd>${fmt(v.compute)} tok/s</dd>`);
  const ports = Object.entries(v.ports).map(([k, n]) => `${n} ${PORT_NAMES[k]![n === 1 ? 0 : 1]}`);
  if (ports.length) rows.push(`<dt>Ports</dt><dd>${ports.join(', ')}</dd>`);
  return (
    `<h3>${v.name}</h3><p class="hint">${v.summary}</p><dl>${rows.join('')}</dl>` +
    `<p class="hint">R: rotate · Right click: stop building</p>`
  );
}

function fmt(n: number): string {
  return Number.isInteger(n) ? String(n) : n.toFixed(1);
}

export function mountUI(ctl: Controller): void {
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
  mk('Save', () => ctl.save());
  mk('Load', () => ctl.load());
  mk('Sample line', () => ctl.loadSampleLine());
  mk('New game', () => ctl.newGame());
  actions.append(row);

  // Speed controls
  const speedEl = $('speed');
  for (const [label, s] of [['⏸', 0], ['1×', 1], ['2×', 2], ['4×', 4], ['8×', 8]] as const) {
    const b = document.createElement('button');
    b.textContent = label;
    b.dataset.speed = String(s);
    b.onclick = () => {
      ctl.speed = s;
      ctl.changed();
    };
    speedEl.append(b);
  }

  // Keyboard
  window.addEventListener('keydown', (e) => {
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

  let lastLog: unknown = null;
  const render = () => {
    const sim = ctl.sim;
    const st = sim.state;
    for (const [b, tool] of buttons) b.classList.toggle('active', sameTool(tool, ctl.tool));
    for (const b of speedEl.querySelectorAll('button'))
      b.classList.toggle('active', Number((b as HTMLElement).dataset.speed) === ctl.speed);

    const unlocked = sim.modelsUnlocked();
    if (modelSelect.options.length !== unlocked.length) {
      modelSelect.innerHTML = MODELS.filter((m) => unlocked.includes(m.id))
        .map((m) => `<option value="${m.id}">Model ${m.id}</option>`)
        .join('');
      if (!unlocked.includes(ctl.model)) ctl.model = unlocked[0]!;
    }
    modelSelect.value = ctl.model;

    const secs = Math.floor(st.tick / TICKS_PER_SECOND);
    $('clock').textContent = `⏱ ${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
    const ms = sim.milestoneProgress();
    $('milestone').textContent = ms
      ? `🎯 Milestone ${ms.index}: ${ms.name} (${ms.count}/${ms.target})`
      : '🏆 MVP complete. Investors are thrilled. They want more AI.';
    $('models').textContent = `🤖 Models: ${unlocked.join(', ')} · Shipped: ${st.stats.shipped}`;
    if (st.training) {
      const r = RESEARCH.find((r) => r.id === st.training!.research)!;
      $('training').innerHTML = `🧠 ${r.name}: ${Math.floor((100 * st.training.progress) / r.ticks)}%`;
    } else {
      const avail = sim.availableResearch();
      $('training').textContent = avail.length ? '🧠 Research available: start a training run' : '';
    }
    train.disabled = !!st.training || sim.availableResearch().length === 0;

    // Networks
    const nets = $('networks');
    const lines: string[] = ['<h3>Networks</h3>'];
    for (const kind of ['powerLine', 'computeLine'] as const) {
      sim.networks(kind).forEach((n, i) => {
        const unit = kind === 'powerLine' ? 'MW' : 'tok/s';
        const icon = kind === 'powerLine' ? '⚡' : '🧮';
        const cls = n.ratio < 1 ? 'bad' : 'ok';
        lines.push(
          `<div class="net"><span>${icon} #${i + 1} ${fmt(n.supply)}/${fmt(n.demand)} ${unit}</span><span class="${cls}">${Math.round(n.ratio * 100)}%</span></div>`,
        );
      });
    }
    if (lines.length === 1) lines.push('<p class="hint">No power or compute lines yet.</p>');
    nets.innerHTML = lines.join('');

    // Log
    if (ctl.log[ctl.log.length - 1] !== lastLog) {
      lastLog = ctl.log[ctl.log.length - 1];
      const log = $('log');
      log.innerHTML = ctl.log
        .slice(-60)
        .map((ev) => `<div class="${ev.level}"><span class="tick">[${Math.floor(ev.tick / TICKS_PER_SECOND)}s]</span>${ev.text}</div>`)
        .join('');
      log.scrollTop = log.scrollHeight;
    }
    // Inspector
    const insp = $('inspector');
    if (ctl.tool.kind === 'place') {
      // While building: what the chosen building does, before it is placed.
      insp.innerHTML = buildingInfo(ctl.tool.type, ctl.model);
      return;
    }
    const at = ctl.selected ?? ctl.hover;
    const e =
      at &&
      ((at.layer && sim.entityAt(at.x, at.y, at.layer)) ||
        (sim.entityAt(at.x, at.y) ?? sim.entityAt(at.x, at.y, 'computeLine') ?? sim.entityAt(at.x, at.y, 'powerLine')));
    if (!e) {
      insp.innerHTML = '<h3>Inspector</h3><p class="hint">Hover or click something.</p>';
    } else if (e.type === 'belt') {
      const it = e.item;
      // Fake-green blocks are reported as good on purpose: the player has to find out the hard way.
      const desc = it ? (it.kind === 'code' ? `code block (${it.defective && !it.fakeGreen ? 'defective' : 'looks good'}${it.validated ? ', validated' : ''})` : it.kind) : 'empty';
      insp.innerHTML = `<h3>Belt</h3><dl><dt>Carrying</dt><dd>${desc}</dd></dl>${throughput(ctl, e)}`;
    } else if (isLine(e.type)) {
      const t = lineCapacity(e as LineEntity);
      insp.innerHTML = `<h3>${e.type === 'powerLine' ? 'Power line' : 'Compute line'}</h3><p class="hint">${t.tier} tier: carries up to ${t.capacity} ${t.unit}</p>`;
    } else {
      const m = e as MachineEntity;
      const v = describeMachine(sim, m.id)!;
      const rows: string[] = [];
      if (m.model) rows.push(`<dt>Model</dt><dd>${m.model}</dd>`);
      if (v.failureRate !== undefined) rows.push(`<dt>Failure rate</dt><dd>${fmt(v.failureRate * 100)}% (spec sheet)</dd>`);
      rows.push(`<dt>Speed</dt><dd>${Math.round(v.speed * 100)}%</dd>`);
      if (v.power) rows.push(`<dt>Power</dt><dd>${v.power.demand} MW ${v.power.connected ? '' : '(not connected)'}</dd>`);
      if (v.compute) rows.push(`<dt>Compute</dt><dd>${v.compute.demand} tok/s ${v.compute.connected ? '' : '(not connected)'}</dd>`);
      if (v.burning !== undefined) rows.push(`<dt>Burning</dt><dd>${v.burning ? `yes, ${v.supplies!.amount} MW` : 'no coal'}</dd>`);
      else if (v.supplies) rows.push(`<dt>Supplies</dt><dd>${fmt(v.supplies.amount)} ${v.supplies.unit}</dd>`);
      if (v.buffer) rows.push(`<dt>Buffered</dt><dd>${v.buffer.count}/${v.buffer.capacity} waiting</dd>`);
      if (v.jammed) rows.push(`<dt>Status</dt><dd style="color:var(--bad)">JAMMED: a defective block is stuck at the input. Use Clear jam.</dd>`);
      const title = m.type.replace(/([A-Z])/g, ' $1').replace(/^./, (s) => s.toUpperCase());
      insp.innerHTML = `<h3>${title}${isAgent(m.type) ? ' agent' : ''}</h3><dl>${rows.join('')}</dl>${throughput(ctl, m)}`;
    }

    // Lines on the inspected cell (also when they run under a belt or machine): network bars.
    if (at) {
      for (const kind of ['powerLine', 'computeLine'] as const) {
        const net = sim.lineNetworkAt(at.x, at.y, kind);
        if (net) insp.insertAdjacentHTML('beforeend', networkBars(ctl, net));
      }
    }

  };

  ctl.onChange(render);
  setInterval(render, 150);
  render();
}
