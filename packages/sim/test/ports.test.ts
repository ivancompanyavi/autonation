import { describe, expect, it } from 'vitest';
import { BASIC_LINE, basicLine, describePorts, portsOf, Sim, type BeltEntity, type MachineEntity } from '../src/index';

describe('ports', () => {
  it('rotate with the building', () => {
    // An assembler facing east takes input at its middle-left cell and outputs at its middle-right cell.
    const east = portsOf({ type: 'assembler', x: 10, y: 10, dir: 1 });
    expect(east.find((p) => p.kind === 'in')).toMatchObject({ x: 10, y: 11, side: 3, ox: 9, oy: 11 });
    expect(east.find((p) => p.kind === 'out')).toMatchObject({ x: 12, y: 11, side: 1, ox: 13, oy: 11 });
    // Facing south, the input is on the top edge and the output on the bottom edge.
    const south = portsOf({ type: 'assembler', x: 10, y: 10, dir: 2 });
    expect(south.find((p) => p.kind === 'in')).toMatchObject({ x: 11, y: 10, side: 0, ox: 11, oy: 9 });
    expect(south.find((p) => p.kind === 'out')).toMatchObject({ x: 11, y: 12, side: 2, ox: 11, oy: 13 });
    // A generator's power port is on its bottom-right cell, east side; facing south it turns to the bottom-left cell, south side.
    expect(portsOf({ type: 'generator', x: 10, y: 10, dir: 1 }).find((p) => p.kind === 'power')).toMatchObject({ x: 11, y: 11, side: 1, ox: 12, oy: 11 });
    expect(portsOf({ type: 'generator', x: 10, y: 10, dir: 2 }).find((p) => p.kind === 'power')).toMatchObject({ x: 10, y: 11, side: 2, ox: 10, oy: 12 });
  });

  it('a belt delivers only at an input port cell', () => {
    // A generator facing east has its coal input on its top-left cell.
    const make = (beltY: number) => {
      const sim = Sim.create(1);
      sim.queue({ kind: 'place', type: 'generator', x: 1, y: 0, dir: 1 });
      sim.queue({ kind: 'place', type: 'belt', x: 0, y: beltY, dir: 1 });
      sim.applyPending();
      (sim.entityAt(0, beltY) as BeltEntity).item = { id: 1, kind: 'coal' };
      sim.run(20);
      return sim;
    };
    const atPort = make(0);
    expect((atPort.entityAt(0, 0) as BeltEntity).item).toBeNull();
    const offPort = make(1);
    expect((offPort.entityAt(0, 1) as BeltEntity).item?.id).toBe(1);
    expect((offPort.entityAt(1, 0) as MachineEntity).input).toHaveLength(0);
  });

  it('a machine outputs only onto belts at its output ports', () => {
    // A coder facing east outputs on its east edge; a belt north of it gets nothing.
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'coder', x: 5, y: 5, dir: 1, model: '1.0' });
    sim.queue({ kind: 'place', type: 'belt', x: 5, y: 6, dir: 2 });
    sim.applyPending();
    const coder = sim.entityAt(5, 5) as MachineEntity;
    coder.output.push({ id: 1, kind: 'code', model: '1.0' });
    sim.run(5);
    expect((sim.entityAt(5, 6) as BeltEntity).item).toBeNull();
    sim.queue({ kind: 'place', type: 'belt', x: 6, y: 5, dir: 1 });
    sim.run(5);
    expect(coder.output).toHaveLength(0);
  });

  it('a line connects a machine only at a port of its kind', () => {
    // A data mine facing east has its power port on the top edge of its top-left cell.
    const powered = (x: number, y: number) => {
      const sim = Sim.create(1);
      sim.queue({ kind: 'place', type: 'dataMine', x: 5, y: 5, dir: 1 });
      sim.queue({ kind: 'place', type: 'powerLine', x, y });
      sim.applyPending();
      return sim.networkOf((sim.entityAt(5, 5) as MachineEntity).id, 'powerLine') !== undefined;
    };
    expect(powered(5, 4)).toBe(true);
    expect(powered(6, 4)).toBe(false); // top edge, but the wrong cell
    expect(powered(4, 5)).toBe(false); // west edge
  });
});

describe('describePorts', () => {
  it('reports which ports have a belt or line plugged in', () => {
    const sim = basicLine();
    const asm = sim.entityAt(BASIC_LINE.assembler.x, BASIC_LINE.assembler.y) as MachineEntity;
    const ports = describePorts(sim, asm);
    expect(ports.every((p) => p.connected)).toBe(true);
    const coder = sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y) as MachineEntity;
    expect(describePorts(sim, coder).map((p) => [p.kind, p.connected])).toEqual([
      ['in', true],
      ['out', true],
      ['power', true],
      ['compute', true],
    ]);
    sim.queue({ kind: 'remove', x: 15, y: 9 });
    sim.applyPending();
    expect(describePorts(sim, coder).find((p) => p.kind === 'out')!.connected).toBe(false);
  });
});
