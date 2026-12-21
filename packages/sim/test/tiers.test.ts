/**
 * Tiers of belts and lines bought in Research, and late-round boosts that move the bottleneck
 * (Ivan, 2026-12-21: Satisfactory-style upgrades that make you rebalance the factory).
 */
import { describe, expect, it } from 'vitest';
import {
  BELT_TIERS,
  BUILDINGS,
  CONNECTIONS,
  MILESTONES,
  POWER_LINE_TIERS,
  Sim,
  UPGRADES,
  basicLine,
  bestTier,
  connectionTiers,
  describeBuildingType,
  describeMachine,
  type BeltEntity,
  type LineEntity,
} from '../src/index';

/** A campaign past `rounds` funding rounds, with plenty of cash. */
const campaign = (rounds: number, cash = 10_000_000) => {
  const sim = Sim.create(1, { campaign: true });
  sim.state.milestonesReached = MILESTONES.filter((m) => m.index <= rounds).map((m) => m.index);
  sim.state.company.cash = cash;
  return sim;
};
const run = (sim: Sim, ...actions: Parameters<Sim['queue']>[0][]) => {
  for (const a of actions) sim.queue(a);
  return sim.applyPending();
};
const warned = (events: { level: string; text: string }[], re: RegExp) => events.some((e) => e.level === 'warn' && re.test(e.text));
const beltAt = (sim: Sim, x: number, y: number) =>
  Object.values(sim.state.entities).find((e) => e.type === 'belt' && e.x === x && e.y === y) as BeltEntity;

