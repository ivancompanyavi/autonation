/** Funding rounds (Design doc: "Progression: funding rounds") and the model designer ("Inside the agent"). */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  BLUEPRINT_TUNING,
  DEFAULT_BLUEPRINT,
  FUTURE_ROUNDS,
  MILESTONES,
  STARTING_ROUND,
  Sim,
  basicLine,
  blueprintEffect,
  checkBlueprint,
  currentRound,
  cycleTicks,
  computeDemand,
  describeMachine,
  fundingRounds,
  getModel,
  modelDesigner,
  powerDemand,
  type MachineEntity,
  type PlacedPiece,
} from '../src/index';

/** A sim with every funding round in this build closed, so the model designer is open. */
function fundedLine(): Sim {
  const sim = basicLine({ unlock: ['2.0'] });
  sim.state.milestonesReached = MILESTONES.map((m) => m.index);
  return sim;
}

const coder = (sim: Sim) => sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y) as MachineEntity;

describe('funding rounds', () => {
  it('starts in the garage with the Seed pitch current and later rounds locked or coming soon', () => {
    const sim = basicLine();
    expect(currentRound(sim)).toBe(STARTING_ROUND);
    const rounds = fundingRounds(sim);
    expect(rounds.map((r) => r.round)).toEqual([STARTING_ROUND, ...MILESTONES.map((m) => m.round), ...FUTURE_ROUNDS]);
    expect(rounds[1]).toMatchObject({ round: 'Seed', status: 'current', count: 0, target: 10 });
    expect(rounds[2]!.status).toBe('locked');
    expect(rounds.at(-1)!.status).toBe('coming-soon');
    expect(sim.milestoneProgress()?.round).toBe('Seed');
  });

  it('closing Seed moves the company to Seed and announces what it unlocked', () => {
    const sim = basicLine({ seed: 42 });
    const events = [];
    for (let i = 0; i < 4000 && !sim.state.milestonesReached.includes(1); i++) events.push(...sim.step());
    expect(currentRound(sim)).toBe('Seed');
    expect(events.some((e) => e.level === 'success' && e.text.includes('Seed round closed'))).toBe(true);
    expect(fundingRounds(sim)[2]!.status).toBe('current');
    expect(sim.availableResearch()).toContain('train-2.0');
  });

  it('the Series A round opens the model designer', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    expect(modelDesigner(sim, '2.0').unlocked).toBe(false);
    sim.state.milestonesReached = [1, 2];
    expect(modelDesigner(sim, '2.0').unlocked).toBe(true);
    expect(currentRound(sim)).toBe('Series A');
  });
});

