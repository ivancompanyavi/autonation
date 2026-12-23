/**
 * "Characters" look: every building is a sticky note with a doodled face whose mood mirrors what the
 * sim reports, plus a marker prop (hat) that says what its job is. The 1x1 agents are chibi people.
 * Pure drawing: the mood is decided by the caller from sim views; nothing here knows game rules.
 */
import Phaser from 'phaser';
import * as sk from './sketch';
import { BLUE_INK, INK, PAPER, PENCIL, RED_INK } from './sketch';

type G = Phaser.GameObjects.Graphics;

/** work: content and busy; sleepy: starved or idle; sweat: blocked or short of power/compute; dizzy: jammed. */
export type Mood = 'work' | 'sleepy' | 'sweat' | 'dizzy';

const SKIN = 0xffe6c7;
const SWEAT = 0x7cc4ff;

/** A smooth (non-jittered) stroke through points: cheap, for small face details. */
function curve(g: G, pts: sk.Pt[], width: number, color = INK, alpha = 1): void {
  g.lineStyle(width, color, alpha);
  g.strokePoints(pts.map(([x, y]) => new Phaser.Math.Vector2(x, y)), false);
}

function arcPts(cx: number, cy: number, rx: number, ry: number, a0: number, a1: number, n = 8): sk.Pt[] {
  const pts: sk.Pt[] = [];
  for (let i = 0; i <= n; i++) {
    const a = a0 + ((a1 - a0) * i) / n;
    pts.push([cx + Math.cos(a) * rx, cy + Math.sin(a) * ry]);
  }
  return pts;
}

/** A floating "z z z", drifting up and fading on a loop. */
export function zzz(g: G, x: number, y: number, s: number, t: number, seed: number): void {
  const phase = ((t / 1400 + (seed % 100) / 100) % 1 + 1) % 1;
  for (let i = 0; i < 3; i++) {
    const k = s * (0.8 + i * 0.35);
    const zx = x + i * 3.2 * s, zy = y - i * 4 * s - phase * 3 * s;
    const a = Math.min(1, 1.2 - phase * 0.6) * (0.55 + i * 0.15);
    curve(g, [[zx, zy], [zx + 2.6 * k, zy], [zx, zy + 2.6 * k], [zx + 2.6 * k, zy + 2.6 * k]], Math.max(1, 1.1 * k), BLUE_INK, a);
  }
}

/** A falling sweat drop beside a face. */
function drop(g: G, x: number, y: number, s: number, t: number, seed: number): void {
  const fall = ((t / 900 + (seed % 7) / 7) % 1) * 3 * s;
  const yy = y + fall;
  const r = 1.6 * s;
  const pts: sk.Pt[] = [[x, yy - r * 2.2], [x + r, yy], [x + r * 0.7, yy + r * 0.8], [x, yy + r], [x - r * 0.7, yy + r * 0.8], [x - r, yy]];
  g.fillStyle(SWEAT, 0.95).fillPoints(pts.map(([px, py]) => new Phaser.Math.Vector2(px, py)), true);
  curve(g, [...pts, pts[0]!], 0.8, BLUE_INK, 0.9);
}

/** Spiral eye, turning. */
function spiral(g: G, cx: number, cy: number, r: number, t: number, dir: number): void {
  const pts: sk.Pt[] = [];
  const rot = (t / 160) * dir;
  for (let i = 0; i <= 18; i++) {
    const f = i / 18;
    const a = rot + f * Math.PI * 4 * dir;
    pts.push([cx + Math.cos(a) * r * f, cy + Math.sin(a) * r * f]);
  }
  curve(g, pts, Math.max(0.9, r * 0.28), INK);
}

export interface FaceOpts {
  /** Where the pupils look while working, -1..1 on each axis. */
  look?: sk.Pt;
  /** Smaller agents use dot eyes instead of googly ones. */
  dots?: boolean;
  /** Suppress the zzz (e.g. when the caller draws it elsewhere). */
  noZ?: boolean;
}

