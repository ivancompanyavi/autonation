/**
 * Hand-drawn primitives: wobbly pencil / marker strokes that jitter deterministically from a seed,
 * so a given entity always gets the same doodle and nothing shimmers from frame to frame.
 */
import Phaser from 'phaser';

export const INK = 0x2b2a35;
export const PENCIL = 0x5a5650;
export const RED_INK = 0xd23c3c;
export const BLUE_INK = 0x2a4fc0;
export const HIGHLIGHT = 0xffe23a;
export const PAPER = 0xf7f1e1;

type G = Phaser.GameObjects.Graphics;
export type Pt = [number, number];

/** Small seeded PRNG (mulberry32). */
export function rng(seed: number): () => number {
  let a = (seed * 2654435761) >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Mixes numbers into one seed. */
export function seedOf(...n: number[]): number {
  let h = 2166136261;
  for (const v of n) h = Math.imul(h ^ (Math.round(v * 7) | 0), 16777619);
  return h >>> 0;
}

const j = (r: () => number, amp: number) => (r() * 2 - 1) * amp;

/** Points of one wobbly stroke from a to b (a slightly bowed, jittered quadratic). */
function strokePts(r: () => number, x1: number, y1: number, x2: number, y2: number, rough: number): Phaser.Math.Vector2[] {
  const len = Math.hypot(x2 - x1, y2 - y1) || 1;
  const amp = Math.min(rough, 0.6 + len * 0.025);
  const ax = x1 + j(r, amp), ay = y1 + j(r, amp);
  const bx = x2 + j(r, amp), by = y2 + j(r, amp);
  const nx = -(y2 - y1) / len, ny = (x2 - x1) / len;
  const bow = j(r, Math.min(rough * 1.2, len * 0.035));
  const mx = (ax + bx) / 2 + nx * bow, my = (ay + by) / 2 + ny * bow;
  const n = Math.max(2, Math.min(8, Math.ceil(len / 10)));
  const pts: Phaser.Math.Vector2[] = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n, u = 1 - t;
    pts.push(new Phaser.Math.Vector2(u * u * ax + 2 * u * t * mx + t * t * bx, u * u * ay + 2 * u * t * my + t * t * by));
  }
  return pts;
}

export interface StrokeOpts {
  width?: number;
  color?: number;
  alpha?: number;
  /** Max jitter in px. */
  rough?: number;
  /** Number of overlapping passes (2 reads as a sketched line). */
  passes?: number;
}

export function line(g: G, x1: number, y1: number, x2: number, y2: number, seed: number, o: StrokeOpts = {}): void {
  const r = rng(seed);
  const passes = o.passes ?? 2;
  const width = o.width ?? 1.6;
  for (let p = 0; p < passes; p++) {
    g.lineStyle(p === 0 ? width : width * 0.75, o.color ?? INK, (o.alpha ?? 1) * (p === 0 ? 1 : 0.6));
    g.strokePoints(strokePts(r, x1, y1, x2, y2, o.rough ?? 1.4), false);
  }
}

export function polyline(g: G, pts: Pt[], seed: number, o: StrokeOpts = {}, closed = false): void {
  const n = closed ? pts.length : pts.length - 1;
  for (let i = 0; i < n; i++) {
    const a = pts[i]!, b = pts[(i + 1) % pts.length]!;
    line(g, a[0], a[1], b[0], b[1], seed + i * 31, o);
  }
}

/** A sketched rectangle: four strokes that overshoot the corners a little. */
export function rect(g: G, x: number, y: number, w: number, h: number, seed: number, o: StrokeOpts = {}): void {
  const r = rng(seed);
  const ov = () => 1 + r() * 2.5;
  line(g, x - ov(), y, x + w + ov(), y, seed + 1, o);
  line(g, x + w, y - ov(), x + w, y + h + ov(), seed + 2, o);
  line(g, x + w + ov(), y + h, x - ov(), y + h, seed + 3, o);
  line(g, x, y + h + ov(), x, y - ov(), seed + 4, o);
}

