/** Costs (Design doc: "Costs", Ivan 2026-12-19): cash, prices, refunds, revenue, raises and payback. People cost nothing to run. */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  BUILDINGS,
  CASH,
  CONNECTIONS,
  GARAGE_LINE,
  LADDERS,
  MILESTONES,
  RESEARCH,
  Sim,
  TICKS_PER_MINUTE,
  UPGRADES,
  VALUATION,
  basicLine,
  cashView,
  describeBuildingType,
  featureValue,
  garageLineActions,
  ladderView,
} from '../src/index';

const campaign = (cash: number = CASH.start) => {
  const sim = Sim.create(1, { campaign: true });
  sim.state.company.cash = cash;
  return sim;
};
const cash = (sim: Sim) => sim.state.company.cash;
const warned = (events: { level: string; text: string }[], re: RegExp) => events.some((e) => e.level === 'warn' && re.test(e.text));

/** A campaign Garage line with every round closed, so anything can be built and automated. */
function richGarage(bank = 10_000_000): Sim {
  const sim = campaign(bank);
  sim.state.milestonesReached = [1, 2, 3, 4];
  sim.state.upgrades = UPGRADES.map((u) => u.id);
  for (const a of garageLineActions()) sim.queue(a);
  sim.applyPending();
  return sim;
}

describe('prices', () => {
  it('a campaign starts with the starting cash; a sandbox has no bank and builds for free', () => {
    expect(Sim.create(1, { campaign: true }).state.company.cash).toBe(CASH.start);
    const sandbox = Sim.create(1);
    expect(cashView(sandbox)).toBeNull();
    sandbox.queue({ kind: 'place', type: 'university', x: 2, y: 2 });
    sandbox.applyPending();
    expect(cash(sandbox)).toBe(CASH.start);
    expect(sandbox.entityAt(2, 2)!.paid).toBeUndefined();
  });

  it('building charges its price; removing refunds what was paid', () => {
    const sim = campaign();
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.queue({ kind: 'place', type: 'belt', x: 4, y: 5 });
    sim.applyPending();
    expect(cash(sim)).toBe(CASH.start - BUILDINGS.office.price - CONNECTIONS.belt.price);
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.office.price);

    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.queue({ kind: 'remove', x: 4, y: 5 });
    sim.applyPending();
    expect(cash(sim)).toBe(CASH.start);
  });

  it('refuses to build what the bank cannot pay for: cash never goes below zero', () => {
    const sim = campaign(BUILDINGS.office.price - 1);
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    expect(warned(sim.applyPending(), /Not enough cash/)).toBe(true);
    expect(sim.entityAt(5, 5)).toBeUndefined();
    expect(cash(sim)).toBe(BUILDINGS.office.price - 1);
  });

  it('a building on a job ladder costs the same as building the desk and automating it to that step', () => {
    for (const ladder of LADDERS) {
      let total = 0;
      for (const [i, step] of ladder.entries()) {
        total += i === 0 ? BUILDINGS[step.type].price : (step.price ?? 0);
        // Steps that share a building type (approver, then agent): the building's price is the last one.
        const last = ladder.filter((s) => s.type === step.type).at(-1)!;
        if (last === step) expect(BUILDINGS[step.type].price, step.title).toBe(total);
      }
    }
  });

  it('the build card shows the price', () => {
    expect(describeBuildingType('office')).toMatchObject({ price: BUILDINGS.office.price });
    expect(describeBuildingType('belt')).toMatchObject({ price: CONNECTIONS.belt.price });
  });
});

describe('automation and training', () => {
  it('automating charges the next step; rehiring is free; removing refunds everything paid', () => {
    const sim = campaign(1_000_000);
    sim.state.milestonesReached = [1];
    sim.state.upgrades = ['copilot-licences'];
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    sim.applyPending();
    const copilot = LADDERS[0]![1]!.price!;
    expect(cash(sim)).toBe(1_000_000 - BUILDINGS.office.price - copilot);
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.office.price + copilot);

    sim.queue({ kind: 'rehire', x: 5, y: 5 });
    sim.applyPending();
    expect(sim.entityAt(5, 5)!.type).toBe('office');
    expect(cash(sim)).toBe(1_000_000 - BUILDINGS.office.price - copilot);

    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.applyPending();
    expect(cash(sim)).toBe(1_000_000);
  });

  it('automating needs the cash for it', () => {
    const sim = campaign(BUILDINGS.office.price);
    sim.state.milestonesReached = [1];
    sim.state.upgrades = ['copilot-licences'];
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    expect(warned(sim.applyPending(), /Not enough cash for automating/)).toBe(true);
    expect(sim.entityAt(5, 5)!.type).toBe('office');
  });

  it('a training run costs its price up front', () => {
    const r = RESEARCH.find((r) => r.id === 'train-2.0')!;
    const sim = basicLine();
    sim.state.campaign = true;
    sim.state.milestonesReached = [1, 2];
    sim.state.company.cash = r.price - 1;
    sim.queue({ kind: 'startTraining', research: r.id, ...BASIC_LINE.computeCell });
    expect(warned(sim.applyPending(), /Not enough cash/)).toBe(true);
    expect(sim.state.training).toBeNull();

    sim.state.company.cash = r.price;
    sim.queue({ kind: 'startTraining', research: r.id, ...BASIC_LINE.computeCell });
    sim.applyPending();
    expect(sim.state.training?.research).toBe(r.id);
    expect(cash(sim)).toBe(0);
  });

  it('the Automate button shows the price and how fast the extra output pays it back', () => {
    const sim = richGarage();
    const desk = sim.entityAt(GARAGE_LINE.office.x, GARAGE_LINE.office.y)!;
    // Office -> Copilot office, with juniors: 2 blocks per developer, 1.5 times as fast. Each block is worth a fifth of a feature's revenue.
    const perBlock = (featureValue(sim.state) * CASH.revenueShare) / BUILDINGS.assembler.input!.perCycle;
    const office = BUILDINGS.office.cycleTicks;
    const extra = (2 * TICKS_PER_MINUTE) / (office / 1.5) - TICKS_PER_MINUTE / office;
    expect(ladderView(sim, desk.id)!.automate).toMatchObject({
      price: LADDERS[0]![1]!.price,
      paybackSeconds: (LADDERS[0]![1]!.price! / (extra * perBlock)) * 60,
    });
    // In a sandbox automating is free.
    const sandbox = Sim.create(1);
    sandbox.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sandbox.applyPending();
    expect(ladderView(sandbox, sandbox.entityAt(5, 5)!.id)!.automate).toMatchObject({ price: 0, paybackSeconds: 0 });
  });
});

