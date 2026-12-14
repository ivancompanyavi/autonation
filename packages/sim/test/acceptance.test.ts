/**
 * Acceptance criteria from the Technical spec ("mandatory tests").
 */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  BUILDINGS,
  basicLine,
  basicLineActions,
  Sim,
  type Action,
  type Item,
  type MachineEntity,
  type BeltEntity,
} from '../src/index';

const L = BASIC_LINE;

function assembler(sim: Sim): MachineEntity {
  return sim.entityAt(L.assembler.x, L.assembler.y) as MachineEntity;
}

function assemblerInputItem(sim: Sim): Item | null {
  return (sim.entityAt(L.assemblerInput.x, L.assemblerInput.y) as BeltEntity).item;
}

/** Runs until `pred` holds, returning the tick it first held, or -1 after `max` ticks. */
function runUntil(sim: Sim, max: number, pred: () => boolean): number {
  for (let i = 0; i < max; i++) {
    sim.step();
    if (pred()) return sim.state.tick;
  }
  return -1;
}

/** Basic line → milestone 1 → model 2.0 training run → done. */
function trainedLine(): Sim {
  const sim = basicLine({ seed: 42 });
  expect(runUntil(sim, 4000, () => sim.state.milestonesReached.includes(1))).toBeGreaterThan(0);
  sim.queue({ kind: 'startTraining', research: 'train-2.0', ...L.computeCell });
  expect(runUntil(sim, 5000, () => sim.state.unlockedModels.includes('2.0'))).toBeGreaterThan(0);
  return sim;
}

