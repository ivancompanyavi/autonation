/** The Research view (Design doc: "Research: a shop of upgrades bought with cash", Ivan 2026-12-19). */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  BUGS,
  GARAGE_LINE,
  MILESTONES,
  Sim,
  UPGRADES,
  basicLine,
  bugStorage,
  garageLine,
  researchView,
  type MachineEntity,
} from '../src/index';

const campaign = (cash: number) => {
  const sim = Sim.create(1, { campaign: true });
  sim.state.company.cash = cash;
  return sim;
};
const buy = (sim: Sim, upgrade: string) => {
  sim.queue({ kind: 'buy', upgrade });
  return sim.applyPending();
};

describe('upgrades', () => {
  it('lists every upgrade: Garage ones available, later ones locked until their round', () => {
    const sim = campaign(100_000);
    const view = researchView(sim);
    expect(view.cash).toBe(100_000);
    expect(view.upgrades.map((u) => u.id)).toEqual(UPGRADES.map((u) => u.id));
    expect(view.upgrades.find((u) => u.id === 'mentoring')).toMatchObject({ status: 'available', affordable: true, round: 'Garage' });
    expect(view.upgrades.find((u) => u.id === 'senior-track')).toMatchObject({ status: 'locked', affordable: false, round: 'Seed' });
    expect(buy(sim, 'senior-track').some((e) => e.level === 'warn' && /Seed/.test(e.text))).toBe(true);
    expect(sim.state.upgrades).toEqual([]);
  });

  it('buying charges the price once and unlocks what it names', () => {
    const sim = campaign(20_000);
    expect(sim.canPlace('bugBash', 5, 5).ok).toBe(false);
    expect(sim.buildableTypes()).not.toContain('bugBash');
    buy(sim, 'mentoring');
    expect(sim.state.company.cash).toBe(10_000);
    expect(sim.buildableTypes()).toContain('bugBash');
    expect(researchView(sim).upgrades.find((u) => u.id === 'mentoring')!.status).toBe('owned');
    expect(buy(sim, 'mentoring').some((e) => e.level === 'warn')).toBe(true);
    expect(sim.state.company.cash).toBe(10_000);
  });

  it('refuses what the bank cannot pay for', () => {
    const sim = campaign(5_000);
    expect(researchView(sim).upgrades.find((u) => u.id === 'mentoring')!.affordable).toBe(false);
    expect(buy(sim, 'mentoring').some((e) => e.level === 'warn' && /Not enough cash/.test(e.text))).toBe(true);
    expect(sim.state.upgrades).toEqual([]);
  });

  it('a speed upgrade makes every building of its type faster', () => {
    const plain = garageLine({ bugBash: false });
    const boosted = garageLine({ bugBash: false });
    boosted.queue({ kind: 'buy', upgrade: 'stand-ups' });
    boosted.applyPending();
    const office = boosted.entityAt(GARAGE_LINE.office.x, GARAGE_LINE.office.y) as MachineEntity;
    expect(boosted.machineSpeed(office.id)).toBeCloseTo(1.2);
    plain.run(1800);
    boosted.run(1800);
    const code = (s: Sim) => s.state.stats.produced.code ?? 0;
    expect(code(boosted)).toBeGreaterThan(code(plain));
  });

  it('the bug tracker lets offices store more bugs', () => {
    const sim = basicLine();
    expect(bugStorage(sim.state)).toBe(BUGS.storage);
    sim.queue({ kind: 'buy', upgrade: 'bug-tracker' });
    sim.applyPending();
    expect(bugStorage(sim.state)).toBe(BUGS.storage + 5);
  });

  it('a sandbox has every unlock without buying, and buys for free', () => {
    const sim = Sim.create(1);
    expect(sim.buildableTypes()).toContain('bugBash');
    expect(researchView(sim).cash).toBeNull();
    buy(sim, 'stand-ups');
    expect(sim.state.upgrades).toEqual(['stand-ups']);
  });
});

