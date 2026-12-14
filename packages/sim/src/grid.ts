import type { Dir } from './types';

export const DX = [0, 1, 0, -1] as const;
export const DY = [-1, 0, 1, 0] as const;

export function opposite(d: Dir): Dir {
  return ((d + 2) % 4) as Dir;
}

export function rotateCW(d: Dir): Dir {
  return ((d + 1) % 4) as Dir;
}

/** Cells just outside side `side` of a size×size footprint at (x, y). */
export function sideCells(x: number, y: number, size: number, side: Dir): Array<[number, number]> {
  const cells: Array<[number, number]> = [];
  for (let i = 0; i < size; i++) {
    switch (side) {
      case 0: cells.push([x + i, y - 1]); break;
      case 1: cells.push([x + size, y + i]); break;
      case 2: cells.push([x + i, y + size]); break;
      case 3: cells.push([x - 1, y + i]); break;
    }
  }
  return cells;
}

/** Which side of a size×size footprint at (x, y) the outside cell (cx, cy) touches, or null. */
export function sideOf(x: number, y: number, size: number, cx: number, cy: number): Dir | null {
  const inX = cx >= x && cx < x + size;
  const inY = cy >= y && cy < y + size;
  if (inX && cy === y - 1) return 0;
  if (inY && cx === x + size) return 1;
  if (inX && cy === y + size) return 2;
  if (inY && cx === x - 1) return 3;
  return null;
}
