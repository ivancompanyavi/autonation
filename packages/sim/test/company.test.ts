/** The company around the factory: valuation, growth history, slowest link, benchmarks and remarks. */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  HISTORY,
  MILESTONES,
  REMARKS,
  Sim,
  TICKS_PER_SECOND,
  VALUATION,
  basicLine,
  benchmarks,
  companyView,
  featureValue,
  growthView,
  remarkVoice,
  NARRATOR_VOICES,
  slowestLink,
} from '../src/index';

function runUntil(sim: Sim, done: () => boolean, max = 20000): void {
  for (let i = 0; i < max && !done(); i++) sim.step();
}

describe('valuation', () => {
  it('starts at zero and each shipped feature adds its value at the current hype', () => {
    const sim = basicLine();
    expect(companyView(sim)).toMatchObject({ valuation: 0, hypeMultiple: VALUATION.baseMultiple });
    runUntil(sim, () => sim.state.stats.shipped >= 3);
    expect(companyView(sim).valuation).toBe(3 * VALUATION.perFeature * VALUATION.baseMultiple);
  });

  it('closing a round bumps the valuation and raises what each later feature is worth', () => {
    const sim = basicLine();
    const before = featureValue(sim.state);
    runUntil(sim, () => sim.state.stats.shipped >= 10);
    sim.queue({ kind: 'pitch' });
    sim.step();
    const shipped = sim.state.stats.shipped;
    expect(companyView(sim).valuation).toBe(shipped * before * VALUATION.roundBump);
    expect(featureValue(sim.state)).toBe(before + VALUATION.perFeature * VALUATION.perRound);
  });

  it('announcing a new model adds the model bump once', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    sim.step();
    expect(companyView(sim).valuation).toBe(VALUATION.modelBump);
    sim.run(5);
    expect(companyView(sim).valuation).toBe(VALUATION.modelBump);
    expect(companyView(sim).hypeMultiple).toBe(VALUATION.baseMultiple + VALUATION.perModel);
  });

  it('is saved with the game, and old saves load with a company that starts from now', () => {
    const sim = basicLine();
    runUntil(sim, () => sim.state.stats.shipped >= 1);
    const copy = Sim.deserialize(sim.serialize());
    expect(companyView(copy)).toEqual(companyView(sim));

    const old = JSON.parse(sim.serialize());
    delete old.company;
    const loaded = Sim.deserialize(JSON.stringify(old));
    expect(loaded.state.company.valuation).toBe(0);
    expect(loaded.state.company.shippedValued).toBe(sim.state.stats.shipped);
    loaded.run(100);
    expect(loaded.state.company.benchmarks).toEqual([]);
  });

  it('is deterministic: same seed and actions, same valuation', () => {
    const a = basicLine({ seed: 7 });
    const b = basicLine({ seed: 7 });
    a.run(3000);
    b.run(3000);
    expect(a.state.company).toEqual(b.state.company);
  });
});

describe('growth history', () => {
  it('samples shipped features and valuation on a fixed interval', () => {
    const sim = basicLine();
    sim.run(HISTORY.sampleTicks * 4 + 1);
    const h = sim.state.company.history;
    expect(h.shipped.length).toBe(5);
    const points = growthView(sim);
    expect(points).toHaveLength(4);
    expect(points[3]!.minute).toBeCloseTo((4 * HISTORY.sampleTicks) / (60 * TICKS_PER_SECOND));
    expect(points.at(-1)!.featuresPerMinute).toBeGreaterThan(0);
    expect(points.at(-1)!.valuation).toBe(h.valuation[4]);
  });

  it('averages features per minute over the last minute of history', () => {
    const sim = basicLine();
    sim.run(HISTORY.sampleTicks * 12 + 1);
    const h = sim.state.company.history;
    const k = HISTORY.rateWindowTicks / h.every;
    const last = growthView(sim).at(-1)!;
    expect(last.featuresPerMinute).toBeCloseTo((h.shipped[12]! - h.shipped[12 - k]!) / (HISTORY.rateWindowTicks / (60 * TICKS_PER_SECOND)));
  });

  it('halves its resolution instead of growing forever', () => {
    const sim = basicLine();
    sim.run(HISTORY.sampleTicks * (HISTORY.maxSamples + 1));
    const h = sim.state.company.history;
    expect(h.every).toBe(HISTORY.sampleTicks * 2);
    expect(h.shipped.length).toBeLessThanOrEqual(HISTORY.maxSamples);
    // Points still line up with game time after the halving.
    const last = growthView(sim).at(-1)!;
    expect(last.minute * 60 * TICKS_PER_SECOND).toBe(h.start + (h.shipped.length - 1) * h.every);
    // Simulates an hour of game time (72,000+ ticks): about 2 s here, past Vitest's 5 s default on
    // busy CI runners, where it broke the Pages deploy on Dec 18. Not a speed check (see npm run bench).
  }, 60_000);
});

