import { describe, expect, it } from 'vitest';
import { BUILDINGS, BASIC_LINE, basicLine, describeMachine, networkUsage } from '../src/index';

describe('inspector views', () => {
  it('describes a coder with its spec-sheet failure rate (quirks hidden)', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    sim.run(400);
    const coder = sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y)!;
    expect(describeMachine(sim, coder.id)!.failureRate).toBe(0.05);
    sim.queue({ kind: 'upgrade', ...BASIC_LINE.coder });
    sim.step();
    expect(describeMachine(sim, coder.id)!.failureRate).toBe(0.02);
    // A 2.0 coder needs more compute than one server gives this line: the network runs short.
    const server = BUILDINGS.server.supplies!.amount;
    expect(describeMachine(sim, coder.id)!.compute).toEqual({ demand: 30, connected: true, ratio: Math.min(1, server / 40) });
  });

  it('reports network usage, including a training run and its shortfall', () => {
    const sim = basicLine({ seed: 42 });
    sim.queue({ kind: 'pitch' });
    sim.queue({ kind: 'pitch' });
    sim.run(300); // the generators need their first coal
    sim.queue({ kind: 'startTraining', research: 'train-2.0', ...BASIC_LINE.computeCell });
    sim.run(5);
    const net = sim.computeNetworkAt(BASIC_LINE.computeCell.x, BASIC_LINE.computeCell.y)!;
    const server = BUILDINGS.server.supplies!.amount;
    expect(networkUsage(sim, net)).toMatchObject({
      produced: server,
      consumed: server,
      demand: 50,
      trainingDemand: 20,
      shortfall: 50 - server,
      satisfied: server / 50,
    });
  });
});
