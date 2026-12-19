import { describe, expect, it } from 'vitest';
import { BASIC_LINE, basicLine, Sim, type BeltEntity, type MachineEntity } from '../src/index';

describe('belts', () => {
  it('carry 5 items per second on the basic tier', () => {
    const sim = Sim.create(1);
    // Fill a belt with items and count arrivals at a trash.
    for (let x = 0; x < 30; x++) sim.queue({ kind: 'place', type: 'belt', x, y: 0, dir: 1 });
    sim.queue({ kind: 'place', type: 'trash', x: 30, y: 0 });
    sim.applyPending();
    for (let x = 0; x < 30; x++) {
      const b = sim.entityAt(x, 0) as BeltEntity;
      b.item = { id: 1000 + x, kind: 'coal' };
    }
    sim.run(40); // 2 seconds
    expect(sim.state.stats.trashed).toBe(10);
  });

  it('never pass items head-on', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'belt', x: 0, y: 0, dir: 1 });
    sim.queue({ kind: 'place', type: 'belt', x: 1, y: 0, dir: 3 });
    sim.applyPending();
    (sim.entityAt(0, 0) as BeltEntity).item = { id: 1, kind: 'coal' };
    sim.run(20);
    expect((sim.entityAt(0, 0) as BeltEntity).item?.id).toBe(1);
  });
});

describe('agents and models', () => {
  it('cannot place or upgrade to a locked model', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'coder', x: 0, y: 0, model: '2.0' });
    const events = sim.applyPending();
    expect(sim.entityAt(0, 0)).toBeUndefined();
    expect(events[0]?.level).toBe('warn');
  });

  it('upgrade moves one agent to the next unlocked model', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    sim.queue({ kind: 'upgrade', ...BASIC_LINE.coder });
    sim.step();
    expect((sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y) as MachineEntity).model).toBe('2.0');
    expect((sim.entityAt(BASIC_LINE.reviewer.x, BASIC_LINE.reviewer.y) as MachineEntity).model).toBe('1.0');
  });

  it('training needs milestone 1 first', () => {
    const sim = basicLine();
    sim.queue({ kind: 'startTraining', research: 'train-2.0', ...BASIC_LINE.computeCell });
    const events = sim.step();
    expect(sim.state.training).toBeNull();
    expect(events.some((e) => e.level === 'warn')).toBe(true);
  });

  it('clearing a jam lets the line run again', () => {
    const sim = basicLine({ seed: 42, reviewer: false });
    const asm = () => sim.entityAt(BASIC_LINE.assembler.x, BASIC_LINE.assembler.y) as MachineEntity;
    for (let i = 0; i < 4000 && !asm().jammed; i++) sim.step();
    expect(asm().jammed).toBe(true);
    const shipped = sim.state.stats.shipped;
    sim.queue({ kind: 'clearJam', ...BASIC_LINE.assembler });
    sim.run(600);
    expect(sim.state.stats.shipped).toBeGreaterThan(shipped);
  });

  it('an all-agent line closes every round up to the IPO: pitches, with model 2.0 and 3.0 trained where a pitch needs them', () => {
    const sim = basicLine({ seed: 42 });
    const pitch = () => {
      sim.queue({ kind: 'pitch' });
      return sim.applyPending();
    };
    pitch(); // Seed
    pitch(); // Series A
    expect(pitch().some((e) => e.level === 'warn' && /train model 2.0/.test(e.text))).toBe(true);
    expect(sim.state.milestonesReached).toEqual([1, 2]);
    sim.queue({ kind: 'startTraining', research: 'train-2.0', ...BASIC_LINE.computeCell });
    for (let i = 0; i < 5000 && sim.state.unlockedModels.length < 2; i++) sim.step();
    pitch(); // Series B, with 2.0
    pitch(); // Series C
    expect(sim.isComplete()).toBe(false);
    sim.queue({ kind: 'startTraining', research: 'train-3.0', ...BASIC_LINE.computeCell });
    for (let i = 0; i < 10_000 && sim.state.unlockedModels.length < 3; i++) sim.step();
    pitch(); // IPO, with 3.0
    expect(sim.isComplete()).toBe(true);
    expect(sim.state.stats.shipped).toBeGreaterThan(0);
  });
});