/** A doodled face centred on the eyes' midpoint. s=1 is sized for a 2x2 note. */
export function face(g: G, cx: number, cy: number, s: number, mood: Mood, seed: number, t: number, o: FaceOpts = {}): void {
  // Panic makes the whole face tremble.
  if (mood === 'sweat') (cx += Math.sin(t / 37 + seed) * 0.5 * s), (cy += Math.cos(t / 29 + seed) * 0.3 * s);
  const ex = 5.6 * s;
  const er = (o.dots ? 2.4 : 3.6) * s * (mood === 'sweat' ? 1.15 : 1);
  const pr = (o.dots ? 1.35 : 1.6) * s * (mood === 'sweat' ? 0.6 : 1);
  const lw = Math.max(1, 1.25 * s);
  const my = cy + 6.2 * s;
  const blink = ((t + (seed % 5000)) % 4200) < 140;
  const [lx, ly] = o.look ?? [0, 0];

  for (const side of [-1, 1]) {
    const x = cx + side * ex;
    if (mood === 'dizzy') {
      g.fillStyle(PAPER, 1).fillCircle(x, cy, er);
      spiral(g, x, cy, er * 0.95, t, side);
      continue;
    }
    if (mood === 'sleepy' || (blink && mood === 'work')) {
      // Closed eye: a drooping lid line.
      curve(g, arcPts(x, cy - er * 0.2, er * 0.9, er * 0.55, 0.15, Math.PI - 0.15, 6), lw);
      continue;
    }
    g.fillStyle(0xffffff, 1).fillCircle(x, cy, er);
    g.lineStyle(lw * 0.9, INK, 1).strokeCircle(x, cy, er);
    let px = lx * (er - pr - 0.4), py = ly * (er - pr - 0.4);
    if (mood === 'sweat') (px = Math.sin(t / 70 + side) * (er - pr) * 0.7), (py = 0);
    g.fillStyle(INK, 1).fillCircle(x + px, cy + py, pr);
    if (mood === 'sweat') {
      // Worried brows: raised on the inside.
      curve(g, [[x - side * er * 0.9, cy - er * 1.35], [x + side * er * 0.6, cy - er * 1.85]], lw);
    }
  }

  if (mood === 'work' && !o.dots) for (const side of [-1, 1]) g.fillStyle(0xff7f9a, 0.35).fillEllipse(cx + side * (ex + er * 0.9), my - 1.5 * s, 3.6 * s, 2.2 * s);
  switch (mood) {
    case 'work':
      curve(g, arcPts(cx, my - 2.2 * s, 3.4 * s, 2.4 * s, 0.35, Math.PI - 0.35, 7), lw * 1.1);
      break;
    case 'sleepy':
      g.lineStyle(lw * 0.9, INK, 1).strokeEllipse(cx, my - 0.6 * s, 2.2 * s, 2.6 * s);
      if (!o.noZ) zzz(g, cx + ex + 3 * s, cy - 4 * s, s, t, seed);
      break;
    case 'sweat': {
      const pts: sk.Pt[] = [];
      for (let i = 0; i <= 6; i++) pts.push([cx - 4 * s + (8 * s * i) / 6, my + (i % 2 ? -1 : 1) * 1 * s]);
      curve(g, pts, lw);
      drop(g, cx + ex + er + 2.2 * s, cy - 1 * s, s, t, seed);
      break;
    }
    case 'dizzy': {
      const pts: sk.Pt[] = [];
      for (let i = 0; i <= 8; i++) pts.push([cx - 4 * s + (8 * s * i) / 8, my + Math.sin(i * 1.3 + t / 120) * 1.2 * s]);
      curve(g, pts, lw, RED_INK);
      break;
    }
  }
}

/* ------------------------------------------------------------------ props */

/** Yellow hard hat with a head lamp (coal mine). */
export function hardHat(g: G, cx: number, by: number, s: number, seed: number, lampOn: boolean): void {
  const dome: sk.Pt[] = arcPts(cx, by, 12 * s, 9 * s, Math.PI, Math.PI * 2, 10);
  sk.blob(g, dome, seed, 0xf5c518, 1, 0.5);
  sk.polyline(g, dome, seed + 1, { width: 1.5, color: INK, rough: 0.5, passes: 1 });
  sk.line(g, cx - 15 * s, by, cx + 15 * s, by, seed + 2, { width: 2.2, color: INK, rough: 0.6, passes: 1 });
  sk.line(g, cx, by - 9 * s, cx, by - 2 * s, seed + 3, { width: 1, color: INK, alpha: 0.5, rough: 0.4, passes: 1 });
  g.fillStyle(lampOn ? 0xfff6a0 : 0xbdb8a8, 1).fillCircle(cx, by - 4.5 * s, 2.4 * s);
  g.lineStyle(1, INK, 1).strokeCircle(cx, by - 4.5 * s, 2.4 * s);
}

