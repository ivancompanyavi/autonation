import {
  MODELS,
  RESEARCH,
  TICKS_PER_SECOND,
  computeDemand,
  inputCapacity,
  isAgent,
  isLine,
  maxRates,
  powerDemand,
  type Entity,
  type EntityType,
  type MachineEntity,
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
  return `<h3 style="margin-top:10px">Throughput · items/min (${span})</h3>${rows.join('')}` +
    `<p class="hint">Bar = actual average against the maximum at full speed.</p>`;
}

/**
 * Network panel for a power or compute line: what the network produces against what it consumes.
 * Consumption is capped by supply; when demand exceeds it, the bar turns red and every machine slows.
 */
function networkBars(ctl: Controller, kind: 'powerLine' | 'computeLine', net: NetworkInfo): string {
  const unit = kind === 'powerLine' ? 'MW' : 'tok/s';
  const title = kind === 'powerLine' ? 'Power network' : 'Compute network';
  const usable = Math.min(net.supply, net.capacity);
  const consumed = Math.min(net.demand, usable);
  const short = net.demand > usable + 1e-9;
  const pct = usable > 0 ? Math.min(100, (100 * consumed) / usable) : short ? 100 : 0;
  const t = ctl.sim.state.training;
  const training =
    kind === 'computeLine' && t && ctl.sim.computeNetworkAt(t.x, t.y)?.index === net.index
      ? RESEARCH.find((r) => r.id === t.research)!.computeDemand
      : 0;
  const rows = [
    `<div class="flowrow"><div class="flowhead"><span>Consumed / produced</span><span class="num">${fmt(consumed)}<span class="muted"> / ${fmt(usable)} ${unit}</span></span></div>` +
      `<div class="bar flowbar${short ? ' short' : ''}"><div style="width:${pct}%"></div></div></div>`,
    `<dl><dt>Demand</dt><dd>${fmt(net.demand)} ${unit}${training ? ` (incl. ${training} training run)` : ''}</dd>` +
      `<dt>Satisfied</dt><dd class="${short ? 'bad' : ''}">${Math.round(net.ratio * 100)}%${short ? ` · short ${fmt(net.demand - usable)} ${unit}` : ''}</dd>` +
      `<dt>Machines</dt><dd>${net.machines.length}</dd>` +
      `<dt>Line limit</dt><dd>${fmt(net.capacity)} ${unit}${net.supply > net.capacity ? ' (binding)' : ''}</dd></dl>`,
  ];
  return `<h3 style="margin-top:10px">${title} #${net.index + 1}</h3>${rows.join('')}`;
}

const $ = (id: string) => document.getElementById(id)!;

function sameTool(a: Tool, b: Tool): boolean {
  return a.kind === b.kind && (a.kind !== 'place' || (b.kind === 'place' && a.type === b.type));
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
    'Left click: use tool<br>Right click: remove<br>Move (M): drag a box or click a building, then drag it; arrows nudge<br>Drag: paint belts and lines<br>R: rotate · P: pause<br>WASD / middle drag: pan<br>Wheel: zoom';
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

    // Inspector
    const insp = $('inspector');
    const at = ctl.selected ?? ctl.hover;
    const e = at && (sim.entityAt(at.x, at.y) ?? sim.entityAt(at.x, at.y, 'computeLine') ?? sim.entityAt(at.x, at.y, 'powerLine'));
    if (!e) {
      insp.innerHTML = '<h3>Inspector</h3><p class="hint">Hover or click something.</p>';
    } else if (e.type === 'belt') {
      const it = e.item;
      // Fake-green blocks are reported as good on purpose: the player has to find out the hard way.
      const desc = it ? (it.kind === 'code' ? `code block (${it.defective && !it.fakeGreen ? 'defective' : 'looks good'}${it.validated ? ', validated' : ''})` : it.kind) : 'empty';
      insp.innerHTML = `<h3>Belt</h3><dl><dt>Carrying</dt><dd>${desc}</dd></dl>${throughput(ctl, e)}`;
    } else if (isLine(e.type)) {
      insp.innerHTML = `<h3>${e.type === 'powerLine' ? 'Power line' : 'Compute line'}</h3><p class="hint">Simple tier: ${e.type === 'powerLine' ? '100 MW' : '200 tok/s'}</p>`;
    } else {
      const m = e as MachineEntity;
      const speed = sim.machineSpeed(m.id);
      const rows: string[] = [];
      if (m.model) rows.push(`<dt>Model</dt><dd>${m.model}</dd>`);
      rows.push(`<dt>Speed</dt><dd>${Math.round(speed * 100)}%</dd>`);
      const p = powerDemand(m);
      if (p) rows.push(`<dt>Power</dt><dd>${p} MW ${sim.networkOf(m.id, 'powerLine') ? '' : '(not connected)'}</dd>`);
      const c = computeDemand(m);
      if (c) rows.push(`<dt>Compute</dt><dd>${c} tok/s ${sim.networkOf(m.id, 'computeLine') ? '' : '(not connected)'}</dd>`);
      if (m.type === 'generator') rows.push(`<dt>Burning</dt><dd>${m.burn > 0 ? 'yes, 10 MW' : 'no coal'}</dd>`);
      if (m.type === 'server') rows.push(`<dt>Supplies</dt><dd>${Math.round(40 * (sim.networkOf(m.id, 'powerLine')?.ratio ?? 0))} tok/s</dd>`);
      const cap = inputCapacity(m);
      if (cap) rows.push(`<dt>Buffered</dt><dd>${m.input.length}/${cap} waiting</dd>`);
      if (m.type === 'assembler' && m.jammed) rows.push(`<dt>Status</dt><dd style="color:var(--bad)">JAMMED: a defective block is stuck at the input. Use Clear jam.</dd>`);
      const title = m.type.replace(/([A-Z])/g, ' $1').replace(/^./, (s) => s.toUpperCase());
      insp.innerHTML = `<h3>${title}${isAgent(m.type) ? ' agent' : ''}</h3><dl>${rows.join('')}</dl>${throughput(ctl, m)}`;
    }

    // Lines on the inspected cell (also when they run under a belt or machine): network bars.
    if (at) {
      for (const kind of ['powerLine', 'computeLine'] as const) {
        const net = sim.lineNetworkAt(at.x, at.y, kind);
        if (net) insp.insertAdjacentHTML('beforeend', networkBars(ctl, kind, net));
      }
    }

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
  };

  ctl.onChange(render);
  setInterval(render, 150);
  render();
}