describe('acceptance criteria', () => {
  it('basic line reaches milestone 1 by tick 4,000 (seed 42)', () => {
    const sim = basicLine({ seed: 42 });
    const reached = runUntil(sim, 4000, () => sim.state.milestonesReached.includes(1));
    expect(reached).toBeGreaterThan(0);
    expect(reached).toBeLessThanOrEqual(4000);
  });

  it('the same line without the reviewer jams the assembler input before tick 4,000', () => {
    const sim = basicLine({ seed: 42, reviewer: false });
    const jammed = runUntil(sim, 4000, () => assembler(sim).jammed);
    expect(jammed).toBeGreaterThan(0);
    expect(assemblerInputItem(sim)?.defective).toBe(true);
  });

  it('after the 2.0 training run, "Upgrade all" jams the assembler on a fake-green block within 2,000 ticks', () => {
    const sim = trainedLine();
    sim.queue({ kind: 'upgradeAll' });
    sim.step();
    expect((sim.entityAt(L.coder.x, L.coder.y) as MachineEntity).model).toBe('2.0');
    expect((sim.entityAt(L.reviewer.x, L.reviewer.y) as MachineEntity).model).toBe('2.0');
    const jammed = runUntil(sim, 2000, () => assembler(sim).jammed);
    expect(jammed).toBeGreaterThan(0);
    const item = assemblerInputItem(sim)!;
    expect(item.fakeGreen).toBe(true);
    expect(item.validated).toBe(true);
  });

  it('a 2.0 coder followed by a 1.0 reviewer runs 10,000 ticks without a fake-green block reaching the assembler', () => {
    const sim = basicLine({ seed: 42, coderModel: '2.0', reviewerModel: '1.0', unlock: ['2.0'] });
    let shippedAtHalf = 0;
    for (let t = 0; t < 10_000; t++) {
      sim.step();
      expect(assembler(sim).jammed).toBe(false);
      if (t === 5000) shippedAtHalf = sim.state.stats.shipped;
    }
    expect(sim.state.stats.fakeGreenProduced).toBeGreaterThan(0);
    expect(shippedAtHalf).toBeGreaterThan(0);
    expect(sim.state.stats.shipped).toBeGreaterThan(shippedAtHalf);
  });

  it('during the training run every agent on that compute network slows to its supply ratio, and recovers after', () => {
    const sim = basicLine({ seed: 42 });
    runUntil(sim, 4000, () => sim.state.milestonesReached.includes(1));
    const coder = sim.entityAt(L.coder.x, L.coder.y)!;
    const reviewer = sim.entityAt(L.reviewer.x, L.reviewer.y)!;
    expect(sim.machineSpeed(coder.id)).toBe(1);

    sim.queue({ kind: 'startTraining', research: 'train-2.0', ...L.computeCell });
    sim.run(10);
    const net = sim.networkOf(coder.id, 'computeLine')!;
    expect(net.demand).toBe(20 + 10 + 20); // coder + reviewer + training run
    expect(net.ratio).toBeCloseTo(BUILDINGS.server.supplies!.amount / 50); // one server
    expect(sim.machineSpeed(coder.id)).toBeCloseTo(net.ratio);
    expect(sim.machineSpeed(reviewer.id)).toBeCloseTo(net.ratio);

    runUntil(sim, 5000, () => sim.state.training === null);
    sim.step();
    expect(sim.machineSpeed(coder.id)).toBe(1);
    expect(sim.machineSpeed(reviewer.id)).toBe(1);
  });

  it("halving a power network's supply doubles every machine's cycle time; the coal mine is unaffected", () => {
    // Each generator has its own coal mine. Demand: 4 assemblers (20 MW) + 1 data mine (1 MW).
    function build(generators: number): Sim {
      const sim = Sim.create(1);
      const a: Action[] = [];
      for (let g = 0; g < generators; g++) {
        const y = 2 + g * 4;
        a.push({ kind: 'place', type: 'coalMine', x: 0, y, dir: 1 });
        a.push({ kind: 'place', type: 'belt', x: 2, y, dir: 1 });
        a.push({ kind: 'place', type: 'generator', x: 3, y, dir: 1 });
        a.push({ kind: 'place', type: 'belt', x: 2, y: y + 1, dir: 2 });
        a.push({ kind: 'place', type: 'belt', x: 2, y: y + 2, dir: 2 });
        a.push({ kind: 'place', type: 'trash', x: 2, y: y + 3, dir: 2 });
      }
      for (let y = 0; y < 20; y++) a.push({ kind: 'place', type: 'powerLine', x: 5, y });
      for (let i = 0; i < 4; i++) a.push({ kind: 'place', type: 'assembler', x: 6, y: i * 3, dir: 1 });
      a.push({ kind: 'place', type: 'dataMine', x: 6, y: 13, dir: 1 });
      a.push({ kind: 'place', type: 'powerLine', x: 6, y: 12 }); // its power port faces north
      a.push({ kind: 'place', type: 'belt', x: 8, y: 13, dir: 1 });
      a.push({ kind: 'place', type: 'trash', x: 9, y: 13, dir: 1 });
      a.forEach((x) => sim.queue(x));
      sim.applyPending();
      return sim;
    }
    const full = build(2);
    const half = build(1);
    full.run(200);
    half.run(200);
    expect(half.networks('powerLine')[0]!.ratio).toBeCloseTo(full.networks('powerLine')[0]!.ratio / 2);

    const before = (s: Sim) => ({ data: s.state.stats.produced.data ?? 0, coal: s.state.stats.produced.coal ?? 0 });
    const f0 = before(full);
    const h0 = before(half);
    full.run(4000);
    half.run(4000);
    const fullData = full.state.stats.produced.data! - f0.data;
    const halfData = half.state.stats.produced.data! - h0.data;
    // Half the speed → twice the cycle time → half the output.
    expect(fullData / halfData).toBeGreaterThan(1.9);
    expect(fullData / halfData).toBeLessThan(2.1);
    // Coal mine output per mine is unchanged.
    const fullCoalPerMine = (full.state.stats.produced.coal! - f0.coal) / 2;
    const halfCoalPerMine = half.state.stats.produced.coal! - h0.coal;
    expect(halfCoalPerMine).toBe(fullCoalPerMine);
  });

  it('serialize → deserialize → continue gives the same result as never saving', () => {
    const a = basicLine({ seed: 7 });
    const b = basicLine({ seed: 7 });
    a.run(1500);
    b.run(1500);
    const restored = Sim.deserialize(b.serialize());
    a.run(3000);
    restored.run(3000);
    expect(restored.serialize()).toBe(a.serialize());
  });

  it('two runs with the same seed and actions are identical tick by tick', () => {
    const a = basicLine({ seed: 99 });
    const b = basicLine({ seed: 99 });
    for (let t = 0; t < 3000; t++) {
      if (t === 2500) {
        a.queue({ kind: 'clearJam', ...L.assemblerInput });
        b.queue({ kind: 'clearJam', ...L.assemblerInput });
      }
      a.step();
      b.step();
      expect(b.serialize()).toBe(a.serialize());
    }
  });

  it('10,000 ticks with 200 entities runs in under 2 seconds', () => {
    const sim = Sim.create(3);
    // Five copies of the basic line side by side (~45 entities each) → >200 entities.
    for (let copy = 0; copy < 5; copy++) {
      const dy = copy * 12;
      for (const a of basicLineShifted(0, dy)) sim.queue(a);
    }
    sim.applyPending();
    expect(Object.keys(sim.state.entities).length).toBeGreaterThanOrEqual(200);
    const start = performance.now();
    sim.run(10_000);
    const ms = performance.now() - start;
    expect(sim.state.stats.shipped).toBeGreaterThan(0);
    expect(ms).toBeLessThan(2000);
  });
});

function basicLineShifted(dx: number, dy: number): Action[] {
  return basicLineActions().map((a) => ('x' in a ? { ...a, x: a.x + dx, y: a.y + dy } : a));
}