/** Pickaxe held at the side (coal mine). */
export function pickaxe(g: G, x: number, y: number, s: number, seed: number, swing: number): void {
  const a = -0.9 + swing * 0.35;
  const hx = x + Math.cos(a) * 14 * s, hy = y + Math.sin(a) * 14 * s;
  sk.line(g, x, y, hx, hy, seed, { width: 2.4 * s, color: 0x8a5a2b, rough: 0.4, passes: 1 });
  const px = -Math.sin(a), py = Math.cos(a);
  sk.polyline(g, [[hx - px * 7 * s + Math.cos(a) * 2 * s, hy - py * 7 * s + Math.sin(a) * 2 * s], [hx, hy], [hx + px * 7 * s + Math.cos(a) * 2 * s, hy + py * 7 * s + Math.sin(a) * 2 * s]], seed + 1, { width: 2.2 * s, color: 0x5d6068, rough: 0.4, passes: 1 });
}

/** Flame hair (generator): coloured and flickering while it burns, a cold grey outline when out. */
export function flameHair(g: G, cx: number, by: number, s: number, seed: number, burning: boolean, t: number): void {
  const fl = burning ? 1 + Math.sin(t / 90 + seed) * 0.12 : 0.75;
  const sw = burning ? Math.sin(t / 130 + seed) * 2 * s : 0;
  const pts: sk.Pt[] = [
    [cx - 12 * s, by], [cx - 11 * s + sw * 0.3, by - 7 * s * fl], [cx - 7 * s, by - 4 * s], [cx - 4 * s + sw, by - 14 * s * fl],
    [cx, by - 6 * s], [cx + 4 * s + sw, by - 17 * s * fl], [cx + 6 * s, by - 5 * s], [cx + 10 * s + sw * 0.5, by - 10 * s * fl], [cx + 12 * s, by],
  ];
  if (burning) {
    sk.blob(g, pts, seed, 0xe8401c, 0.95, 0.6);
    sk.blob(g, [[cx - 7 * s, by], [cx - 2 * s + sw * 0.5, by - 9 * s * fl], [cx + 2 * s, by - 3 * s], [cx + 5 * s + sw * 0.5, by - 8 * s * fl], [cx + 8 * s, by]], seed + 1, 0xffd23a, 0.95, 0.5);
  }
  sk.polyline(g, pts, seed + 2, { width: 1.5, color: burning ? INK : 0x8c8a85, rough: 0.5, passes: 1 });
}

/** Database-cylinder top hat (data mine). */
export function dbHat(g: G, cx: number, by: number, s: number, seed: number): void {
  const rx = 9 * s, ry = 3 * s, h = 10 * s, top = by - h;
  sk.blob(g, [[cx - rx, top], [cx + rx, top], [cx + rx, by], [cx - rx, by]], seed, 0xdff0ff, 1, 0.3);
  g.fillStyle(0xdff0ff, 1).fillEllipse(cx, by, rx * 2, ry * 2);
  g.fillStyle(0xbfe0ff, 1).fillEllipse(cx, top, rx * 2, ry * 2);
  g.lineStyle(1.4, BLUE_INK, 1).strokeEllipse(cx, top, rx * 2, ry * 2);
  curve(g, arcPts(cx, by, rx, ry, 0, Math.PI, 8), 1.4, BLUE_INK);
  curve(g, arcPts(cx, top + h / 2, rx, ry, 0.15, Math.PI - 0.15, 8), 1, BLUE_INK, 0.6);
  sk.line(g, cx - rx, top, cx - rx, by, seed + 1, { width: 1.4, color: BLUE_INK, rough: 0.3, passes: 1 });
  sk.line(g, cx + rx, top, cx + rx, by, seed + 2, { width: 1.4, color: BLUE_INK, rough: 0.3, passes: 1 });
}

