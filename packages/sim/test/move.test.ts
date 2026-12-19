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

  it('without reconnect, moving a building alone leaves it disconnected', () => {
    const sim = basicLine();
    const { x, y } = BASIC_LINE.server;
    sim.queue({ kind: 'move', x0: x, y0: y, x1: x + 1, y1: y + 1, dx: 0, dy: -3, reconnect: false });
    sim.applyPending();
    expect(sim.entityAt(x, y - 3)?.type).toBe('server');
    sim.run(50);
    expect(sim.machineSpeed(sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y)!.id)).toBe(0);
  });

  it('reconnects power and compute lines to a moved server', () => {
    const sim = basicLine({ seed: 42 });
    const { x, y } = BASIC_LINE.server;
    sim.queue({ kind: 'move', x0: x, y0: y, x1: x + 1, y1: y + 1, dx: 0, dy: -3 });
    const events = sim.applyPending();
    expect(events.some((e) => e.text.startsWith('Reconnected'))).toBe(true);
    const server = sim.entityAt(x, y - 3)!;
    const coder = sim.entityAt(BASIC_LINE.coder.x, BASIC_LINE.coder.y)!;
    expect(sim.networkOf(server.id, 'computeLine')!.index).toBe(sim.networkOf(coder.id, 'computeLine')!.index);
    expect(sim.networkOf(server.id, 'powerLine')!.index).toBe(sim.networkOf(coder.id, 'powerLine')!.index);
    expect(sim.networks('powerLine')).toHaveLength(1);
    expect(sim.networks('computeLine')).toHaveLength(1);
    sim.run(4000);
    expect(sim.state.stats.shipped).toBeGreaterThanOrEqual(10);
  });

  it('re-lays the belts into and out of a moved assembler, and the line keeps shipping', () => {
    const sim = basicLine({ seed: 42 });
    const { x, y } = BASIC_LINE.assembler; // 3x3
    sim.queue({ kind: 'move', x0: x, y0: y, x1: x + 2, y1: y + 2, dx: 1, dy: 4 });
    const events = sim.applyPending();
    expect(events.filter((e) => e.level === 'warn')).toEqual([]);
    expect(sim.entityAt(x + 1, y + 4)?.type).toBe('assembler');
    expect(sim.networks('powerLine')).toHaveLength(1);
    sim.run(4000);
    expect(sim.state.stats.shipped).toBeGreaterThanOrEqual(10);
  });

  it('re-lays belts around a moved coder', () => {
    const sim = basicLine({ seed: 42 });
    const { x, y } = BASIC_LINE.coder;
    sim.queue({ kind: 'move', x0: x, y0: y, x1: x, y1: y, dx: 0, dy: 3 });
    const events = sim.applyPending();
    expect(events.filter((e) => e.level === 'warn')).toEqual([]);
    sim.run(4000);
    expect(sim.state.stats.shipped).toBeGreaterThanOrEqual(10);
  });

  it('warns and still moves when a connection cannot be re-laid', () => {
    const sim = basicLine();
    // Wall the coder's new spot in with trash bins so no belt can reach it.
    const nx = 40, ny = 40;
    for (const [tx, ty] of [[nx - 1, ny], [nx + 1, ny], [nx, ny - 1], [nx, ny + 1]] as const)
      sim.queue({ kind: 'place', type: 'trash', x: tx, y: ty });
    sim.applyPending();
    const { x, y } = BASIC_LINE.coder;
    sim.queue({ kind: 'move', x0: x, y0: y, x1: x, y1: y, dx: nx - x, dy: ny - y });
    const events = sim.applyPending();
    expect(sim.entityAt(nx, ny)?.type).toBe('coder');
    expect(events.some((e) => e.level === 'warn' && e.text.includes("Couldn't reconnect"))).toBe(true);
  });
});