describe('blueprint rules', () => {
  const at = (piece: PlacedPiece['piece'], x: number, y: number): PlacedPiece => ({ piece, x, y });

  it('the default blueprint works and leaves the spec sheet untouched', () => {
    expect(checkBlueprint(DEFAULT_BLUEPRINT).valid).toBe(true);
    expect(blueprintEffect(DEFAULT_BLUEPRINT)).toEqual({ cycle: 1, compute: 1, power: 0 });
    const sim = basicLine();
    const spec = getModel('1.0').coder;
    expect(cycleTicks(coder(sim), sim.state)).toBe(spec.cycleTicks);
    expect(computeDemand(coder(sim), sim.state)).toBe(spec.compute);
    expect(powerDemand(coder(sim), sim.state)).toBe(spec.power);
  });

  it('needs every required piece, connected in order', () => {
    expect(checkBlueprint([]).errors).toContain('Needs a sampler.');
    const gap = [at('tokenizer', 0, 1), at('prefill', 1, 1), at('decode', 3, 1), at('sampler', 4, 1)];
    const c = checkBlueprint(gap);
    expect(c.valid).toBe(false);
    expect(c.errors[0]).toMatch(/decode loop must touch a prefill/);
  });

  it('pieces that are placed but not touching do nothing', () => {
    const c = checkBlueprint([...DEFAULT_BLUEPRINT, at('kvCache', 5, 2)]);
    expect(c.valid).toBe(true);
    expect(c.kvCache).toBe(false);
    expect(c.notes[0]).toMatch(/KV cache isn't connected/);
    expect(blueprintEffect([...DEFAULT_BLUEPRINT, at('kvCache', 5, 2)])).toEqual(blueprintEffect(DEFAULT_BLUEPRINT));
  });

  it('a KV cache on the decode loop speeds decode up and costs power', () => {
    const e = blueprintEffect([...DEFAULT_BLUEPRINT, at('kvCache', 2, 0)]);
    const T = BLUEPRINT_TUNING;
    expect(e.cycle).toBeCloseTo(T.prefillShare + T.decodeShare * T.kvCacheDecode);
    expect(e.power).toBe(T.kvCachePower);
    expect(e.compute).toBe(1);
  });

  it('extra prefills run in parallel: faster prefill, more compute', () => {
    const e = blueprintEffect([...DEFAULT_BLUEPRINT, at('prefill', 1, 0)]);
    const T = BLUEPRINT_TUNING;
    expect(e.cycle).toBeCloseTo(T.prefillShare / 2 + T.decodeShare);
    expect(e.compute).toBeCloseTo(1 + T.extraPrefillCompute);
  });
});

describe('model designer', () => {
  it('is closed before Series A', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    sim.queue({ kind: 'blueprintPlace', model: '1.0', piece: 'kvCache', x: 2, y: 0 });
    const events = sim.applyPending();
    expect(events[0]?.level).toBe('warn');
    expect(sim.state.blueprints['1.0']).toBeUndefined();
  });

  it('edits a draft that agents ignore until it is applied, then every agent of that model runs it', () => {
    const sim = fundedLine();
    const before = cycleTicks(coder(sim), sim.state);
    sim.queue({ kind: 'blueprintPlace', model: '1.0', piece: 'kvCache', x: 2, y: 0 });
    sim.applyPending();
    expect(cycleTicks(coder(sim), sim.state)).toBe(before);
    const view = modelDesigner(sim, '1.0');
    expect(view.changed).toBe(true);
    expect(view.roles[0]!.draft!.cycleTicks).toBeLessThan(view.roles[0]!.now.cycleTicks);

    sim.queue({ kind: 'blueprintApply', model: '1.0' });
    const events = sim.applyPending();
    expect(events.some((e) => e.level === 'success')).toBe(true);
    expect(cycleTicks(coder(sim), sim.state)).toBeLessThan(before);
    expect(powerDemand(coder(sim), sim.state)).toBe(getModel('1.0').coder.power + BLUEPRINT_TUNING.kvCachePower);
    expect(modelDesigner(sim, '1.0').changed).toBe(false);
    // Another model keeps its own blueprint.
    coder(sim).model = '2.0';
    expect(cycleTicks(coder(sim), sim.state)).toBe(getModel('2.0').coder.cycleTicks);
  });

  it('never changes the defect rate: smarter needs training', () => {
    const sim = fundedLine();
    sim.queue({ kind: 'blueprintPlace', model: '1.0', piece: 'kvCache', x: 2, y: 0 });
    sim.queue({ kind: 'blueprintPlace', model: '1.0', piece: 'draftModel', x: 2, y: 2 });
    sim.queue({ kind: 'blueprintApply', model: '1.0' });
    sim.applyPending();
    expect(describeMachine(sim, coder(sim).id)!.failureRate).toBe(getModel('1.0').defectRate);
    expect(modelDesigner(sim, '1.0').failureRate).toBe(getModel('1.0').defectRate);
  });

  it('refuses to apply a broken draft, and discard brings back what agents run', () => {
    const sim = fundedLine();
    sim.queue({ kind: 'blueprintRemove', model: '1.0', x: 3, y: 1 }); // the sampler
    sim.queue({ kind: 'blueprintApply', model: '1.0' });
    const events = sim.applyPending();
    expect(events.some((e) => e.level === 'warn' && /sampler/.test(e.text))).toBe(true);
    expect(modelDesigner(sim, '1.0').draft.valid).toBe(false);
    expect(modelDesigner(sim, '1.0').roles[0]!.draft).toBeNull();
    sim.queue({ kind: 'blueprintDiscard', model: '1.0' });
    sim.applyPending();
    expect(modelDesigner(sim, '1.0').changed).toBe(false);
    expect(modelDesigner(sim, '1.0').draft.valid).toBe(true);
  });

  it('allows only one decode loop, and says why', () => {
    const sim = fundedLine();
    sim.queue({ kind: 'blueprintPlace', model: '1.0', piece: 'decode', x: 2, y: 0 });
    const events = sim.applyPending();
    expect(events[0]?.text).toMatch(/decoding is sequential/);
    expect(modelDesigner(sim, '1.0').palette.find((p) => p.piece === 'decode')!.used).toBe(1);
  });

  it('a faster blueprint makes the line ship more', () => {
    const run = (tune: boolean) => {
      const sim = fundedLine();
      if (tune) {
        sim.queue({ kind: 'blueprintPlace', model: '1.0', piece: 'kvCache', x: 2, y: 0 });
        sim.queue({ kind: 'blueprintApply', model: '1.0' });
      }
      sim.run(3000);
      return sim.state.stats.produced['code'] ?? 0;
    };
    expect(run(true)).toBeGreaterThan(run(false));
  });

  it('blueprints are saved with the game', () => {
    const sim = fundedLine();
    sim.queue({ kind: 'blueprintPlace', model: '1.0', piece: 'kvCache', x: 2, y: 0 });
    sim.queue({ kind: 'blueprintApply', model: '1.0' });
    sim.applyPending();
    const copy = Sim.deserialize(sim.serialize());
    expect(cycleTicks(coder(copy), copy.state)).toBe(cycleTicks(coder(sim), sim.state));
    const old = JSON.parse(sim.serialize());
    delete old.blueprints;
    expect(Sim.deserialize(JSON.stringify(old)).state.blueprints).toEqual({});
  });
});