/** Two antennae with blinking LEDs (server). */
export function antennae(g: G, cx: number, by: number, s: number, seed: number, on: boolean, t: number): void {
  for (const side of [-1, 1]) {
    const tx = cx + side * 9 * s, ty = by - 11 * s;
    sk.line(g, cx + side * 3 * s, by, tx, ty, seed + side, { width: 1.4, color: INK, rough: 0.5, passes: 1 });
    const lit = on && Math.floor(t / 260 + (side > 0 ? 1.7 : 0) + (seed % 3)) % 3 !== 0;
    g.fillStyle(lit ? 0x2fb45a : 0x8c8a85, 1).fillCircle(tx, ty, 2.6 * s);
    g.lineStyle(1, INK, 1).strokeCircle(tx, ty, 2.6 * s);
  }
  // A rack-unit visor across the forehead.
  sk.rect(g, cx - 11 * s, by, 22 * s, 4 * s, seed + 5, { width: 1.1, color: INK, rough: 0.4, passes: 1 });
  for (let i = 0; i < 3; i++) {
    const lit = on && Math.floor(t / 200 + i * 1.3 + seed) % 4 !== 0;
    g.fillStyle(lit ? 0x2fb45a : 0x8c8a85, 1).fillCircle(cx - 6 * s + i * 6 * s, by + 2 * s, 1.1 * s);
  }
}

/** Gear hat, turning while running (assembler). */
export function gearHat(g: G, cx: number, cy: number, s: number, seed: number, angle: number): void {
  const o = { width: 1.6, color: INK, rough: 0.5, passes: 1 };
  g.fillStyle(0xd8d4c8, 1).fillCircle(cx, cy, s * 0.75);
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2 + angle;
    sk.line(g, cx + Math.cos(a) * s * 0.7, cy + Math.sin(a) * s * 0.7, cx + Math.cos(a) * s * 1.05, cy + Math.sin(a) * s * 1.05, seed + i, { ...o, width: 3 });
  }
  sk.ellipse(g, cx, cy, s * 0.72, s * 0.72, seed + 10, o);
  g.fillStyle(PAPER, 1).fillCircle(cx, cy, s * 0.25);
  g.lineStyle(1.3, INK, 1).strokeCircle(cx, cy, s * 0.25);
}

/** Rocket hat (shipping dock), exhaust puffing while happy. */
export function rocketHat(g: G, cx: number, by: number, s: number, seed: number, firing: boolean, t: number): void {
  const top = by - 17 * s;
  const body: sk.Pt[] = [[cx, top], [cx + 4.5 * s, top + 6 * s], [cx + 4.5 * s, by - 3 * s], [cx - 4.5 * s, by - 3 * s], [cx - 4.5 * s, top + 6 * s]];
  for (const side of [-1, 1])
    sk.blob(g, [[cx + side * 4.5 * s, by - 9 * s], [cx + side * 8.5 * s, by - 1 * s], [cx + side * 4.5 * s, by - 3 * s]], seed + 3 + side, RED_INK, 1, 0.3);
  sk.blob(g, body, seed, PAPER, 1, 0.3);
  sk.polyline(g, body, seed + 1, { width: 1.4, color: INK, rough: 0.4, passes: 1 }, true);
  g.fillStyle(0x9fd4ff, 1).fillCircle(cx, top + 8 * s, 2 * s);
  g.lineStyle(1.1, BLUE_INK, 1).strokeCircle(cx, top + 8 * s, 2 * s);
  if (firing) {
    const f = 1 + Math.sin(t / 70 + seed) * 0.25;
    sk.blob(g, [[cx - 3 * s, by - 3 * s], [cx + 3 * s, by - 3 * s], [cx, by + 3 * s * f]], seed + 6, 0xff7a1a, 0.9, 0.3);
  }
}

/* ------------------------------------------------------------- 1x1 people */

/** A chibi head: skin circle, ink outline. Returns nothing; caller adds hair and face. */
function head(g: G, cx: number, cy: number, r: number, seed: number): void {
  g.fillStyle(SKIN, 1).fillCircle(cx, cy, r);
  sk.ellipse(g, cx, cy, r, r, seed, { width: 1.2, color: INK, passes: 1 });
}

