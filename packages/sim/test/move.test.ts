import { describe, expect, it } from 'vitest';
import { BASIC_LINE, basicLine, type BeltEntity, type MachineEntity } from '../src/index';

const ALL = { x0: 0, y0: 0, x1: 30, y1: 14 };

describe('moving buildings', () => {
  it('moves a whole line with its belts, lines and items, and it keeps working exactly the same', () => {
    const moved = basicLine({ seed: 42 });
    const still = basicLine({ seed: 42 });
    moved.run(1000);
    still.run(1000);
    const itemsBefore = Object.values(moved.state.entities).filter((e) => e.type === 'belt' && (e as BeltEntity).item).length;
    expect(itemsBefore).toBeGreaterThan(0);
    moved.queue({ kind: 'move', ...ALL, dx: 30, dy: 40 });
    moved.run(3000);
    still.run(3000);
    expect(moved.state.stats).toEqual(still.state.stats);
    const asm = moved.entityAt(BASIC_LINE.assembler.x + 30, BASIC_LINE.assembler.y + 40) as MachineEntity;
    expect(asm.type).toBe('assembler');
    expect(moved.entityAt(BASIC_LINE.assembler.x, BASIC_LINE.assembler.y)).toBeUndefined();
  });

  it('refuses a move onto occupied cells or off the map, and changes nothing', () => {
    const sim = basicLine();
    const before = sim.serialize();
    // The coder onto the reviewer's cell.
    sim.queue({ kind: 'move', x0: 14, y0: 9, x1: 14, y1: 9, dx: 2, dy: 0 });
    let events = sim.applyPending();
    expect(events[0]?.level).toBe('warn');
    sim.queue({ kind: 'move', ...ALL, dx: 0, dy: -5 });
    events = sim.applyPending();
    expect(events[0]?.level).toBe('warn');
    expect(sim.serialize()).toBe(before);
  });

  it('allows overlapping its own old position', () => {
    const sim = basicLine();
    expect(sim.canMove(ALL.x0, ALL.y0, ALL.x1, ALL.y1, 1, 0)).toBe(true);
    sim.queue({ kind: 'move', ...ALL, dx: 1, dy: 0 });
    sim.applyPending();
    expect(sim.entityAt(BASIC_LINE.coder.x + 1, BASIC_LINE.coder.y)?.type).toBe('coder');
  });

  it('moves a building alone, carrying the line cells under it but not belts outside the selection', () => {
    const sim = basicLine();
    const { x, y } = BASIC_LINE.server; // 2x2 server
    expect(sim.canMove(x, y, x + 1, y + 1, 0, -3)).toBe(true);
    sim.queue({ kind: 'move', x0: x, y0: y, x1: x + 1, y1: y + 1, dx: 0, dy: -3 });
    sim.applyPending();
    expect(sim.entityAt(x, y - 3)?.type).toBe('server');
    sim.run(50);
    // Now disconnected from both networks: no compute for the agents.
    expect(sim.machineSpeed(sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y)!.id)).toBe(0);
  });
});
