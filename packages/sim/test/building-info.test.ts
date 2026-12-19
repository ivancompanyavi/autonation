import { describe, expect, it } from 'vitest';
import { BUILDINGS, DEVELOPERS, PLACEABLE, buildingIo, describeBuildingType, getModel, machineIo, Sim } from '../src/index';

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
    expect(asm.size).toBe(BUILDINGS.assembler.size);
    expect(asm.takes).toEqual([{ kind: 'code', perMinute: 60 }]);
    expect(asm.makes).toEqual([{ kind: 'feature', perMinute: 12 }]);
    expect(asm.power).toBeNull(); // assemblers run in the Garage, before power exists
    expect(asm.ports).toEqual({ in: 1, out: 1 });
    expect(describeBuildingType('generator').supplies).toEqual(BUILDINGS.generator.supplies);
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

describe('BUILDINGS table', () => {
  it('drives every machine type: entries are complete and ports sit inside the footprint', () => {
    for (const [type, def] of Object.entries(BUILDINGS)) {
      expect(def.name, type).not.toBe('');
      expect(def.summary, type).not.toBe('');
      for (const p of def.ports) {
        expect(p.x, type).toBeLessThan(def.size);
        expect(p.y, type).toBeLessThan(def.size);
      }
    }
  });
});

describe('buildingIo: what every building needs and makes', () => {
  it('says something for every building, needs and makes', () => {
    for (const t of PLACEABLE) {
      if (t === 'belt' || t === 'powerLine' || t === 'computeLine') continue;
      const io = describeBuildingType(t).io!;
      expect(io.needs.length, t).toBeGreaterThan(0);
      expect(io.makes.length, t).toBeGreaterThan(0);
      for (const l of [...io.needs, ...io.makes]) expect(l.text.length).toBeGreaterThan(0);
    }
  });

  it('a university needs nothing and makes juniors', () => {
    const io = buildingIo('university');
    expect(io.needs).toEqual([{ what: 'nothing', text: 'Nothing' }]);
    expect(io.makes[0]).toMatchObject({ what: 'item', kind: 'junior', amount: (60 * 20) / BUILDINGS.university.cycleTicks });
  });

  it('an office needs a developer and a user story, and makes code blocks and bugs', () => {
    const io = buildingIo('office');
    expect(io.needs.map((l) => l.kind)).toEqual(['junior', 'story']);
    expect(io.needs[0]).toMatchObject({ amount: (60 * 20) / DEVELOPERS.junior.cycleTicks, port: 'in' });
    expect(io.needs[0]!.text).toContain('Juniors or intermediates or seniors');
    expect(io.makes.map((l) => [l.kind, l.port])).toEqual([
      ['code', 'out'],
      ['bug', 'bug'],
    ]);
    expect(io.makes[1]!.amount).toBeCloseTo(((60 * 20) / DEVELOPERS.junior.cycleTicks) * DEVELOPERS.junior.bugRate);
  });

  it('power and compute come from the config and the model', () => {
    expect(buildingIo('generator').makes[0]).toMatchObject({ what: 'power', amount: BUILDINGS.generator.supplies!.amount });
    expect(buildingIo('server').needs[0]).toMatchObject({ what: 'power', amount: BUILDINGS.server.power });
    const coder = buildingIo('coder', '2.0');
    expect(coder.needs.find((l) => l.what === 'compute')!.amount).toBe(getModel('2.0').coder.compute);
    expect(coder.needs[0]!.text).toContain('Data or user stories');
  });

  it('reviewers send defective blocks out a reject port; labelling desks need a training run', () => {
    expect(buildingIo('seniorDesk').makes.map((l) => l.port)).toEqual(['out', 'reject']);
    const label = buildingIo('labelDesk');
    expect(label.needs.some((l) => l.what === 'training')).toBe(true);
    expect(label.makes[0]!.what).toBe('training');
    expect(buildingIo('trash').makes[0]!.what).toBe('nothing');
    expect(buildingIo('shipIt').makes[0]!.what).toBe('ship');
  });

  it('placed buildings: a human job needs developers as its crew, an agent without an approver does not', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'seniorDesk', x: 5, y: 5 });
    sim.applyPending();
    const id = sim.entityAt(5, 5)!.id;
    expect(machineIo(sim, id)!.needs.find((l) => l.what === 'crew')!.text).toMatch(/^Seniors: .* each works 10 cycles/);
    sim.queue({ kind: 'place', type: 'coder', x: 8, y: 8 });
    sim.applyPending();
    expect(machineIo(sim, sim.entityAt(8, 8)!.id)!.needs.some((l) => l.what === 'crew')).toBe(false);
    expect(machineIo(sim, sim.entityAt(0, 0)?.id ?? -1)).toBeNull();
  });
});