/** Shoulders in a darker shade of the note colour. */
function shoulders(g: G, cx: number, top: number, bottom: number, half: number, color: number, seed: number): void {
  const dark = Phaser.Display.Color.ValueToColor(color).darken(22).color;
  const pts: sk.Pt[] = [[cx - half, bottom], [cx - half + 2, top + 3], [cx - half + 5, top], [cx + half - 5, top], [cx + half - 2, top + 3], [cx + half, bottom]];
  sk.blob(g, pts, seed, dark, 1, 0.3);
  sk.polyline(g, pts.slice(0, 6), seed + 1, { width: 1.1, color: INK, rough: 0.3, passes: 1 });
}

/** Coder agent: headphones, a laptop with the model number as its sticker. Returns where the badge text goes. */
export function coder(g: G, x: number, y: number, size: number, color: number, mood: Mood, seed: number, t: number): sk.Pt {
  const cx = x + size / 2;
  const hy = y + size * 0.35, r = size * 0.26;
  shoulders(g, cx, y + size * 0.56, y + size - 4, size * 0.34, color, seed);
  head(g, cx, hy, r, seed + 2);
  // Messy fringe.
  curve(g, [[cx - r * 0.8, hy - r * 0.55], [cx - r * 0.3, hy - r * 0.9], [cx, hy - r * 0.6], [cx + r * 0.4, hy - r * 0.95], [cx + r * 0.8, hy - r * 0.5]], 1.3);
  // Headphones: band and ear cups.
  curve(g, arcPts(cx, hy, r + 1.6, r + 1.6, Math.PI * 1.08, Math.PI * 1.92, 8), 2, 0x3a3a48);
  for (const side of [-1, 1]) g.fillStyle(0x3a3a48, 1).fillRoundedRect(cx + side * (r + 0.6) - 1.8, hy - 2, 3.6, 5.5, 1.2);
  const look: sk.Pt = [Math.sin(t / 600 + seed) * 0.3, 0.9];
  face(g, cx, hy + 0.8, 0.52, mood, seed, t, { dots: true, look, noZ: true });
  if (mood === 'sleepy') zzz(g, cx + r + 1, hy - r, 0.45, t, seed);
  // Laptop (lid towards us), typing jiggle while working.
  const jig = mood === 'work' ? (Math.floor(t / 110 + seed) % 2) * 0.6 : 0;
  const lx = cx - size * 0.3, ly = y + size * 0.55 + jig, lw = size * 0.6, lh = size * 0.22;
  sk.blob(g, [[lx, ly], [lx + lw, ly], [lx + lw, ly + lh], [lx, ly + lh]], seed + 4, 0xc9ccd6, 1, 0.2);
  sk.rect(g, lx, ly, lw, lh, seed + 5, { width: 1.1, color: INK, rough: 0.3, passes: 1 });
  sk.line(g, lx - 2, ly + lh + 0.5, lx + lw + 2, ly + lh + 0.5, seed + 6, { width: 1.6, color: INK, rough: 0.3, passes: 1 });
  return [cx, ly + lh / 2];
}

