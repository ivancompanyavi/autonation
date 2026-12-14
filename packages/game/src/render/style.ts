/** Shared look of the map: sizes, colours, and the port shapes used by the map and the ghosts. */
import Phaser from 'phaser';
import { DX, DY, type PortView } from '@autonation/sim';

export const CELL = 32;

export const COLORS: Record<string, number> = {
  coalMine: 0x5a4a3a,
  generator: 0x8a5a2a,
  dataMine: 0x2a5a8a,
  server: 0x3a3a6a,
  coder: 0x2a7a5a,
  reviewer: 0x7a5aa0,
  assembler: 0x6a6a3a,
  shipIt: 0x2a8a3a,
  trash: 0x4a2a2a,
};

export const LABELS: Record<string, string> = {
  coalMine: 'COAL',
  generator: 'GEN',
  dataMine: 'DATA',
  server: 'SRV',
  coder: 'CODE',
  reviewer: 'REV',
  assembler: 'ASSEMBLER',
  shipIt: 'SHIP IT',
  trash: 'TRASH',
};

export const POWER_COLOR = 0xf2c94c;
export const COMPUTE_COLOR = 0x56ccf2;
/** Power and compute lines are drawn off-centre so both fit in one cell. */
export const LINE_OFFSET = { powerLine: -5, computeLine: 5 } as const;
export const PORT_COLORS = { in: 0xb8bec9, out: 0xffffff, reject: 0xef5d5d, power: POWER_COLOR, compute: COMPUTE_COLOR } as const;
export const isCablePort = (p: PortView) => p.kind === 'power' || p.kind === 'compute';

/** Belt port: a socket on the cell edge with an arrow pointing in (input) or out (output, reject). */
export function itemPort(g: Phaser.GameObjects.Graphics, p: PortView): void {
  const cx = p.x * CELL + CELL / 2;
  const cy = p.y * CELL + CELL / 2;
  const fx = DX[p.side], fy = DY[p.side];
  const px = -fy, py = fx;
  const ex = cx + (fx * CELL) / 2;
  const ey = cy + (fy * CELL) / 2;
  const alpha = p.connected ? 1 : 0.5;
  // Socket: a dark tab straddling the edge, as wide as most of the cell.
  const w = CELL * 0.6, d = 8;
  g.fillStyle(0x0d0f12, 0.85 * alpha).fillRect(
    ex - Math.abs(px) * (w / 2) - Math.abs(fx) * (d / 2),
    ey - Math.abs(py) * (w / 2) - Math.abs(fy) * (d / 2),
    Math.abs(px) * w + Math.abs(fx) * d,
    Math.abs(py) * w + Math.abs(fy) * d,
  );
  const color = PORT_COLORS[p.kind];
  const s = 5;
  const dir = p.kind === 'in' ? -1 : 1; // arrow points into the building for inputs
  const tipX = ex + fx * dir * s * 0.8, tipY = ey + fy * dir * s * 0.8;
  const baseX = ex - fx * dir * s * 0.8, baseY = ey - fy * dir * s * 0.8;
  g.fillStyle(color, alpha).fillTriangle(tipX, tipY, baseX + px * s, baseY + py * s, baseX - px * s, baseY - py * s);
}

/**
 * Power or compute port: a coloured socket on the cell edge. When a line sits on the cell outside,
 * a thick cable runs from the line's node straight into the socket.
 */
export function cablePort(g: Phaser.GameObjects.Graphics, p: PortView): void {
  const color = PORT_COLORS[p.kind];
  const off = p.kind === 'power' ? LINE_OFFSET.powerLine : LINE_OFFSET.computeLine;
  const fx = DX[p.side], fy = DY[p.side];
  // On the edge, shifted along it by the same offset its lines use, so the cable is straight.
  const sx = p.x * CELL + CELL / 2 + (fx === 0 ? off : (fx * CELL) / 2);
  const sy = p.y * CELL + CELL / 2 + (fy === 0 ? off : (fy * CELL) / 2);
  if (p.connected) {
    const nx = p.ox * CELL + CELL / 2 + off;
    const ny = p.oy * CELL + CELL / 2 + off;
    g.lineStyle(3, color, 1).lineBetween(nx, ny, sx, sy);
    g.fillStyle(color).fillCircle(nx, ny, 3.5);
  }
  const r = 4;
  g.fillStyle(0x0d0f12, 0.9).fillRect(sx - r - 1, sy - r - 1, (r + 1) * 2, (r + 1) * 2);
  if (p.connected) g.fillStyle(color, 1).fillRect(sx - r, sy - r, r * 2, r * 2);
  else g.lineStyle(1.5, color, 0.8).strokeRect(sx - r + 0.75, sy - r + 0.75, r * 2 - 1.5, r * 2 - 1.5);
}

export function distToSegment(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const vx = bx - ax, vy = by - ay;
  const t = Math.max(0, Math.min(1, ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy || 1)));
  return Math.hypot(px - (ax + t * vx), py - (ay + t * vy));
}