/** A sketched ellipse: one loop that does not quite close, plus a lighter second loop. */
export function ellipse(g: G, cx: number, cy: number, rx: number, ry: number, seed: number, o: StrokeOpts = {}): void {
  const r = rng(seed);
  const passes = o.passes ?? 2;
  const width = o.width ?? 1.5;
  for (let p = 0; p < passes; p++) {
    const start = r() * Math.PI * 2;
    const sweep = Math.PI * 2 + 0.25 + r() * 0.35;
    const n = Math.max(10, Math.ceil((rx + ry) * 0.9));
    const pts: Phaser.Math.Vector2[] = [];
    const k1 = j(r, 0.08), k2 = j(r, 0.08);
    for (let i = 0; i <= n; i++) {
      const a = start + (sweep * i) / n;
      const wob = 1 + Math.sin(a * 2 + k1 * 20) * k2;
      pts.push(new Phaser.Math.Vector2(cx + Math.cos(a) * rx * wob, cy + Math.sin(a) * ry * wob));
    }
    g.lineStyle(p === 0 ? width : width * 0.7, o.color ?? INK, (o.alpha ?? 1) * (p === 0 ? 1 : 0.55));
    g.strokePoints(pts, false);
  }
}

/** Jittered polygon fill (a marker blob). */
export function blob(g: G, pts: Pt[], seed: number, color: number, alpha = 1, amp = 1.5): void {
  const r = rng(seed);
  g.fillStyle(color, alpha).fillPoints(pts.map(([x, y]) => new Phaser.Math.Vector2(x + j(r, amp), y + j(r, amp))), true);
}

/**
 * Loose marker fill for a box: a flat blob slightly offset from where the outline will be,
 * plus a few darker streaks like a felt-tip that went over the same spot twice.
 */
export function markerFill(g: G, x: number, y: number, w: number, h: number, seed: number, color: number, alpha = 1): void {
  const r = rng(seed);
  const ox = 1.5 + r() * 2, oy = -1 + r() * 2.5;
  const inset = 1;
  blob(g, [[x + ox + inset, y + oy + inset], [x + w + ox - inset, y + oy + inset], [x + w + ox - inset, y + h + oy - inset], [x + ox + inset, y + h + oy - inset]], seed + 7, color, alpha, 1.8);
  const dark = Phaser.Display.Color.ValueToColor(color).darken(14).color;
  const step = Math.max(5, h / 6);
  for (let yy = y + 4 + r() * step; yy < y + h - 4; yy += step) {
    const slant = 2 + r() * 3;
    g.lineStyle(2.2 + r() * 2, dark, 0.22 * alpha);
    g.lineBetween(x + ox + 4, yy + slant, x + w + ox - 5, yy - slant + j(r, 1.5));
  }
}

/** Hatching inside a box (diagonal pencil strokes), clipped to the box by construction. */
export function hatch(g: G, x: number, y: number, w: number, h: number, seed: number, color: number, alpha: number, gap = 4, width = 1): void {
  const r = rng(seed);
  g.lineStyle(width, color, alpha);
  for (let t = gap * r(); t < w + h; t += gap) {
    // Line x + y = const, clipped to the rect.
    const x1 = x + Math.min(t, w), y1 = y + Math.max(0, t - w);
    const x2 = x + Math.max(0, t - h), y2 = y + Math.min(t, h);
    g.lineBetween(x1 + j(r, 0.4), y1, x2, y2 + j(r, 0.4));
  }
}

/** A strip of semi-transparent masking tape. */
export function tape(g: G, cx: number, cy: number, w: number, h: number, angle: number, seed: number, alpha = 0.6): void {
  const r = rng(seed);
  const c = Math.cos(angle), s = Math.sin(angle);
  const pts: Pt[] = [];
  // Ragged short ends.
  const corners: Pt[] = [[-w / 2, -h / 2], [w / 2, -h / 2], [w / 2 + j(r, 1.5), 0], [w / 2, h / 2], [-w / 2, h / 2], [-w / 2 + j(r, 1.5), 0]];
  for (const [px, py] of corners) pts.push([cx + px * c - py * s, cy + px * s + py * c]);
  blob(g, pts, seed, 0xe9dfc2, alpha, 0.5);
}
