import { describe, expect, it } from 'vitest';
import { ASSEMBLER, GENERATOR, PLACEABLE, describeBuildingType, getModel, Sim } from '../src/index';

describe('describeBuildingType', () => {
  it('describes every placeable type', () => {
    for (const t of PLACEABLE) {
      const v = describeBuildingType(t);
      expect(v.name.length).toBeGreaterThan(0);
      expect(v.summary.length).toBeGreaterThan(0);
    }
  });

  it('gives full-speed rates, demand and ports from the config', () => {
    const asm = describeBuildingType('assembler');
    expect(asm.size).toBe(ASSEMBLER.size);
    expect(asm.takes).toEqual([{ kind: 'code', perMinute: 60 }]);
    expect(asm.makes).toEqual([{ kind: 'feature', perMinute: 12 }]);
    expect(asm.power).toBe(ASSEMBLER.power);
    expect(asm.ports).toEqual({ in: 1, out: 1, power: 1 });
    expect(describeBuildingType('generator').supplies).toEqual({ amount: GENERATOR.supplyMW, unit: 'MW' });
    expect(describeBuildingType('coalMine').power).toBeNull();
  });

  it('uses the chosen model for agents and shows the spec-sheet failure rate', () => {
    const v1 = describeBuildingType('coder', '1.0');
    const v2 = describeBuildingType('coder', '2.0');
    expect(v1.compute).toBe(getModel('1.0').coder.compute);
    expect(v2.compute).toBe(getModel('2.0').coder.compute);
    expect(v2.failureRate).toBe(getModel('2.0').defectRate);
    expect(describeBuildingType('reviewer').ports.reject).toBe(1);
  });
});

describe('canPlace', () => {
  it('rejects taken cells and the map edge, and allows lines under buildings', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'assembler', x: 5, y: 5 });
    sim.applyPending();
    expect(sim.canPlace('trash', 7, 7).ok).toBe(false);
    expect(sim.canPlace('trash', 8, 8).ok).toBe(true);
    expect(sim.canPlace('assembler', 62, 0).ok).toBe(false);
    expect(sim.canPlace('powerLine', 6, 6).ok).toBe(true);
  });
});