describe('slowest link', () => {
  it('lists the chain to Ship it and names the machine type that caps it', () => {
    const sim = basicLine();
    sim.run(400);
    const { links, slowest } = slowestLink(sim);
    expect(links.map((l) => l.type).sort()).toEqual(['assembler', 'coder', 'dataMine', 'reviewer']);
    // One 1.0 coder makes a code block every 2 s: 30 blocks/min, 6 features/min.
    const coder = links.find((l) => l.type === 'coder')!;
    expect(coder.featuresPerMinute).toBeCloseTo(6);
    expect(slowest!.featuresPerMinute).toBe(Math.min(...links.map((l) => l.featuresPerMinute)));
  });

  it('says when power holds a machine type back', () => {
    const sim = basicLine();
    sim.run(40);
    // Take away the generators' coal: the coder slows down for lack of power.
    sim.queue({ kind: 'remove', x: BASIC_LINE.coalMine.x, y: BASIC_LINE.coalMine.y });
    sim.run(400);
    const coder = slowestLink(sim).links.find((l) => l.type === 'coder')!;
    expect(coder.limitedBy).toBe('power');
    expect(coder.featuresPerMinute).toBeLessThan(6);
  });
});

describe('benchmarks', () => {
  it('records how each funding round went when it closes', () => {
    const sim = basicLine();
    runUntil(sim, () => sim.state.stats.shipped >= 10);
    sim.queue({ kind: 'pitch' });
    sim.step();
    const [b] = benchmarks(sim);
    expect(b!.round).toBe(MILESTONES[0]!.round);
    // The round closed during the last tick run.
    expect(b!.seconds).toBeCloseTo((sim.state.tick - 1) / TICKS_PER_SECOND);
    expect(b!.featuresPerMinute).toBeCloseTo((sim.state.stats.shipped * 60) / b!.seconds);
    expect(b!.energyPerFeature).toBeGreaterThan(0);
    expect(b!.defectRate).toBeGreaterThanOrEqual(0);
    expect(b!.defectRate).toBeLessThan(1);
    // The next round is measured from here.
    expect(sim.state.company.roundStart.tick).toBe(sim.state.tick - 1);
  });
});

describe('narrator remarks', () => {
  it('remarks once when a threshold is passed, in the current voice', () => {
    const sim = basicLine();
    const remark = REMARKS.find((r) => r.trigger.kind === 'valuation' && r.trigger.atLeast === 1_000_000)!;
    sim.state.company.valuation = remark.trigger.atLeast;
    const events = sim.run(3);
    const said = events.filter((e) => e.text === remark.text);
    expect(said).toHaveLength(1);
    expect(said[0]!.speaker).toBe(NARRATOR_VOICES[remarkVoice(0)]);
  });

  it('stays quiet during onboarding', () => {
    const sim = Sim.create(1, { tutorial: true });
    sim.state.company.valuation = 1e12;
    expect(sim.run(3).some((e) => REMARKS.some((r) => r.text === e.text))).toBe(false);
  });
});
