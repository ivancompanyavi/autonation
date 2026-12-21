/**
 * Golden trace: runs scripted games on the TypeScript sim and writes every state, event and view
 * at checkpoints to crates/sim/tests/golden/*.json. The Rust sim must reproduce them exactly.
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'vitest';
import {
  BASIC_LINE,
  BUILDINGS,
  GARAGE_LINE,
  SERIES_A_LINE,
  Sim,
  activeTip,
  basicLine,
  benchmarks,
  bigFactory,
  connectionTiers,
  cashView,
  companyView,
  currentRound,
  describeBuildingType,
  describeMachine,
  describePorts,
  fundingRounds,
  garageLine,
  garageLineActions,
  growthView,
  ladderView,
  lineCapacity,
  machineIo,
  machineStatus,
  maxRates,
  modelDesigner,
  networkUsage,
  researchView,
  seriesALine,
  slowestLink,
  tutorialView,
  workforce,
  type Action,
  type EntityType,
  type LineEntity,
  type MachineEntity,
} from '../src/index';

const OUT = join(__dirname, '../../../crates/sim/tests/golden');

type Start =
  | { kind: 'basicLine'; opts?: Record<string, unknown> }
  | { kind: 'garageLine'; opts?: Record<string, unknown> }
  | { kind: 'seriesALine'; seed?: number }
  | { kind: 'bigFactory'; seed: number; copies: number }
  | { kind: 'create'; seed: number; tutorial?: boolean; campaign?: boolean };

type Op = { queue: Action } | { run: number } | { apply: true } | { snapshot: true };

function start(s: Start): Sim {
  switch (s.kind) {
    case 'basicLine': return basicLine(s.opts);
    case 'garageLine': return garageLine(s.opts);
    case 'seriesALine': return seriesALine(s.seed);
    case 'bigFactory': return bigFactory(s.seed, s.copies);
    case 'create': return Sim.create(s.seed, { tutorial: s.tutorial, campaign: s.campaign });
  }
}

const ALL_TYPES: EntityType[] = [...(Object.keys(BUILDINGS) as EntityType[]), 'belt', 'powerLine', 'computeLine'];

function views(sim: Sim) {
  const machines = Object.values(sim.state.entities).filter((e) => e.type !== 'belt' && e.type !== 'powerLine' && e.type !== 'computeLine') as MachineEntity[];
  const lines = Object.values(sim.state.entities).filter((e) => e.type === 'powerLine' || e.type === 'computeLine') as LineEntity[];
  return {
    machines: machines.map((m) => ({
      id: m.id,
      describe: describeMachine(sim, m.id),
      status: machineStatus(sim, m.id),
      ports: describePorts(sim, m),
      ladder: ladderView(sim, m.id),
      io: machineIo(sim, m.id),
      maxRates: maxRates(m, sim.state),
      speed: sim.machineSpeed(m.id),
    })),
    lineCapacity: lines.slice(0, 2).map((l) => lineCapacity(l)),
    networks: (['powerLine', 'computeLine'] as const).map((k) => sim.networks(k).map((n) => ({ net: n, usage: networkUsage(sim, n) }))),
    fundingRounds: fundingRounds(sim),
    currentRound: currentRound(sim),
    designer: modelDesigner(sim, '1.0'),
    tutorial: tutorialView(sim),
    tip: activeTip(sim),
    company: companyView(sim),
    cash: cashView(sim),
    growth: growthView(sim),
    benchmarks: benchmarks(sim),
    research: researchView(sim),
    workforce: workforce(sim),
    slowest: slowestLink(sim),
    milestoneProgress: sim.milestoneProgress(),
    availableResearch: sim.availableResearch(),
    buildable: sim.buildableTypes(),
    undoDepth: sim.undoDepth(),
    tiers: (['belt', 'powerLine', 'computeLine'] as const).map((t) => connectionTiers(sim, t)),
    buildingTypes: ALL_TYPES.map((t) => describeBuildingType(t, '1.0', sim.state)),
    tierTypes: (['belt', 'powerLine', 'computeLine'] as const).flatMap((t) => [1, 2, 5].map((tier) => describeBuildingType(t, '1.0', sim.state, tier))),
  };
}

function record(name: string, s: Start, ops: Op[]): void {
  const sim = start(s);
  const snapshots: unknown[] = [];
  let events: unknown[] = [];
  for (const op of ops) {
    if ('queue' in op) sim.queue(op.queue);
    else if ('run' in op) events.push(...sim.run(op.run));
    else if ('apply' in op) events.push(...sim.applyPending());
    else {
      snapshots.push({ tick: sim.state.tick, state: JSON.parse(sim.serialize()), events, views: JSON.parse(JSON.stringify(views(sim))) });
      events = [];
    }
  }
  writeFileSync(join(OUT, `${name}.json`), JSON.stringify({ name, start: s, ops, snapshots }));
}

const snap: Op = { snapshot: true };
const run = (n: number): Op => ({ run: n });
const q = (a: Action): Op => ({ queue: a });
const every = (n: number, times: number): Op[] => Array.from({ length: times }, () => [run(n), snap]).flat();

test('golden fixtures', () => {
  const B = BASIC_LINE;
  record('basic', { kind: 'basicLine' }, [snap, ...every(600, 5)]);
  record('basic-2.0', { kind: 'basicLine', opts: { unlock: ['2.0'], coderModel: '2.0' } }, [
    ...every(700, 2),
    q({ kind: 'clearJam', x: B.assemblerInput.x, y: B.assemblerInput.y }),
    q({ kind: 'clearJam', x: B.assembler.x, y: B.assembler.y }),
    ...every(700, 2),
  ]);
  record('no-reviewer', { kind: 'basicLine', opts: { reviewer: false, seed: 9 } }, every(800, 3));
  record('garage', { kind: 'garageLine' }, [snap, ...every(1000, 4)]);
  record('garage-no-bugbash', { kind: 'garageLine', opts: { bugBash: false } }, every(1000, 2));
  record('series-a', { kind: 'seriesALine' }, every(1000, 4));
  record('big', { kind: 'bigFactory', seed: 5, copies: 3 }, every(1000, 2));

  // A campaign from the first tutorial step: locked buildings, costs, tips, pitches, upgrades, the ladder.
  const G = GARAGE_LINE;
  const garage = garageLineActions().map(q);
  record('campaign', { kind: 'create', seed: 11, tutorial: true }, [
    ...garage,
    { apply: true },
    snap,
    ...every(1500, 2),
    ...garageLineActions().map(q),
    run(1500),
    snap,
    q({ kind: 'dismissTip', tip: 'no-staff' }),
    q({ kind: 'skipTutorial' }),
    ...garageLineActions().map(q),
    q({ kind: 'buy', upgrade: 'mentoring' }),
    q({ kind: 'buy', upgrade: 'free-coffee' }),
    q({ kind: 'pitch' }),
    ...every(1500, 2),
    q({ kind: 'pitch' }),
    q({ kind: 'buy', upgrade: 'wont-fix' }),
    q({ kind: 'buy', upgrade: 'copilot-licences' }),
    q({ kind: 'automate', x: G.office.x, y: G.office.y }),
    run(1000),
    snap,
    q({ kind: 'automate', x: G.office.x, y: G.office.y }),
    q({ kind: 'rehire', x: G.office.x, y: G.office.y }),
    q({ kind: 'undo' }),
    q({ kind: 'remove', x: G.bugBash.x, y: G.bugBash.y }),
    q({ kind: 'undo' }),
    ...every(1500, 2),
  ]);

  // A sandbox played through its rounds: pitches, training, model upgrades, the model designer.
  record('progression', { kind: 'basicLine', opts: { seed: 3 } }, [
    run(400),
    q({ kind: 'pitch' }),
    q({ kind: 'pitch' }),
    q({ kind: 'startTraining', research: 'train-2.0', x: B.computeCell.x, y: B.computeCell.y }),
    run(800),
    snap,
    run(1200),
    q({ kind: 'upgrade', x: B.coder.x, y: B.coder.y }),
    q({ kind: 'setModel', x: B.reviewer.x, y: B.reviewer.y, model: '2.0' }),
    q({ kind: 'pitch' }),
    q({ kind: 'pitch' }),
    run(600),
    snap,
    q({ kind: 'blueprintPlace', model: '1.0', piece: 'kvCache', x: 5, y: 1 }),
    q({ kind: 'blueprintPlace', model: '1.0', piece: 'decode', x: 6, y: 1 }),
    q({ kind: 'blueprintPlace', model: '1.0', piece: 'prefill', x: 2, y: 3 }),
    q({ kind: 'blueprintPlace', model: '1.0', piece: 'cable', x: 2, y: 1 }),
    { apply: true },
    snap,
    q({ kind: 'blueprintApply', model: '1.0' }),
    q({ kind: 'blueprintRemove', model: '1.0', x: 2, y: 3 }),
    q({ kind: 'blueprintDiscard', model: '1.0' }),
    q({ kind: 'blueprintPlace', model: '2.0', piece: 'cable', x: 0, y: 0 }),
    q({ kind: 'startTraining', research: 'train-3.0', x: B.server.x, y: B.server.y }),
    ...every(1000, 2),
  ]);

  // Building, moving and undoing on a running line.
  record('build', { kind: 'basicLine', opts: { seed: 21 } }, [
    run(500),
    q({ kind: 'move', x0: 14, y0: 9, x1: 17, y1: 12, dx: 0, dy: 3 }),
    { apply: true },
    snap,
    run(600),
    snap,
    q({ kind: 'undo' }),
    run(300),
    snap,
    q({ kind: 'move', x0: 10, y0: 9, x1: 13, y1: 10, dx: -2, dy: 4 }),
    q({ kind: 'move', x0: 3, y0: 8, x1: 18, y1: 8, dx: 0, dy: 1 }),
    q({ kind: 'move', x0: 24, y0: 9, x1: 25, y1: 10, dx: 3, dy: 0, reconnect: false }),
    run(600),
    snap,
    q({ kind: 'rotate', x: B.shipIt.x + 3, y: B.shipIt.y }),
    q({ kind: 'rotate', x: 40, y: 40 }),
    q({ kind: 'place', type: 'coder', x: 30, y: 30, dir: 2, group: 7 }),
    q({ kind: 'place', type: 'belt', x: 32, y: 30, dir: 1, group: 7 }),
    q({ kind: 'place', type: 'belt', x: 33, y: 30, dir: 1, group: 7 }),
    q({ kind: 'place', type: 'server', x: 30, y: 30 }),
    q({ kind: 'place', type: 'powerLine', x: 29, y: 30 }),
    q({ kind: 'remove', x: 29, y: 30, layer: 'powerLine' }),
    q({ kind: 'remove', x: 8, y: 9 }),
    q({ kind: 'upgrade', x: 30, y: 30 }),
    q({ kind: 'setModel', x: 30, y: 30, model: '3.0' }),
    { apply: true },
    snap,
    q({ kind: 'undo' }),
    q({ kind: 'undo' }),
    run(500),
    snap,
  ]);
  // Belt and line tiers: laying faster tiers, the Upgrade tool, supply boosts, campaign gates.
  record('tiers', { kind: 'basicLine', opts: { seed: 8 } }, [
    run(300),
    q({ kind: 'upgrade', x: 17, y: 9 }),
    q({ kind: 'upgrade', x: 18, y: 9 }),
    q({ kind: 'upgrade', x: 10, y: 8 }),
    q({ kind: 'upgrade', x: 15, y: 8 }),
    q({ kind: 'upgrade', x: 15, y: 8 }),
    q({ kind: 'upgrade', x: 40, y: 40 }),
    q({ kind: 'place', type: 'belt', x: 30, y: 30, dir: 1, tier: 2 }),
    q({ kind: 'place', type: 'belt', x: 31, y: 30, dir: 1, tier: 3 }),
    q({ kind: 'place', type: 'powerLine', x: 30, y: 31, tier: 1 }),
    q({ kind: 'place', type: 'computeLine', x: 30, y: 31, tier: 2 }),
    q({ kind: 'upgrade', x: 30, y: 31 }),
    q({ kind: 'pitch' }),
    q({ kind: 'pitch' }),
    q({ kind: 'buy', upgrade: 'overclocked-servers' }),
    q({ kind: 'buy', upgrade: 'turbo-generators' }),
    q({ kind: 'buy', upgrade: 'data-pipeline' }),
    q({ kind: 'move', x0: 14, y0: 9, x1: 17, y1: 12, dx: 0, dy: 3 }),
    run(800),
    snap,
    run(800),
    snap,
  ]);
  record('campaign-tiers', { kind: 'create', seed: 4, campaign: true }, [
    q({ kind: 'place', type: 'belt', x: 3, y: 3, dir: 1, tier: 1 }),
    q({ kind: 'place', type: 'belt', x: 3, y: 4, dir: 1 }),
    q({ kind: 'upgrade', x: 3, y: 4 }),
    q({ kind: 'buy', upgrade: 'fast-belts' }),
    { apply: true },
    snap,
  ]);
  void SERIES_A_LINE;
});