/** Reviewer agent: round glasses, a red pen, a name badge with the model number. Returns the badge centre. */
export function reviewer(g: G, x: number, y: number, size: number, color: number, mood: Mood, seed: number, t: number): sk.Pt {
  const cx = x + size / 2;
  const hy = y + size * 0.35, r = size * 0.26;
  shoulders(g, cx, y + size * 0.56, y + size - 4, size * 0.34, color, seed);
  head(g, cx, hy, r, seed + 2);
  // Neat hair with a bun.
  g.fillStyle(0x5b3a24, 1).fillCircle(cx, hy - r - 1.2, 2.4);
  curve(g, arcPts(cx, hy, r, r, Math.PI * 1.1, Math.PI * 1.9, 7), 2.2, 0x5b3a24);
  // Reading: pupils scan left and right.
  const look: sk.Pt = [Math.sin(t / 350 + seed), 0.4];
  face(g, cx, hy + 0.8, 0.52, mood, seed, t, { dots: true, look, noZ: true });
  if (mood === 'sleepy') zzz(g, cx + r + 1, hy - r, 0.45, t, seed);
  // Glasses over the eyes.
  const ex = 5.6 * 0.52;
  for (const side of [-1, 1]) g.lineStyle(0.8, INK, 1).strokeCircle(cx + side * ex, hy + 0.8, 2.5);
  curve(g, [[cx - ex + 2.5, hy + 0.3], [cx + ex - 2.5, hy + 0.3]], 0.9);
  // Name badge.
  const bw = size * 0.5, bh = size * 0.22, bx = cx - bw / 2 - 1, by = y + size * 0.57;
  sk.blob(g, [[bx, by], [bx + bw, by], [bx + bw, by + bh], [bx, by + bh]], seed + 4, 0xffffff, 1, 0.2);
  sk.rect(g, bx, by, bw, bh, seed + 5, { width: 1, color: INK, rough: 0.3, passes: 1 });
  g.fillStyle(RED_INK, 1).fillRect(bx, by, bw, 1.6);
  // Red pen, tapping while reviewing.
  const tap = mood === 'work' ? Math.sin(t / 120 + seed) * 1.2 : 0;
  const px = cx + size * 0.27, py = y + size * 0.78;
  sk.line(g, px, py, px + 2.5, py - 9 + tap, seed + 7, { width: 2.4, color: RED_INK, rough: 0.2, passes: 1 });
  g.fillStyle(INK, 1).fillCircle(px + 2.5, py - 9 + tap, 1.1);
  return [bx + bw / 2, by + bh / 2 + 0.5];
}

/** Trash: a bin with its lid flipping open, eyes peeking from inside. */
export function trashCan(g: G, x: number, y: number, size: number, mood: Mood, seed: number, t: number): void {
  const cx = x + size / 2;
  const top = y + size * 0.34, bot = y + size - 3, hw = size * 0.34;
  const body: sk.Pt[] = [[cx - hw, top], [cx + hw, top], [cx + hw * 0.8, bot], [cx - hw * 0.8, bot]];
  sk.blob(g, body, seed, 0xa7a59f, 1, 0.3);
  sk.polyline(g, body, seed + 1, { width: 1.2, color: INK, rough: 0.4, passes: 1 }, true);
  for (const dx of [-0.45, 0.45]) curve(g, [[cx + dx * hw, top + 12], [cx + dx * hw * 0.85, bot - 2]], 0.9, INK, 0.5);
  g.fillStyle(0x2b2a35, 1).fillEllipse(cx, top, hw * 2, 3.5);
  g.fillStyle(0xd6d3cc, 1).fillEllipse(cx, top + 7, hw * 1.5, 7);
  face(g, cx, top + 6, 0.4, mood, seed, t, { dots: true, look: [Math.sin(t / 800 + seed), 0], noZ: true });
  const lift = mood === 'work' ? 2 + Math.max(0, Math.sin(t / 500 + seed)) * 2 : 1;
  const a = -0.35;
  const lx = cx - hw - 1, ly = top - lift;
  const ex = lx + Math.cos(a) * (hw * 2 + 3), ey = ly + Math.sin(a) * (hw * 2 + 3);
  sk.line(g, lx, ly, ex, ey, seed + 3, { width: 2.4, color: INK, rough: 0.3, passes: 1 });
  const mx = (lx + ex) / 2, my2 = (ly + ey) / 2;
  curve(g, [[mx - 2, my2 - 1], [mx - 1.5, my2 - 3.5], [mx + 1.5, my2 - 4], [mx + 2, my2 - 1.5]], 1.2);
  if (mood === 'sleepy') zzz(g, cx + hw - 1, top - 8, 0.45, t, seed);
}

// ------------------------------------------------------------------ humans (Design doc: "From humans to AI")

const HAIR = [0x3b2a1e, 0x7a4a24, 0xd9a441, 0x1e1e26, 0xa33b2a, 0x8a8a8a];
const MUG = 0xf4f1ea;
const COFFEE = 0x6b4226;

