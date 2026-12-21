/** Right sidebar: the inspector (hovered/selected thing) and the build card while placing. */
import {
  cashView,
  describeBuildingType,
  type BuildingIoView,
  describeMachine,
  entityName,
  isAgent,
  isLine,
  ladderView,
  lineCapacity,
  connectionTiers,
  type LineType,
  machineStatus,
  maxRates,
  networkUsage,
  type Entity,
  type EntityType,
  type LineEntity,
  type MachineEntity,
  type ModelId,
  type NetworkInfo,
  type Sim,
} from '@autonation/sim';
import type { Controller } from '../controller';
import { $, FLOW_LABELS, clock, fmt, money } from './format';

/**
 * Throughput table: average items/min over the last 60 game seconds, next to the full-speed maximum.
 * For a reviewer, "Code blocks" out are the validated ones and rejects are listed apart.
 */
function throughput(ctl: Controller, e: Entity): string {
  const sim = ctl.sim;
  const r = ctl.rates.rates(sim, e.id);
  const max = maxRates(e, sim.state);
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

const PORT_NAMES: Record<string, [string, string]> = {
  in: ['input', 'inputs'],
  out: ['output', 'outputs'],
  reject: ['reject output', 'reject outputs'],
  power: ['power input', 'power inputs'],
  bug: ['bug output', 'bug outputs'],
  compute: ['compute input', 'compute inputs'],
};

/** Needs and makes, one line each, as the sim words them: for the build card, before there is any throughput. */
function ioBlock(io: BuildingIoView): string {
  const list = (ls: BuildingIoView['needs']) => `<ul class="io">${ls.map((l) => `<li>${l.text}</li>`).join('')}</ul>`;
  return `<div class="iohead">Needs</div>${list(io.needs)}<div class="iohead">Makes</div>${list(io.makes)}`;
}

/** A faster tier is open: say how to raise this belt or line to it. */
function tierHint(sim: Sim, type: 'belt' | LineType, tier: number): string {
  const tiers = connectionTiers(sim, type);
  if (tiers.lay <= tier) return '';
  const next = tiers.tiers[tiers.lay]!;
  return `<p class="hint">${next.name}s are open: the Upgrade tool (U) raises this one${next.price ? ` for ${money(next.price - (tiers.tiers[tier]?.price ?? 0))}` : ''}.</p>`;
}

/** The build-mode card: everything the sim says about a building type. */
function buildingInfo(sim: Sim, type: EntityType, model: ModelId): string {
  const tier = type === 'belt' || isLine(type) ? connectionTiers(sim, type).lay : 0;
  const v = describeBuildingType(type, model, sim.state, tier);
  const rows: string[] = [];
  rows.push(`<dt>Size</dt><dd>${v.size}×${v.size}</dd>`);
  if (isAgent(type)) rows.push(`<dt>Model</dt><dd>${model}</dd>`);
  if (v.failureRate !== undefined) rows.push(`<dt>Failure rate</dt><dd>${fmt(v.failureRate * 100)}% (spec sheet)</dd>`);
  if (v.carries) rows.push(`<dt>Carries</dt><dd>up to ${fmt(v.carries.amount)} ${v.carries.unit}</dd>`);
  const ports = Object.entries(v.ports).map(([k, n]) => `${n} ${PORT_NAMES[k]![n === 1 ? 0 : 1]}`);
  if (ports.length) rows.push(`<dt>Ports</dt><dd>${ports.join(', ')}</dd>`);
  const cash = cashView(sim);
  if (cash) {
    const each = type === 'belt' || isLine(type) ? ' per cell' : '';
    rows.push(`<dt>Price</dt><dd class="${cash.cash < v.price ? 'bad' : ''}">${money(v.price)}${each}</dd>`);
  }
  return (
    `<h3>${v.name}</h3><p class="hint">${v.summary}</p>${v.io ? ioBlock(v.io) : ''}<dl>${rows.join('')}</dl>` +
    `<p class="hint">R: rotate · Right click: stop building</p>`
  );
}

/**
 * The person at a desk (or approving an agent), and the job's ladder from human to AI with its
 * Automate and Rehire buttons. Everything shown comes from the sim's views.
 */
function personCard(sim: Sim, m: MachineEntity): string {
  const v = describeMachine(sim, m.id)!;
  const ladder = ladderView(sim, m.id);
  const parts: string[] = [];
  if (v.office) {
    const o = v.office;
    parts.push(
      `<dl><dt>Developer</dt><dd>${o.developer}</dd><dt>Bugs</dt><dd class="${o.bugs >= o.bugStorage ? 'bad' : ''}">${o.bugs}/${o.bugStorage} in storage${o.bugs >= o.bugStorage ? ': full, the office stops' : ''}</dd></dl>`,
    );
  }
  const p = v.human;
  if (p) {
    const rows = [`<dt>Job</dt><dd>${p.name}, ${p.title.toLowerCase()}</dd>`];
    rows.push(
      `<dt>Staff</dt><dd>${p.staffed ? `${p.shiftLeft} cycle${p.shiftLeft === 1 ? '' : 's'} left, ${p.waiting} waiting` : '<span class="bad">nobody: feed it a developer</span>'}</dd>`,
      `<dt>Takes</dt><dd>${p.accepts.join(', ')}</dd>`,
    );
    if (p.catchChance !== undefined) rows.push(`<dt>Looks closely</dt><dd>${Math.round(p.catchChance * 100)}% of the time</dd>`);
    parts.push(`<dl>${rows.join('')}</dl>`);
  }
  if (ladder) {
    const steps = ladder.steps
      .map((s) => `<span class="${s.current ? 'ok' : s.unlocked ? '' : 'muted'}">${s.current ? `<b>${s.title}</b>` : s.title}</span>`)
      .join(' → ');
    const xy = `data-x="${m.x}" data-y="${m.y}"`;
    const a = ladder.automate;
    const cash = cashView(sim);
    let up = '';
    if (a) {
      const short = !!cash && cash.cash < a.price;
      const why = !a.unlocked ? 'Unlocks with a later funding round' : short ? `Not enough cash: it costs ${money(a.price)}` : '';
      const cost =
        a.price > 0
          ? ` · ${money(a.price)}${a.paybackSeconds !== null ? ` (pays back in ${clock(a.paybackSeconds)})` : ''}`
          : '';
      up = `<button class="ladder" data-act="automate" ${xy} ${why ? `disabled title="${why}"` : ''}>🤖 Automate: ${a.title}${cost}</button>`;
    }
    const down = ladder.rehire ? `<button class="ladder" data-act="rehire" ${xy}>🧑 Rehire: ${ladder.rehire.title}</button>` : '';
    parts.push(`<p class="hint">${steps}</p><div class="row">${up}${down}</div>`);
  }
  return parts.join('');
}

export function renderInspector(ctl: Controller): void {
  const sim = ctl.sim;
  // Inspector
  const insp = $('inspector');
  if (ctl.tool.kind === 'place') {
    // While building: what the chosen building does, before it is placed.
    insp.innerHTML = buildingInfo(sim, ctl.tool.type, ctl.model);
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
    const tier = describeBuildingType('belt', undefined, null, e.tier);
    insp.innerHTML = `<h3>${tier.name}</h3><dl><dt>Carrying</dt><dd>${desc}</dd><dt>Speed</dt><dd>up to ${fmt(tier.carries!.amount)} items/s</dd></dl>${tierHint(sim, 'belt', e.tier)}${throughput(ctl, e)}`;
  } else if (isLine(e.type)) {
    const t = lineCapacity(e as LineEntity);
    insp.innerHTML = `<h3>${t.name}</h3><p class="hint">Carries up to ${t.capacity} ${t.unit}. A network carries what its slowest cell carries.</p>${tierHint(sim, e.type as LineType, (e as LineEntity).tier)}`;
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
    const st = machineStatus(sim, m.id);
    if (st) {
      const cls = st.alert ? 'bad' : st.state === 'working' ? 'ok' : 'muted';
      const time = st.seconds >= 1 ? ` <span class="muted">(${Math.floor(st.seconds)} s)</span>` : '';
      rows.unshift(`<dt>Status</dt><dd class="${cls}">${st.message}${time}</dd>`);
    }
    const open = m.model ? `<button class="openmodel" data-model="${m.model}">🔬 Open model ${m.model}</button>` : '';
    // No Needs/Makes here: Throughput and the Power/Compute rows already show them for a placed building.
    insp.innerHTML = `<h3>${entityName(m.type)}</h3>${personCard(sim, m)}<dl>${rows.join('')}</dl>${open}${throughput(ctl, m)}`;
  }

  // Lines on the inspected cell (also when they run under a belt or machine): network bars.
  if (at) {
    for (const kind of ['powerLine', 'computeLine'] as const) {
      const net = sim.lineNetworkAt(at.x, at.y, kind);
      if (net) insp.insertAdjacentHTML('beforeend', networkBars(ctl, net));
    }
  }
}

/** The inspector is redrawn several times a second, so its buttons act on pointer down. */
export function mountInspectorClicks(ctl: Controller): void {
  $('inspector').addEventListener('pointerdown', (ev) => {
    const b = (ev.target as HTMLElement).closest<HTMLElement>('button.openmodel');
    if (b?.dataset.model) ctl.openDesigner(b.dataset.model);
    const l = (ev.target as HTMLElement).closest<HTMLButtonElement>('button.ladder');
    if (l && !l.disabled) ctl.act({ kind: l.dataset.act as 'automate' | 'rehire', x: Number(l.dataset.x), y: Number(l.dataset.y) });
  });
}