describe('belt and line tiers', () => {
  it('a campaign lays plain belts until a faster tier is bought', () => {
    const sim = campaign(2);
    expect(bestTier(sim.state, 'belt')).toBe(0);
    expect(warned(run(sim, { kind: 'place', type: 'belt', x: 3, y: 3, tier: 1 }), /Fast belt is not open/)).toBe(true);
    expect(beltAt(sim, 3, 3)).toBeUndefined();

    run(sim, { kind: 'buy', upgrade: 'fast-belts' });
    expect(bestTier(sim.state, 'belt')).toBe(1);
    const cash = sim.state.company.cash;
    run(sim, { kind: 'place', type: 'belt', x: 3, y: 3, tier: 1 });
    expect(beltAt(sim, 3, 3).tier).toBe(1);
    expect(cash - sim.state.company.cash).toBe(CONNECTIONS.belt.price * BELT_TIERS[1]!.priceFactor);
    // Express belts open in Series C, not before.
    expect(warned(run(sim, { kind: 'place', type: 'belt', x: 4, y: 3, tier: 2 }), /Express belt is not open/)).toBe(true);
  });

  it('a fast belt moves items twice as fast as a plain one', () => {
    const cellsAfter = (tier: number) => {
      const sim = Sim.create(1);
      for (let x = 0; x < 30; x++) run(sim, { kind: 'place', type: 'belt', x, y: 5, dir: 1, tier });
      const first = beltAt(sim, 0, 5);
      first.item = { id: 999, kind: 'coal' } as BeltEntity['item'];
      for (let i = 0; i < 40; i++) sim.step();
      return Object.values(sim.state.entities).find((e) => e.type === 'belt' && (e as BeltEntity).item?.id === 999)!.x;
    };
    expect(cellsAfter(1)).toBeGreaterThanOrEqual(2 * cellsAfter(0) - 1);
  });

  it('the Upgrade tool raises a placed belt to the best open tier and charges the difference', () => {
    const sim = campaign(4);
    run(sim, { kind: 'place', type: 'belt', x: 3, y: 3 });
    expect(warned(run(sim, { kind: 'upgrade', x: 3, y: 3 }), /already the fastest open tier/)).toBe(true);
    run(sim, { kind: 'buy', upgrade: 'fast-belts' }, { kind: 'buy', upgrade: 'express-belts' });
    const cash = sim.state.company.cash;
    run(sim, { kind: 'upgrade', x: 3, y: 3 });
    const b = beltAt(sim, 3, 3);
    expect(b.tier).toBe(2);
    const full = CONNECTIONS.belt.price * BELT_TIERS[2]!.priceFactor;
    expect(cash - sim.state.company.cash).toBe(full - CONNECTIONS.belt.price);
    expect(b.paid).toBe(full);
    // Removing refunds everything paid; undo of the upgrade gives the difference back.
    run(sim, { kind: 'undo' });
    expect(beltAt(sim, 3, 3).tier).toBe(0);
    expect(sim.state.company.cash).toBe(cash);
  });

  it('a power network carries what its slowest line cell carries', () => {
    const sim = campaign(2);
    run(sim, { kind: 'buy', upgrade: 'heavy-power' });
    for (let x = 0; x < 4; x++) run(sim, { kind: 'place', type: 'powerLine', x, y: 8, tier: 1 });
    expect(sim.networks('powerLine')[0]!.capacity).toBe(POWER_LINE_TIERS[1]!.capacity);
    run(sim, { kind: 'place', type: 'powerLine', x: 4, y: 8 });
    expect(sim.networks('powerLine')[0]!.capacity).toBe(POWER_LINE_TIERS[0]!.capacity);
    run(sim, { kind: 'upgrade', x: 4, y: 8 });
    const line = Object.values(sim.state.entities).find((e) => e.type === 'powerLine' && e.x === 4) as LineEntity;
    expect(line.tier).toBe(1);
    expect(sim.networks('powerLine')[0]!.capacity).toBe(POWER_LINE_TIERS[1]!.capacity);
  });

  it('the Upgrade tool raises both lines on a shared cell', () => {
    const sim = campaign(4);
    run(sim, { kind: 'place', type: 'powerLine', x: 2, y: 2 }, { kind: 'place', type: 'computeLine', x: 2, y: 2 });
    run(sim, { kind: 'buy', upgrade: 'heavy-power' }, { kind: 'buy', upgrade: 'fibre-compute' });
    run(sim, { kind: 'upgrade', x: 2, y: 2 });
    const tiers = Object.values(sim.state.entities).map((e) => [e.type, (e as LineEntity).tier]);
    expect(tiers).toEqual(expect.arrayContaining([['powerLine', 1], ['computeLine', 1]]));
  });

  it('a sandbox has every tier; the views list them with prices', () => {
    const sandbox = Sim.create(1);
    expect(bestTier(sandbox.state, 'computeLine')).toBe(2);
    const sim = campaign(2);
    const view = connectionTiers(sim, 'belt');
    expect(view.lay).toBe(0);
    expect(view.tiers.map((t) => [t.name, t.open])).toEqual([
      ['Belt', true],
      ['Fast belt', false],
      ['Express belt', false],
    ]);
    expect(describeBuildingType('belt', undefined, null, 1)).toMatchObject({ name: 'Fast belt', carries: { amount: 10, unit: 'items/s' } });
  });
});

describe('late-round upgrades', () => {
  it('every round from Series A to Series C sells at least 4 upgrades, including a faster tier', () => {
    for (const round of [2, 3, 4]) {
      const ups = UPGRADES.filter((u) => u.requiresMilestone === round);
      expect(ups.length).toBeGreaterThanOrEqual(4);
      expect(ups.some((u) => u.effect.kind === 'tier')).toBe(true);
    }
  });

  it('a supply upgrade makes servers supply more compute from the same power', () => {
    const supplied = (boost: boolean) => {
      const sim = basicLine();
      sim.state.milestonesReached = [1, 2];
      if (boost) run(sim, { kind: 'buy', upgrade: 'overclocked-servers' });
      for (let i = 0; i < 200; i++) sim.step();
      const server = Object.values(sim.state.entities).find((e) => e.type === 'server')!;
      return describeMachine(sim, server.id)!.supplies!.amount;
    };
    const plain = supplied(false);
    expect(plain).toBeGreaterThan(0);
    expect(supplied(true)).toBeCloseTo(plain * 1.5);
    expect(BUILDINGS.server.supplies!.amount).toBeGreaterThan(0);
  });
});
