/** Shared look of the map: sizes, colours, and the port shapes used by the map and the ghosts. */
import Phaser from 'phaser';
import { DX, DY, type PortView } from '@autonation/sim';
import * as sk from './sketch';
import { BLUE_INK, INK, PAPER, PENCIL, RED_INK, seedOf } from './sketch';

export const CELL = 32;

/** Sticky-note colours, one per building. */
export const COLORS: Record<string, number> = {
  coalMine: 0xc9c2b4,
  generator: 0xffb56b,
  dataMine: 0x9fd4ff,
  server: 0xc9b6ff,
  coder: 0xb6ef8f,
  reviewer: 0xff9fc8,
  assembler: 0xfff07a,
  shipIt: 0x7fe0b5,
  trash: 0xd9cbbd,
  university: 0xb7c4d6,
  productOwner: 0xf5e6a8,
  office: 0xa8d8ea,
  bugBash: 0xc8e6a0,
  hackathon: 0xffc6a8,
  coffeeMachine: 0xd8b48a,
  copilotDesk: 0xb9d7ff,
  seniorDesk: 0xe6c8f2,
  labelDesk: 0xffd1a8,
};

export const LABELS: Record<string, string> = {
  coalMine: 'Coal',
  generator: 'Gen',
  dataMine: 'Data',
  server: 'Server',
  coder: 'Code',
  reviewer: 'Rev',
  assembler: 'Assembler',
  shipIt: 'Ship it',
  trash: 'Trash',
  university: 'University',
  productOwner: 'Product owner',
  office: '',
  bugBash: 'Bug bash',
  hackathon: 'Hackathon',
  coffeeMachine: 'Coffee',
  copilotDesk: '',
  seniorDesk: '',
  labelDesk: '',
};

/** Fonts for map text (loaded in main.ts before the game starts). */
export const HAND_FONT = '"Caveat", "Patrick Hand", cursive';
export const LABEL_STYLE = { fontFamily: HAND_FONT, fontSize: '14px', fontStyle: 'bold', color: '#2b2a35', align: 'center' } as const;

/** Belt lane marker per tier: plain grey, fast red, express blue. */
export const BELT_TIER_COLORS: readonly number[] = [0xcfc8b8, 0xf2a29a, 0x9cc3f0];

/** Power lines are yellow highlighter, compute lines blue ballpoint. */
export const POWER_COLOR = 0xffd92e;
export const COMPUTE_COLOR = BLUE_INK;
/** Power and compute lines are drawn off-centre so both fit in one cell. */
export const LINE_OFFSET = { powerLine: -5, computeLine: 5 } as const;
export const PORT_COLORS = { in: PENCIL, out: INK, pass: INK, reject: RED_INK, power: 0xe0a800, compute: COMPUTE_COLOR, bug: 0x2f8f3a, filter: COMPUTE_COLOR } as const;
export const isCablePort = (p: PortView) => p.kind === 'power' || p.kind === 'compute';

const portSeed = (p: PortView) => seedOf(p.x, p.y, p.side, p.kind.length);

/** Belt port: a pencilled notch on the cell edge with an inked arrowhead pointing in (input) or out (output, reject). */
export function itemPort(g: Phaser.GameObjects.Graphics, p: PortView): void {
  const cx = p.x * CELL + CELL / 2;
  const cy = p.y * CELL + CELL / 2;
  const fx = DX[p.side], fy = DY[p.side];
  const px = -fy, py = fx;
  const ex = cx + (fx * CELL) / 2;
  const ey = cy + (fy * CELL) / 2;
  const alpha = p.connected ? 1 : 0.45;
  const seed = portSeed(p);
  const color = PORT_COLORS[p.kind];
  // Notch: a short pencil bracket straddling the edge.
  const w = CELL * 0.28;
  sk.line(g, ex - px * w + fx * 3, ey - py * w + fy * 3, ex + px * w + fx * 3, ey + py * w + fy * 3, seed, { width: 1.2, color: PENCIL, alpha: 0.5 * alpha, passes: 1 });
  // Arrowhead: filled ink triangle with a sketchy outline.
  const s = 5.5;
  const into = p.kind === 'in';
  const dir = into ? -1 : 1;
  const tipX = ex + fx * dir * s * 0.9, tipY = ey + fy * dir * s * 0.9;
  const baseX = ex - fx * dir * s * 0.7, baseY = ey - fy * dir * s * 0.7;
  const pts: sk.Pt[] = [[tipX, tipY], [baseX + px * s, baseY + py * s], [baseX - px * s, baseY - py * s]];
  sk.blob(g, pts, seed + 3, p.kind === 'in' ? PAPER : color, alpha, 0.6);
  sk.polyline(g, pts, seed + 5, { width: 1.4, color, alpha, rough: 0.6, passes: 1 }, true);
}

/**
 * Power or compute port: a little inked socket on the cell edge. When a line sits on the cell outside,
 * a cable (highlighter or ballpoint, like its line) runs from the line's node straight into the socket.
 */
export function cablePort(g: Phaser.GameObjects.Graphics, p: PortView): void {
  const power = p.kind === 'power';
  const off = power ? LINE_OFFSET.powerLine : LINE_OFFSET.computeLine;
  const fx = DX[p.side], fy = DY[p.side];
  const seed = portSeed(p);
  const sx = p.x * CELL + CELL / 2 + (fx === 0 ? off : (fx * CELL) / 2);
  const sy = p.y * CELL + CELL / 2 + (fy === 0 ? off : (fy * CELL) / 2);
  if (p.connected) {
    const nx = p.ox * CELL + CELL / 2 + off;
    const ny = p.oy * CELL + CELL / 2 + off;
    if (power) sk.line(g, nx, ny, sx, sy, seed, { width: 7, color: 0xfbe57c, passes: 1, rough: 0.5 });
    else sk.line(g, nx, ny, sx, sy, seed, { width: 1.8, color: COMPUTE_COLOR, rough: 0.8 });
  }
  const r = 3.6;
  const fill = power ? POWER_COLOR : 0x9fb8ff;
  if (p.connected) sk.blob(g, [[sx - r, sy - r], [sx + r, sy - r], [sx + r, sy + r], [sx - r, sy + r]], seed + 1, fill, 1, 0.5);
  sk.rect(g, sx - r, sy - r, r * 2, r * 2, seed + 2, { width: 1.3, color: power ? INK : COMPUTE_COLOR, rough: 0.5, passes: 1, alpha: p.connected ? 1 : 0.6 });
}

export function distToSegment(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const vx = bx - ax, vy = by - ay;
  const t = Math.max(0, Math.min(1, ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy || 1)));
  return Math.hypot(px - (ax + t * vx), py - (ay + t * vy));
}
