import { describe, expect, it } from 'vitest';
import { BASIC_LINE, FlowRates, basicLine, maxRates, type MachineEntity } from '../src/index';

describe('flow rates', () => {
  it('reports per-minute averages that match the steady state of the basic line', () => {
    const sim = basicLine({ seed: 42 });
    const rates = new FlowRates();
    sim.run(1000); // warm up
    for (let i = 0; i < 1220; i++) {
      sim.step();
      rates.sample(sim);
    }
    const id = (p: { x: number; y: number }) => sim.entityAt(p.x, p.y)!.id;

    const coalMine = rates.rates(sim, id(BASIC_LINE.coalMine))!;
    expect(coalMine.seconds).toBe(60);
    expect(coalMine.out.coal).toBe(60); // 1 coal / 20 ticks

    const coder = rates.rates(sim, id(BASIC_LINE.coder))!;
    expect(coder.out.code).toBeGreaterThan(25); // 1.0 coder: 30 blocks/min at full speed
    expect(coder.out.code).toBeLessThanOrEqual(31);
    expect(coder.in.data).toBeCloseTo(coder.out.code! * 2, -1);

    const asm = rates.rates(sim, id(BASIC_LINE.assembler))!;
    expect(asm.out.feature).toBeGreaterThan(4);
    expect(asm.out.feature).toBeLessThan(7);
  });

  it('reads a constant rate for machines running at a steady rhythm', () => {
    const sim = basicLine({ seed: 42 });
    const rates = new FlowRates();
    const coal = sim.entityAt(BASIC_LINE.coalMine.x, BASIC_LINE.coalMine.y)!.id;
    const seen = new Set<number>();
    for (let i = 0; i < 6000; i++) {
      sim.step();
      rates.sample(sim);
      if (i > 2000) seen.add(rates.rates(sim, coal)!.out.coal!);
    }
    expect([...seen]).toEqual([60]);
  });

  it('gives the full-speed maximum from the config', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    const coder = sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y) as MachineEntity;
    expect(maxRates(coder, sim.state)).toEqual({ in: { data: 60 }, out: { code: 30 } });
    coder.model = '2.0';
    expect(maxRates(coder, sim.state)).toEqual({ in: { data: 120 }, out: { code: 60 } });
  });

  it('resets when the sim is replaced', () => {
    const a = basicLine();
    const rates = new FlowRates();
    a.run(100);
    rates.sample(a);
    const b = basicLine();
    expect(rates.rates(b, b.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y)!.id)).toBeNull();
  });
});
