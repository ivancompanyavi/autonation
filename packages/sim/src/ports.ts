import { BUILDINGS, type PortKind } from './config';
import { sizeOf } from './entities';
import { DX, DY } from './grid';
import type { Dir, MachineEntity } from './types';

export interface Port {
  kind: PortKind;
  /** the cell inside the building */
  x: number;
  y: number;
  /** the edge of that cell the port is on */
  side: Dir;
  /** the neighbouring cell outside, where a belt or line must be */
  ox: number;
  oy: number;
}

/** A machine's ports in world coordinates, rotated with the machine. */
export function portsOf(m: Pick<MachineEntity, 'type' | 'x' | 'y' | 'dir'>): Port[] {
  const defs = BUILDINGS[m.type as keyof typeof BUILDINGS]?.ports ?? [];
  const s = sizeOf(m.type);
  const turns = (m.dir - 1 + 4) % 4; // ports are defined facing east
  return defs.map((p) => {
    let x = p.x;
    let y = p.y;
    let side = p.side as number;
    for (let i = 0; i < turns; i++) {
      [x, y] = [s - 1 - y, x];
      side = (side + 1) % 4;
    }
    const wx = m.x + x;
    const wy = m.y + y;
    return { kind: p.kind, x: wx, y: wy, side: side as Dir, ox: wx + DX[side]!, oy: wy + DY[side]! };
  });
}
