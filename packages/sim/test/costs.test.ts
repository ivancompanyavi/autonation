/** Costs (Design doc: "Costs", Ivan 2026-12-19): cash, prices, refunds, salaries, revenue, raises and payback. */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  BUILDINGS,
  CASH,
  CONNECTIONS,
  GARAGE_LINE,
  HUMANS,
  LADDERS,
  RESEARCH,
  Sim,
  TICKS_PER_MINUTE,
  VALUATION,
  basicLine,
  cashView,
  describeBuildingType,
  featureValue,
  garageLineActions,
  ladderView,
  type MachineEntity,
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
  for (const a of garageLineActions()) sim.queue(a);
  sim.applyPending();
  return sim;
}

describe('prices', () => {
  it('a campaign starts with the starting cash; a sandbox has no bank and builds for free', () => {
    expect(Sim.create(1, { campaign: true }).state.company.cash).toBe(CASH.start);
    const sandbox = Sim.create(1);
    expect(cashView(sandbox)).toBeNull();
    sandbox.queue({ kind: 'place', type: 'consultancy', x: 2, y: 2 });
    sandbox.applyPending();
    expect(cash(sandbox)).toBe(CASH.start);
    expect(sandbox.entityAt(2, 2)!.paid).toBeUndefined();
  });

  it('building charges its price; removing refunds what was paid', () => {
    const sim = campaign();
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.queue({ kind: 'place', type: 'belt', x: 4, y: 5 });
    sim.applyPending();
    expect(cash(sim)).toBe(CASH.start - BUILDINGS.devDesk.price - CONNECTIONS.belt.price);
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.devDesk.price);

    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.queue({ kind: 'remove', x: 4, y: 5 });
    sim.applyPending();
    expect(cash(sim)).toBe(CASH.start);
  });

  it('refuses to build what the bank cannot pay for: cash never goes below zero', () => {
    const sim = campaign(BUILDINGS.devDesk.price - 1);
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    expect(warned(sim.applyPending(), /Not enough cash/)).toBe(true);
    expect(sim.entityAt(5, 5)).toBeUndefined();
    expect(cash(sim)).toBe(BUILDINGS.devDesk.price - 1);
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

  it('the build card shows the price and the salary', () => {
    expect(describeBuildingType('devDesk')).toMatchObject({ price: BUILDINGS.devDesk.price, salary: BUILDINGS.devDesk.salary });
    expect(describeBuildingType('belt')).toMatchObject({ price: CONNECTIONS.belt.price, salary: 0 });
  });
});

describe('automation and training', () => {
  it('automating charges the next step; rehiring is free; removing refunds everything paid', () => {
    const sim = campaign(1_000_000);
    sim.state.milestonesReached = [1];
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    sim.applyPending();
    const copilot = LADDERS[0]![1]!.price!;
    expect(cash(sim)).toBe(1_000_000 - BUILDINGS.devDesk.price - copilot);
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.devDesk.price + copilot);

    sim.queue({ kind: 'rehire', x: 5, y: 5 });
    sim.applyPending();
    expect(sim.entityAt(5, 5)!.type).toBe('devDesk');
    expect(cash(sim)).toBe(1_000_000 - BUILDINGS.devDesk.price - copilot);

    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.applyPending();
    expect(cash(sim)).toBe(1_000_000);
  });

  it('automating needs the cash for it', () => {
    const sim = campaign(BUILDINGS.devDesk.price);
    sim.state.milestonesReached = [1];
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    expect(warned(sim.applyPending(), /Not enough cash for automating/)).toBe(true);
    expect(sim.entityAt(5, 5)!.type).toBe('devDesk');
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

  it('the Automate button shows the price and how fast saved salary and extra output pay it back', () => {
    const sim = richGarage();
    const desk = sim.entityAt(GARAGE_LINE.deskA.x, GARAGE_LINE.deskA.y)!;
    // Developer -> Copilot: twice the code, same salary. 10 more blocks a minute, each worth a fifth of a feature's revenue.
    const perBlock = (featureValue(sim.state) * CASH.revenueShare) / BUILDINGS.assembler.input!.perCycle;
    const extra = TICKS_PER_MINUTE / BUILDINGS.copilotDesk.cycleTicks - TICKS_PER_MINUTE / BUILDINGS.devDesk.cycleTicks;
    expect(ladderView(sim, desk.id)!.automate).toMatchObject({
      price: LADDERS[0]![1]!.price,
      paybackSeconds: (LADDERS[0]![1]!.price! / (extra * perBlock)) * 60,
    });
    // In a sandbox automating is free.
    const sandbox = Sim.create(1);
    sandbox.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sandbox.applyPending();
    expect(ladderView(sandbox, sandbox.entityAt(5, 5)!.id)!.automate).toMatchObject({ price: 0, paybackSeconds: 0 });
  });
});

describe('undo', () => {
  it('undoing a build gives its price back; undoing a removal takes the refund again', () => {
    const sim = campaign();
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.applyPending();
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(cash(sim)).toBe(CASH.start);

    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.devDesk.price);
    expect(cash(sim)).toBe(CASH.start - BUILDINGS.devDesk.price);
  });

  it('undoing an automation refunds it and the desk forgets it was paid for', () => {
    const sim = campaign(1_000_000);
    sim.state.milestonesReached = [1];
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(sim.entityAt(5, 5)!.type).toBe('devDesk');
    expect(sim.entityAt(5, 5)!.paid).toBe(BUILDINGS.devDesk.price);
    expect(cash(sim)).toBe(1_000_000 - BUILDINGS.devDesk.price);
  });

  it('an undo that would take the bank below zero is refused and stays undoable', () => {
    const sim = campaign(BUILDINGS.devDesk.price + BUILDINGS.consultancy.price);
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.queue({ kind: 'remove', x: 5, y: 5 });
    sim.queue({ kind: 'place', type: 'consultancy', x: 10, y: 10 });
    sim.applyPending();
    sim.queue({ kind: 'undo' }); // gives the consultancy's price back
    sim.applyPending();
    sim.state.company.cash = 0;
    sim.queue({ kind: 'undo' }); // would buy the desk back
    expect(warned(sim.applyPending(), /Not enough cash to undo/)).toBe(true);
    expect(sim.entityAt(5, 5)).toBeUndefined();
    sim.state.company.cash = BUILDINGS.devDesk.price;
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(sim.entityAt(5, 5)?.type).toBe('devDesk');
    expect(cash(sim)).toBe(0);
  });
});

describe('salaries', () => {
  it('seated humans cost their salary every minute; humans without a seat cost nothing', () => {
    const sim = campaign(1_000_000);
    sim.queue({ kind: 'place', type: 'consultancy', x: 2, y: 2 });
    for (let i = 0; i < 6; i++) sim.queue({ kind: 'place', type: 'devDesk', x: 10, y: 2 + 2 * i });
    sim.applyPending();
    const after = cash(sim);
    // 4 seats, 6 desks: only 4 are paid.
    expect(cashView(sim)!.salariesPerMinute).toBe(4 * BUILDINGS.devDesk.salary!);
    sim.run(TICKS_PER_MINUTE);
    expect(cash(sim)).toBeCloseTo(after - 4 * BUILDINGS.devDesk.salary!, 6);
  });

  it('an approver draws a salary next to the agent', () => {
    const sim = richGarage();
    sim.queue({ kind: 'automate', ...GARAGE_LINE.deskA });
    sim.queue({ kind: 'automate', ...GARAGE_LINE.deskA });
    sim.applyPending();
    const desk = sim.entityAt(GARAGE_LINE.deskA.x, GARAGE_LINE.deskA.y) as MachineEntity;
    expect(desk.approver).toBe(true);
    expect(cashView(sim)!.salariesPerMinute).toBe(
      BUILDINGS.devDesk.salary! + BUILDINGS.seniorDesk.salary! + CASH.approverSalary,
    );
  });

  it('an empty bank never goes negative: humans keep working, unpaid, at tired speed', () => {
    const paid = richGarage();
    const broke = richGarage();
    paid.run(400); // coffee arrives at the desks
    broke.run(400);
    broke.state.company.cash = 0;
    paid.run(1);
    broke.run(1);
    const deskA = (sim: Sim) => sim.entityAt(GARAGE_LINE.deskA.x, GARAGE_LINE.deskA.y)!.id;
    expect(paid.machineSpeed(deskA(paid))).toBe(1);
    expect(broke.machineSpeed(deskA(broke))).toBe(HUMANS.tiredSpeed);
    expect(cashView(broke)!.unpaid).toBe(true);
    broke.run(100);
    expect(cash(broke)).toBeGreaterThanOrEqual(0);
  });
});

describe('income', () => {
  it('each shipped feature brings in a share of the value it adds; closing a round raises a share of the new valuation', () => {
    const sim = basicLine(); // agents only: no salaries
    sim.state.campaign = true;
    const perFeature = VALUATION.perFeature * VALUATION.baseMultiple * CASH.revenueShare;
    expect(cashView(sim)!.revenuePerFeature).toBe(perFeature);
    for (let i = 0; i < 20000 && sim.state.stats.shipped < 2; i++) sim.step();
    expect(cash(sim)).toBeCloseTo(CASH.start + sim.state.stats.shipped * perFeature, 6);

    for (let i = 0; i < 20000 && !sim.state.milestonesReached.includes(1); i++) sim.step();
    const shipped = sim.state.stats.shipped;
    const valuation = sim.state.company.valuation;
    expect(cash(sim)).toBeCloseTo(CASH.start + shipped * perFeature + valuation * CASH.raiseShare, 6);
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
