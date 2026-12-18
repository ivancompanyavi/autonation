import { describe, expect, it } from 'vitest';
import { BASIC_LINE, basicLine, Sim, type MachineEntity } from '../src/index';

const layout = (sim: Sim) =>
  Object.values(sim.state.entities)
    .map((e) => `${e.type}@${e.x},${e.y}:${'dir' in e ? e.dir : ''}:${'model' in e ? e.model ?? '' : ''}`)
    .sort();

describe('undo', () => {
  it('reverts a whole belt drag in one step', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'trash', x: 9, y: 0 });
    sim.applyPending();
    const before = layout(sim);
    for (let x = 0; x < 5; x++) sim.queue({ kind: 'place', type: 'belt', x, y: 0, dir: 1, group: 7 });
    sim.applyPending();
    expect(layout(sim)).toHaveLength(6);
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(layout(sim)).toEqual(before);
    // The trash placement is its own, earlier step.
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(layout(sim)).toEqual([]);
  });

  it('actions without a group are separate steps', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'powerLine', x: 0, y: 0 });
    sim.queue({ kind: 'place', type: 'powerLine', x: 1, y: 0 });
    sim.applyPending();
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(layout(sim)).toEqual(['powerLine@0,0:1:']);
  });

  it('restores removed, rotated, upgraded and moved buildings', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    const original = layout(sim);
    sim.run(200);
    const L = BASIC_LINE;
    sim.queue({ kind: 'remove', x: L.trash.x, y: L.trash.y });
    sim.queue({ kind: 'rotate', x: L.coder.x, y: L.coder.y });
    sim.queue({ kind: 'upgrade', x: L.reviewer.x, y: L.reviewer.y });
    sim.queue({ kind: 'move', x0: L.server.x, y0: L.server.y, x1: L.server.x, y1: L.server.y, dx: 0, dy: -2 });
    sim.applyPending();
    expect(layout(sim)).not.toEqual(original);
    for (let i = 0; i < 4; i++) sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(layout(sim)).toEqual(original);
    // The line still works after undoing.
    const shipped = sim.state.stats.shipped;
    sim.run(2000);
    expect(sim.state.stats.shipped).toBeGreaterThan(shipped);
  });

  it('keeps what a machine carries when only its placement changed', () => {
    const sim = basicLine();
    sim.run(400);
    const coder = sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y) as MachineEntity;
    const input = coder.input.length;
    sim.queue({ kind: 'rotate', x: coder.x, y: coder.y });
    sim.queue({ kind: 'undo' });
    sim.applyPending();
    expect(coder.dir).toBe(1);
    expect(coder.input.length).toBe(input);
  });

  it('does nothing and says so when there is nothing to undo', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'undo' });
    expect(sim.applyPending().some((e) => /Nothing to undo/.test(e.text))).toBe(true);
  });
});