/** A mug, with steam while full. */
export function mug(g: G, x: number, y: number, s: number, seed: number, full: boolean, t: number): void {
  const w = 5 * s, h = 5.5 * s;
  sk.blob(g, [[x, y], [x + w, y], [x + w, y + h], [x, y + h]], seed, MUG, 1, 0.2);
  sk.rect(g, x, y, w, h, seed + 1, { width: 0.9, color: INK, rough: 0.3, passes: 1 });
  curve(g, arcPts(x + w, y + h / 2, 1.8 * s, 1.6 * s, -Math.PI / 2, Math.PI / 2, 5), 0.9);
  if (full) {
    g.fillStyle(COFFEE, 1).fillRect(x + 0.6, y + 0.6, w - 1.2, 1.4 * s);
    const k = Math.sin(t / 300 + seed);
    curve(g, [[x + w * 0.3, y - 1], [x + w * 0.3 + k, y - 3 * s], [x + w * 0.3 - k, y - 5 * s]], 0.8, PENCIL, 0.7);
  }
}

/**
 * A person at a desk: hair by seed, a keyboard, a mug that empties when they run out of coffee.
 * `extra` adds what their job holds: a Copilot sparkle, or a senior's glasses and red pen.
 */
export function human(
  g: G,
  x: number,
  y: number,
  size: number,
  color: number,
  mood: Mood,
  seed: number,
  t: number,
  o: { coffee: boolean; extra?: 'copilot' | 'senior' | 'label' },
): void {
  const cx = x + size / 2;
  const hy = y + size * 0.36, r = size * 0.25;
  shoulders(g, cx, y + size * 0.57, y + size - 4, size * 0.34, color, seed);
  head(g, cx, hy, r, seed + 2);
  const hair = o.extra === 'senior' ? 0xb8b8b8 : HAIR[seed % HAIR.length]!;
  curve(g, arcPts(cx, hy, r, r, Math.PI * 1.05, Math.PI * 1.95, 8), 2.6, hair);
  const look: sk.Pt = [Math.sin(t / 700 + seed) * 0.4, 0.8];
  face(g, cx, hy + 0.8, 0.5, mood, seed, t, { dots: true, look, noZ: true });
  if (mood === 'sleepy') zzz(g, cx + r + 1, hy - r, 0.45, t, seed);
  if (o.extra === 'senior') {
    const ex = 5.6 * 0.5;
    for (const side of [-1, 1]) g.lineStyle(0.8, INK, 1).strokeCircle(cx + side * ex, hy + 0.8, 2.4);
    const tap = mood === 'work' ? Math.sin(t / 140 + seed) * 1.2 : 0;
    const px = cx + size * 0.26, py = y + size * 0.8;
    sk.line(g, px, py, px + 2.5, py - 8 + tap, seed + 7, { width: 2.2, color: RED_INK, rough: 0.2, passes: 1 });
  } else if (o.extra === 'label') {
    // Two answers side by side, A and B; a pencil tick hops between them.
    for (const [i, c] of [[0, 0x9fd4ff], [1, 0xff9fc8]] as const) {
      const bx = cx - size * 0.3 + i * size * 0.32, by = y + size * 0.66;
      sk.blob(g, [[bx, by], [bx + size * 0.26, by], [bx + size * 0.26, by + size * 0.16], [bx, by + size * 0.16]], seed + 20 + i, c, 1, 0.2);
      sk.rect(g, bx, by, size * 0.26, size * 0.16, seed + 22 + i, { width: 0.8, color: INK, rough: 0.3, passes: 1 });
    }
    const pick = mood === 'work' ? Math.floor(t / 700 + seed) % 2 : 0;
    const tx = cx - size * 0.2 + pick * size * 0.32, ty = y + size * 0.64;
    curve(g, [[tx, ty], [tx + 1.5, ty + 2], [tx + 4.5, ty - 2.5]], 1.3, 0x2fb45a);
  } else {
    // Keyboard, with a typing jiggle while working.
    const jig = mood === 'work' ? (Math.floor(t / 160 + seed) % 2) * 0.5 : 0;
    const kx = cx - size * 0.24, ky = y + size * 0.7 + jig;
    sk.rect(g, kx, ky, size * 0.36, size * 0.1, seed + 5, { width: 1, color: INK, rough: 0.3, passes: 1 });
  }
  mug(g, x + size * 0.68, y + size * 0.64, size / 28, seed + 9, o.coffee, t);
  if (o.extra === 'copilot') {
    // A little AI sparkle whispering in their ear.
    const sx = cx - r - 3, sy = hy - r + Math.sin(t / 250 + seed) * 1.2;
    const k = 2.6;
    curve(g, [[sx, sy - k], [sx, sy + k]], 1.2, BLUE_INK);
    curve(g, [[sx - k, sy], [sx + k, sy]], 1.2, BLUE_INK);
  }
}