describe('undo', () => {
  it('undoing a build gives its price back; undoing a removal takes the refund again', () => {
    const sim = campaign();
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.applyPending();
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(cash(sim)).toBe(CASH.start);

    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.office.price);
    expect(cash(sim)).toBe(CASH.start - BUILDINGS.office.price);
  });

  it('undoing an automation refunds it and the desk forgets it was paid for', () => {
    const sim = campaign(1_000_000);
    sim.state.milestonesReached = [1];
    sim.state.upgrades = ['copilot-licences'];
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(sim.entityAt(5, 5)!.type).toBe('office');
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.office.price);
    expect(cash(sim)).toBe(1_000_000 - BUILDINGS.office.price);
  });

  it('an undo that would take the bank below zero is refused and stays undoable', () => {
    const sim = campaign(BUILDINGS.office.price + BUILDINGS.university.price);
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.queue({ kind: 'place', type: 'university', x: 10, y: 10 });
    sim.applyPending();
    sim.queue({ kind: 'undo' }); // gives the consultancy's price back
    sim.applyPending();
    sim.state.company.cash = 0;
    sim.queue({ kind: 'undo' }); // would buy the desk back
    expect(warned(sim.applyPending(), /Not enough cash to undo/)).toBe(true);
    expect(sim.entityAt(5, 5)).toBeUndefined();
    sim.state.company.cash = BUILDINGS.office.price;
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(sim.entityAt(5, 5)?.type).toBe('office');
    expect(cash(sim)).toBe(0);
  });
});

describe('people', () => {
  it('cost nothing to run: a working Garage only spends on what it builds', () => {
    const sim = richGarage();
    sim.state.company.cash = 0;
    sim.run(TICKS_PER_MINUTE);
    expect(cash(sim)).toBeGreaterThanOrEqual(0);
    // What it has is revenue from shipping, nothing taken out.
    expect(cash(sim)).toBeCloseTo(sim.state.stats.shipped * featureValue(sim.state) * CASH.revenueShare, 6);
  });
});

describe('income', () => {
  it('each shipped feature brings in a share of the value it adds; closing a round raises a share of the new valuation', () => {
    const sim = basicLine();
    sim.state.campaign = true;
    const perFeature = VALUATION.perFeature * VALUATION.baseMultiple * CASH.revenueShare;
    expect(cashView(sim)!.revenuePerFeature).toBe(perFeature);
    for (let i = 0; i < 20000 && sim.state.stats.shipped < 2; i++) sim.step();
    expect(cash(sim)).toBeCloseTo(CASH.start + sim.state.stats.shipped * perFeature, 6);

    // Buying the Seed pitch costs its price; the round then raises a share of the bumped valuation.
    const before = cash(sim);
    const seed = MILESTONES[0]!;
    sim.state.company.cash += seed.price;
    // The pitch also asks for features shipped during the round.
    sim.state.stats.products.feature = MILESTONES[0]!.requiresProduct!.count;
    sim.queue({ kind: 'pitch' });
    const shipped = sim.state.stats.shipped;
    sim.step();
    expect(sim.state.milestonesReached).toEqual([1]);
    expect(sim.state.stats.shipped).toBe(shipped);
    expect(cash(sim)).toBeCloseTo(before + sim.state.company.valuation * CASH.raiseShare, 6);
  });

  it('a sandbox earns nothing and pays nothing', () => {
    const sim = basicLine();
    for (let i = 0; i < 20000 && sim.state.stats.shipped < 2; i++) sim.step();
    expect(cash(sim)).toBe(CASH.start);
  });

  it('saves from before cash load with the starting cash', () => {
    const sim = Sim.create(1, { campaign: true });
    const save = JSON.parse(sim.serialize());
    delete save.company.cash;
    expect(Sim.deserialize(JSON.stringify(save)).state.company.cash).toBe(CASH.start);
  });
});
