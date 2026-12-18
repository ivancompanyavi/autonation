import { describe, expect, it } from 'vitest';
import { BASIC_LINE, basicLine, machineStatus, Sim, type MachineEntity } from '../src/index';

const at = (sim: Sim, p: { x: number; y: number }) => sim.entityAt(p.x, p.y) as MachineEntity;

describe('machine status', () => {
  it('a healthy line raises no alerts', () => {
    const sim = basicLine();
    sim.run(1600);
    for (const m of Object.values(sim.state.entities)) {
      const s = machineStatus(sim, m.id);
      if (s) expect(s.alert, `${m.type}: ${s.message}`).toBe(false);
    }
    expect(machineStatus(sim, at(sim, BASIC_LINE.coder).id)!.state).toBe('working');
  });

  it('an unconnected agent has no power and says how to fix it', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'coder', x: 5, y: 5, model: '1.0' });
    sim.applyPending();
    sim.run(1);
    const s = machineStatus(sim, at(sim, { x: 5, y: 5 }).id)!;
    expect(s.state).toBe('no-power');
    expect(s.alert).toBe(true);
    expect(s.message).toMatch(/power port/);
  });

  it('a mine with nowhere to put its output is blocked, after a grace period', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'coalMine', x: 0, y: 0 });
    sim.applyPending();
    sim.run(25); // one cycle done, output stuck
    const early = machineStatus(sim, at(sim, { x: 0, y: 0 }).id)!;
    expect(early.state).toBe('blocked');
    expect(early.alert).toBe(false);
    sim.run(120);
    expect(machineStatus(sim, at(sim, { x: 0, y: 0 }).id)!.alert).toBe(true);
  });

  it('a generator without coal is starved; the line without a reviewer shows the assembler jammed', () => {
    const sim = basicLine({ reviewer: false });
    let jammed = false;
    for (let i = 0; i < 4000 && !jammed; i += 20) {
      sim.run(20);
      jammed = machineStatus(sim, at(sim, BASIC_LINE.assembler).id)!.state === 'jammed';
    }
    expect(jammed).toBe(true);

    const lone = Sim.create(1);
    lone.queue({ kind: 'place', type: 'generator', x: 0, y: 0 });
    lone.applyPending();
    lone.run(300);
    const s = machineStatus(lone, at(lone, { x: 0, y: 0 }).id)!;
    expect(s.state).toBe('starved');
    expect(s.alert).toBe(true);
    expect(s.message).toMatch(/coal/);
  });

  it('reports a slowdown when its network is short', () => {
    const sim = basicLine();
    sim.run(400);
    sim.queue({ kind: 'remove', x: BASIC_LINE.generatorB.x, y: BASIC_LINE.generatorB.y });
    // One generator (6 MW) exactly covers the line; another data mine on the power trunk tips it over.
    sim.queue({ kind: 'place', type: 'dataMine', x: 5, y: 9, dir: 1 });
    sim.run(200);
    const coder = machineStatus(sim, at(sim, BASIC_LINE.coder).id)!;
    expect(coder.state).toBe('slow');
    expect(coder.message).toMatch(/short of power/);
  });
});