/** A tiny human head peeking beside an agent: their approver, holding an APPROVED stamp. */
export function approver(g: G, x: number, y: number, size: number, seed: number, t: number, seated: boolean): void {
  const hx = x + size * 0.14, hy = y + size * 0.2, r = size * 0.13;
  g.fillStyle(seated ? SKIN : 0xe0e0e0, 1).fillCircle(hx, hy, r);
  sk.ellipse(g, hx, hy, r, r, seed, { width: 0.9, color: INK, passes: 1 });
  curve(g, arcPts(hx, hy, r, r, Math.PI * 1.05, Math.PI * 1.95, 6), 1.6, HAIR[seed % HAIR.length]!);
  const bob = Math.abs(Math.sin(t / 260 + seed)) * 1.5;
  g.fillStyle(0x2fb45a, 1).fillRect(hx - 2, hy + r + 1 - bob, 4, 2.2);
}

/** University: a graduation cap. */
export function gradCap(g: G, cx: number, by: number, s: number, seed: number): void {
  const top: sk.Pt[] = [[cx - 12 * s, by - 4 * s], [cx, by - 9 * s], [cx + 12 * s, by - 4 * s], [cx, by + 1 * s]];
  sk.blob(g, top, seed, INK, 1, 0.3);
  sk.polyline(g, top, seed + 1, { width: 1, color: INK, rough: 0.3, passes: 1 }, true);
  curve(g, [[cx + 9 * s, by - 4 * s], [cx + 10 * s, by + 2 * s], [cx + 11 * s, by + 5 * s]], 1.2, 0xe0a800);
}

/** Product owner: a hat of sticky user stories. */
export function storyHat(g: G, cx: number, by: number, s: number, seed: number): void {
  const colors = [0xfff07a, 0x9fd4ff, 0xff9fc8];
  for (let i = 0; i < 3; i++) {
    const x = cx - 10 * s + i * 7 * s, y = by - 8 * s + (i % 2) * 2 * s;
    sk.blob(g, [[x, y], [x + 6 * s, y], [x + 6 * s, y + 6 * s], [x, y + 6 * s]], seed + i, colors[i]!, 1, 0.3);
    sk.rect(g, x, y, 6 * s, 6 * s, seed + 10 + i, { width: 0.8, color: INK, rough: 0.3, passes: 1 });
  }
}

/** Hackathon: a slice of pizza worn as a hat. */
export function pizzaHat(g: G, cx: number, by: number, s: number, seed: number): void {
  const pts: sk.Pt[] = [[cx - 9 * s, by - 9 * s], [cx + 9 * s, by - 9 * s], [cx, by + 1 * s]];
  sk.blob(g, pts, seed, 0xffd27a, 1, 0.3);
  sk.polyline(g, pts, seed + 1, { width: 1, color: INK, rough: 0.3, passes: 1 }, true);
  for (const [px, py] of [[-3, -6], [3, -6], [0, -3]] as const) g.fillStyle(RED_INK, 1).fillCircle(cx + px * s, by + py * s, 1.4 * s);
}

/** Bugs: little green beetles crawling in the top-right corner; `fill` 0..1 is how many. */
export function bugs(g: G, x: number, y: number, size: number, seed: number, fill: number, t: number): void {
  const n = Math.max(1, Math.min(4, Math.ceil(fill * 4)));
  for (let i = 0; i < n; i++) {
    const bx = x + size * (0.72 + (i % 2) * 0.14) + Math.sin(t / 400 + seed + i) * 0.8;
    const by = y + size * (0.12 + Math.floor(i / 2) * 0.14);
    g.fillStyle(0x2f8f3a, 1).fillEllipse(bx, by, 4, 5);
    g.lineStyle(0.6, INK, 1).strokeEllipse(bx, by, 4, 5);
    curve(g, [[bx - 2.5, by - 1], [bx + 2.5, by + 1]], 0.5);
    curve(g, [[bx + 2.5, by - 1], [bx - 2.5, by + 1]], 0.5);
  }
}
