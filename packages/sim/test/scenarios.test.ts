/** The ready-made lines the game's Company buttons load (Sample line: Series A; Garage line). */
import { describe, expect, it } from 'vitest';
import { SERIES_A_LINE, garageLine, machineStatus, seriesALine, type MachineEntity } from '../src/index';

describe('the Series A sample line', () => {
  it('places every building it names, and every action is accepted', () => {
    const sim = seriesALine();
    expect(sim.state.pending).toEqual([]);
    for (const [type, p] of Object.entries(SERIES_A_LINE)) expect(sim.entityAt(p.x, p.y)?.type).toBe(type);
  });

  it('runs people and AI together: power, compute, seniors and reviewed code reach the shipping dock', () => {
    const sim = seriesALine();
    sim.run(20 * 300);
    const s = sim.state.stats;
    expect(s.shipped).toBeGreaterThanOrEqual(8);
    expect(s.produced.coal ?? 0).toBeGreaterThan(0);
    expect(s.produced.senior ?? 0).toBeGreaterThan(0);
    expect(s.humanWork).toBeGreaterThan(0);
    expect(s.humanWork).toBeLessThan(1);
    for (const key of ['copilotDesk', 'seniorDesk', 'hackathon', 'bugBash', 'generator', 'server'] as const) {
      const m = sim.entityAt(SERIES_A_LINE[key].x, SERIES_A_LINE[key].y) as MachineEntity;
      const status = machineStatus(sim, m.id)!;
      expect(['no-power', 'no-compute', 'jammed'], key).not.toContain(status.state);
    }
  });

  it('ships faster than the people-only Garage line', () => {
    const a = seriesALine();
    const g = garageLine();
    a.run(20 * 600);
    g.run(20 * 600);
    expect(a.state.stats.shipped).toBeGreaterThan(g.state.stats.shipped);
  });
});
