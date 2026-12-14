import { describe, expect, it } from 'vitest';
import { BASIC_LINE, basicLine, describeMachine, networkUsage } from '../src/index';

describe('inspector views', () => {
  it('describes a coder with its spec-sheet failure rate (quirks hidden)', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    sim.run(400);
    const coder = sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y)!;
    expect(describeMachine(sim, coder.id)!.failureRate).toBe(0.05);
    sim.queue({ kind: 'upgrade', ...BASIC_LINE.coder });
    sim.step();
    expect(describeMachine(sim, coder.id)!.failureRate).toBe(0.02);
    expect(describeMachine(sim, coder.id)!.compute).toEqual({ demand: 30, connected: true, ratio: 1 });
  });

  it('reports network usage, including a training run and its shortfall', () => {
    const sim = basicLine({ seed: 42 });
    for (let i = 0; i < 4000 && !sim.state.milestonesReached.includes(1); i++) sim.step();
    sim.queue({ kind: 'startTraining', research: 'train-2.0', ...BASIC_LINE.computeCell });
    sim.run(5);
    const net = sim.computeNetworkAt(BASIC_LINE.computeCell.x, BASIC_LINE.computeCell.y)!;
    expect(networkUsage(sim, net)).toMatchObject({
      produced: 40,
      consumed: 40,
      demand: 50,
      trainingDemand: 20,
      shortfall: 10,
      satisfied: 0.8,
    });
  });
});