describe('pitches', () => {
  it('a pitch costs its price and closes the round; the next pitch becomes current', () => {
    const seed = MILESTONES[0]!;
    const sim = campaign(seed.price - 1);
    // The product it asks for, shipped during the round (crates/sim/tests/products.rs covers that half).
    const { kind, count } = seed.requiresProduct!;
    expect(researchView(sim).pitch!.product).toMatchObject({ kind, count, shipped: 0, ready: false });
    sim.state.stats.products[kind] = count;
    expect(researchView(sim).pitch!.product).toMatchObject({ shipped: count, ready: true });
    expect(researchView(sim).pitch).toMatchObject({ round: 'Seed', price: seed.price, affordable: false });
    sim.queue({ kind: 'pitch' });
    expect(sim.applyPending().some((e) => /Not enough cash/.test(e.text))).toBe(true);
    expect(sim.state.milestonesReached).toEqual([]);
    sim.state.company.cash = seed.price;
    sim.queue({ kind: 'pitch' });
    sim.applyPending();
    expect(sim.state.milestonesReached).toEqual([1]);
    expect(researchView(sim).pitch!.round).toBe('Series A');
    // The round's raise comes in at the end of the tick.
    sim.step();
    expect(sim.state.company.cash).toBeGreaterThanOrEqual(0);
  });

  it('a pitch that needs a model waits until it is trained', () => {
    const sim = basicLine();
    sim.state.milestonesReached = [1, 2];
    expect(researchView(sim).pitch).toMatchObject({ round: 'Series B', requiresModel: '2.0', modelReady: false, affordable: false });
    sim.queue({ kind: 'pitch' });
    expect(sim.applyPending().some((e) => /train model 2.0/.test(e.text))).toBe(true);
    sim.state.unlockedModels.push('2.0');
    expect(researchView(sim).pitch!.modelReady).toBe(true);
    sim.queue({ kind: 'pitch' });
    sim.applyPending();
    expect(sim.state.milestonesReached).toContain(3);
  });

  it('every round closed: no pitch left', () => {
    const sim = basicLine();
    sim.state.milestonesReached = MILESTONES.map((m) => m.index);
    expect(researchView(sim).pitch).toBeNull();
  });
});

describe('the training track', () => {
  it('shows the running training run and how far along it is', () => {
    const sim = basicLine({ seed: 42 });
    sim.state.milestonesReached = [1, 2];
    sim.run(300);
    expect(researchView(sim).training).toBeNull();
    sim.queue({ kind: 'startTraining', research: 'train-2.0', ...BASIC_LINE.computeCell });
    sim.run(400);
    const t = researchView(sim).training!;
    expect(t).toMatchObject({ name: 'Model 2.0 training run', model: '2.0' });
    expect(t.progress).toBeGreaterThan(0);
    expect(t.progress).toBeLessThan(1);
    expect(t.secondsLeft).toBeGreaterThan(0);
  });
});

describe('Series A: review before the assembler', () => {
  it('in a campaign, from Series A on an assembler jams on code nobody reviewed', () => {
    const before = garageLine({ bugBash: false });
    before.state.campaign = true;
    before.run(2400);
    expect(before.state.stats.shipped).toBeGreaterThan(0);

    const after = garageLine({ bugBash: false });
    after.state.campaign = true;
    after.state.milestonesReached = [1, 2];
    const events = after.run(2400);
    const assembler = after.entityAt(GARAGE_LINE.assembler.x, GARAGE_LINE.assembler.y) as MachineEntity;
    expect(assembler.jammed).toBe(true);
    expect(after.state.stats.shipped).toBe(0);
    expect(events.filter((e) => /nobody reviewed/.test(e.text))).toHaveLength(1);
  });
});

describe('old saves', () => {
  it('load without the buildings this build retired, and with user stories for tickets', () => {
    const sim = garageLine();
    const save = JSON.parse(sim.serialize());
    save.entities['9999'] = { id: 9999, type: 'consultancy', x: 40, y: 40, dir: 1, input: [], output: [], rejects: [], progress: 0, running: false, working: [], burn: 0, rr: 0, jammed: false };
    const belt = Object.values(save.entities).find((e) => (e as { type: string }).type === 'belt') as { item: unknown };
    belt.item = { id: 9998, kind: 'ticket' };
    delete save.upgrades;
    const loaded = Sim.deserialize(JSON.stringify(save));
    expect(loaded.entity(9999)).toBeUndefined();
    expect(loaded.state.upgrades).toEqual([]);
    expect(Object.values(loaded.state.entities).some((e) => e.type === 'belt' && e.item?.kind === 'story')).toBe(true);
    loaded.run(100);
  });
});
