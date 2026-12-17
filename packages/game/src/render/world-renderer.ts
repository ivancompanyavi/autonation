/** Draws the map: belts, machines and their ports, lines and cables, items. Reads the sim only. */
import Phaser from 'phaser';
import {
  BELT_TIERS,
  DX,
  DY,
  cycleTicks,
  describePorts,
  inputPerCycle,
  isLine,
  machineStatus,
  needsCompute,
  needsPower,
  sizeOf,
  type BeltEntity,
  type Entity,
  type Item,
  type MachineEntity,
} from '@autonation/sim';
import type { Controller } from '../controller';
import * as sk from './sketch';
import { BLUE_INK, INK, PAPER, PENCIL, RED_INK, seedOf } from './sketch';
import { CELL, COLORS, COMPUTE_COLOR, LABELS, LABEL_STYLE, LINE_OFFSET, POWER_COLOR, cablePort, isCablePort, itemPort } from './style';
import { drawPaper } from './paper';

/** Stall badge colours; power and jams have their own markers (bolt, blinking scribble). */
const STALL_BADGES: Record<string, number> = { starved: PENCIL, blocked: 0xe8890c, 'no-compute': COMPUTE_COLOR };
const ORANGE_MARKER = 0xf29a1f;
/** Highlighter yellow as it looks on cream paper. */
const HIGHLIGHTER = 0xfbe57c;

export class WorldRenderer {
  private readonly g: Phaser.GameObjects.Graphics;
  private readonly labels = new Map<number, Phaser.GameObjects.Text>();

  constructor(
    private readonly scene: Phaser.Scene,
    private readonly ctl: Controller,
  ) {
    const { width, height } = ctl.sim.state;
    drawPaper(scene, width * CELL, height * CELL);
    this.g = scene.add.graphics();
  }

  draw(): void {
    const sim = this.ctl.sim;
    this.g.clear();
    const entities = Object.values(sim.state.entities);
    const seen = new Set<number>();
    for (const e of entities) if (e.type === 'belt') this.drawBelt(e);
    for (const e of entities) if (e.type !== 'belt' && !isLine(e.type)) this.drawMachine(e as MachineEntity, seen);
    for (const e of entities) if (e.type === 'powerLine') this.drawLine(e);
    for (const e of entities) if (e.type === 'computeLine') this.drawLine(e);
    for (const e of entities)
      if (e.type !== 'belt' && !isLine(e.type))
        for (const p of describePorts(sim, e as MachineEntity)) if (isCablePort(p)) cablePort(this.g, p);
    for (const e of entities) if (e.type === 'belt' && e.item) this.drawBeltItem(e);
    for (const [id, t] of this.labels) if (!seen.has(id)) (t.destroy(), this.labels.delete(id));
  }

  /** A belt is a pencilled lane with a hand-drawn arrow running through it. */
  private drawBelt(b: BeltEntity): void {
    const g = this.g;
    const seed = seedOf(b.id, 11);
    const mx = b.x * CELL + CELL / 2;
    const my = b.y * CELL + CELL / 2;
    const fx = DX[b.dir], fy = DY[b.dir];
    const px = -fy, py = fx;
    const hw = CELL / 2, lane = 10;
    // Pale grey marker lane, then two pencil rails.
    const corners: sk.Pt[] = [
      [mx - fx * hw - px * lane, my - fy * hw - py * lane],
      [mx + fx * hw - px * lane, my + fy * hw - py * lane],
      [mx + fx * hw + px * lane, my + fy * hw + py * lane],
      [mx - fx * hw + px * lane, my - fy * hw + py * lane],
    ];
    sk.blob(g, corners, seed, 0xcfc8b8, 0.45, 1.2);
    for (const side of [-1, 1])
      sk.line(g, mx - fx * hw + px * lane * side, my - fy * hw + py * lane * side, mx + fx * hw + px * lane * side, my + fy * hw + py * lane * side, seed + side, {
        width: 1.1, color: PENCIL, alpha: 0.55, passes: 1, rough: 0.9,
      });
    // Arrow shaft and head.
    sk.line(g, mx - fx * hw * 0.8, my - fy * hw * 0.8, mx + fx * hw * 0.55, my + fy * hw * 0.55, seed + 5, { width: 1.3, color: INK, alpha: 0.42, passes: 1, rough: 0.8 });
    const tx = mx + fx * 7, ty = my + fy * 7, s = 5;
    sk.polyline(g, [[tx - fx * s + px * s, ty - fy * s + py * s], [tx, ty], [tx - fx * s - px * s, ty - fy * s - py * s]], seed + 9, {
      width: 1.7, color: INK, alpha: 0.6, passes: 1, rough: 0.6,
    });
  }

  private drawBeltItem(b: BeltEntity): void {
    const item = b.item!;
    const tpc = BELT_TIERS[b.tier]!.ticksPerCell;
    const p = Math.min(1, (b.progress + (b.progress < tpc ? this.ctl.alpha : 0)) / tpc);
    const x = b.x * CELL + CELL / 2 + DX[b.dir] * (p - 0.5) * CELL;
    const y = b.y * CELL + CELL / 2 + DY[b.dir] * (p - 0.5) * CELL;
    this.drawItem(item, x, y, CELL * 0.24);
  }

  /** Fake-green blocks are drawn exactly like good ones: that is the joke. */
  private drawItem(item: Item, x: number, y: number, r: number): void {
    const g = this.g;
    const seed = seedOf(item.id, 3);
    const box = (w: number, h: number): sk.Pt[] => [[x - w, y - h], [x + w, y - h], [x + w, y + h], [x - w, y + h]];
    switch (item.kind) {
      case 'coal': {
        const rr = sk.rng(seed);
        const pts: sk.Pt[] = [];
        for (let i = 0; i < 7; i++) {
          const a = (i / 7) * Math.PI * 2;
          const k = r * (0.75 + rr() * 0.35);
          pts.push([x + Math.cos(a) * k, y + Math.sin(a) * k]);
        }
        sk.blob(g, pts, seed, 0x2a2930, 1, 0.4);
        g.lineStyle(1.2, 0x8a8890, 0.8).lineBetween(x - r * 0.4, y - r * 0.3, x + r * 0.1, y - r * 0.5);
        break;
      }
      case 'data':
        sk.blob(g, box(r * 0.9, r * 0.9), seed, 0x6cb4ff, 1, 0.8);
        sk.rect(g, x - r * 0.9, y - r * 0.9, r * 1.8, r * 1.8, seed + 1, { width: 1.1, color: BLUE_INK, rough: 0.5, passes: 1 });
        g.fillStyle(BLUE_INK, 0.9).fillCircle(x - r * 0.3, y, 1).fillCircle(x + r * 0.3, y, 1);
        break;
      case 'code': {
        const looksBad = item.defective && !item.fakeGreen;
        sk.blob(g, box(r * 1.05, r * 0.8), seed, looksBad ? 0xff6f6f : 0x7ce39a, 1, 0.8);
        sk.rect(g, x - r * 1.05, y - r * 0.8, r * 2.1, r * 1.6, seed + 1, { width: 1.1, color: INK, rough: 0.5, passes: 1 });
        g.lineStyle(1, INK, 0.75);
        g.lineBetween(x - r * 0.6, y - r * 0.25, x + r * 0.4, y - r * 0.25);
        g.lineBetween(x - r * 0.35, y + r * 0.25, x + r * 0.6, y + r * 0.25);
        if (item.validated)
          sk.polyline(g, [[x + r * 0.3, y - r * 1.0], [x + r * 0.75, y - r * 0.5], [x + r * 1.6, y - r * 1.7]], seed + 4, { width: 2, color: 0x1f8a3c, rough: 0.4, passes: 1 });
        break;
      }
      case 'feature': {
        const pts: sk.Pt[] = [[x, y - r * 1.3], [x + r * 1.25, y + r], [x - r * 1.25, y + r]];
        sk.blob(g, pts, seed, 0xffcf33, 1, 0.6);
        sk.polyline(g, pts, seed + 2, { width: 1.2, color: INK, rough: 0.5, passes: 1 }, true);
        break;
      }
    }
  }

  private drawMachine(m: MachineEntity, seen: Set<number>): void {
    const g = this.g;
    const size = sizeOf(m.type);
    const x = m.x * CELL;
    const y = m.y * CELL;
    const w = size * CELL;
    const seed = seedOf(m.id, m.x, m.y);
    const speed = this.ctl.sim.machineSpeed(m.id);
    const color = COLORS[m.type] ?? 0xdddddd;
    const lit = speed > 0 || m.type === 'generator';
    const pad = size === 1 ? 2 : 3;

    // Sticky note: soft shadow, marker fill a little off the outline, sketched ink outline.
    g.fillStyle(0x5a4a30, 0.13).fillRect(x + pad + 2, y + pad + 3, w - pad * 2, w - pad * 2);
    g.fillStyle(PAPER, 1).fillRect(x + pad, y + pad, w - pad * 2, w - pad * 2);
    sk.markerFill(g, x + pad, y + pad, w - pad * 2, w - pad * 2, seed, color, lit ? 1 : 0.4);
    if (!lit) sk.hatch(g, x + pad + 2, y + pad + 2, w - pad * 2 - 4, w - pad * 2 - 4, seed + 1, PENCIL, 0.18, 5);
    sk.rect(g, x + pad, y + pad, w - pad * 2, w - pad * 2, seed + 2, { width: size === 1 ? 1.4 : 1.8, color: INK, rough: size === 1 ? 0.9 : 1.4 });
    if (size > 1) sk.tape(g, x + w / 2 + ((seed % 7) - 3), y + pad + 1, 22 + size * 4, 8, ((seed % 9) - 4) * 0.03, seed + 3, 0.7);

    // Item ports (belts) are drawn here; power and compute ports after the lines, with their cables.
    for (const p of describePorts(this.ctl.sim, m)) if (!isCablePort(p)) itemPort(this.g, p);

    // Doodled icon on the bigger notes.
    const hasIcon = size > 1;
    if (hasIcon) this.icon(m, x + w / 2, y + w * (size === 3 ? 0.3 : 0.38), size === 3 ? 13 : 10, seed + 20);

    // Cycle progress bar: pencil box, green marker fill.
    if (m.running) {
      const frac = Math.min(1, m.progress / Math.max(1, cycleTicks(m, this.ctl.sim.state)));
      const bx = x + pad + 3, by = y + w - pad - 6, bw = w - pad * 2 - 6, bh = size === 1 ? 3 : 4;
      if (frac > 0) sk.blob(g, [[bx, by], [bx + bw * frac, by], [bx + bw * frac, by + bh], [bx, by + bh]], seed + 30, 0x2fb45a, 0.85, 0.4);
      sk.rect(g, bx, by, bw, bh, seed + 31, { width: 0.9, color: INK, alpha: 0.7, rough: 0.4, passes: 1 });
    }

    // Shortfall: orange marker ring when slowed, red when stopped.
    const needs = needsPower(m.type) || needsCompute(m.type);
    if (needs && speed < 1) {
      sk.rect(g, x + 1, y + 1, w - 2, w - 2, seed + 40, { width: 2.6, color: speed === 0 ? RED_INK : ORANGE_MARKER, alpha: 0.8, rough: 1.6, passes: 1 });
    }

    // Power badge: red bolt = no power, yellow bolt = running below 100% power.
    if (needsPower(m.type)) {
      const ratio = this.ctl.sim.networkOf(m.id, 'powerLine')?.ratio ?? 0;
      if (ratio < 1) {
        const k = size === 1 ? 0.7 : 1;
        this.powerBadge(x + w - 8 * k + (size === 1 ? 2 : 0), y + 8 * k - (size === 1 ? 2 : 0), k, ratio === 0 ? RED_INK : POWER_COLOR, ratio === 0, seed + 50);
      }
    }

    // Stall badge (bottom-left): why a machine has stopped, once the sim says it is worth flagging.
    const status = machineStatus(this.ctl.sim, m.id);
    if (status?.alert && STALL_BADGES[status.state]) {
      const k = size === 1 ? 0.7 : 1;
      this.stallBadge(x + 9 * k - (size === 1 ? 2 : 0), y + w - 9 * k + (size === 1 ? 2 : 0), k, status.state, seed + 60);
    }

    if (m.jammed) {
      const blink = Math.floor(this.scene.time.now / 300) % 2 === 0;
      sk.rect(g, x - 1, y - 1, w + 2, w + 2, seed + 70, { width: 3, color: RED_INK, alpha: blink ? 0.95 : 0.3, rough: 2.2 });
    }

    let text = LABELS[m.type] ?? m.type;
    if (m.model) text += `\n${m.model}`;
    if (m.type === 'assembler') text += `\n${m.input.length}/${inputPerCycle(m)}${m.jammed ? '\nJAMMED!' : ''}`;
    let label = this.labels.get(m.id);
    if (!label) {
      const fs = size === 1 ? 13 : size === 2 ? 17 : 21;
      label = this.scene.add
        .text(0, 0, '', { ...LABEL_STYLE, fontSize: `${fs}px` })
        .setOrigin(0.5)
        .setLineSpacing(size === 1 ? -7 : -5)
        .setDepth(5)
        .setResolution(5)
        .setAngle(((seed % 5) - 2) * 0.8);
      this.labels.set(m.id, label);
    }
    label.setColor(m.jammed ? '#c62828' : '#2b2a35');
    label.setPosition(x + w / 2, hasIcon ? y + w * (size === 3 ? 0.68 : 0.73) - (m.running ? 2 : 0) : y + w / 2 - (m.running ? 1 : 0));
    if (label.text !== text) label.setText(text);
    seen.add(m.id);
  }

  /** Little doodles that say what a building is. */
  private icon(m: MachineEntity, cx: number, cy: number, s: number, seed: number): void {
    const g = this.g;
    const o = { width: 1.6, color: INK, rough: 0.7 };
    switch (m.type) {
      case 'coalMine': // pickaxe over a pile of lumps
        sk.line(g, cx - s * 0.9, cy + s * 0.7, cx + s * 0.5, cy - s * 0.7, seed, { ...o, color: 0x8a5a2b, width: 2.2 });
        sk.polyline(g, [[cx - s * 0.3, cy - s * 1.1], [cx + s * 0.5, cy - s * 0.75], [cx + s * 1.0, cy - s * 0.0]], seed + 1, o);
        for (const [dx, dy] of [[0.5, 0.75], [0.9, 0.55], [0.75, 0.95]] as const)
          this.g.fillStyle(0x2a2930).fillCircle(cx + dx * s, cy + dy * s, s * 0.22);
        break;
      case 'generator': {
        // A flame: inked outline, orange marker inside while it burns.
        const fl = m.burn > 0 ? 1 + Math.sin(this.scene.time.now / 90 + seed) * 0.08 : 1;
        const pts: sk.Pt[] = [
          [cx, cy - s * 1.2 * fl], [cx + s * 0.55, cy - s * 0.3], [cx + s * 0.8, cy + s * 0.4], [cx + s * 0.4, cy + s * 0.9],
          [cx - s * 0.4, cy + s * 0.9], [cx - s * 0.8, cy + s * 0.4], [cx - s * 0.5, cy - s * 0.2], [cx - s * 0.2, cy - s * 0.6],
        ];
        if (m.burn > 0) {
          sk.blob(g, pts, seed, 0xe8401c, 0.95, 1);
          sk.blob(g, [[cx, cy - s * 0.3 * fl], [cx + s * 0.35, cy + s * 0.5], [cx - s * 0.35, cy + s * 0.5]], seed + 1, 0xffd23a, 0.95, 0.6);
        }
        sk.polyline(g, pts, seed + 2, o, true);
        break;
      }
      case 'dataMine': // database cylinder
        sk.ellipse(g, cx, cy - s * 0.6, s * 0.8, s * 0.3, seed, { ...o, passes: 1 });
        sk.line(g, cx - s * 0.8, cy - s * 0.6, cx - s * 0.8, cy + s * 0.7, seed + 1, o);
        sk.line(g, cx + s * 0.8, cy - s * 0.6, cx + s * 0.8, cy + s * 0.7, seed + 2, o);
        g.lineStyle(1.5, INK).beginPath().arc(cx, cy + s * 0.7, s * 0.8, 0, Math.PI, false).strokePath();
        g.lineStyle(1.1, INK, 0.6).beginPath().arc(cx, cy + s * 0.05, s * 0.8, 0.1, Math.PI - 0.1, false).strokePath();
        break;
      case 'server': // a rack with blinking lights
        for (let i = 0; i < 3; i++) {
          const ry = cy - s * 0.95 + i * s * 0.65;
          sk.rect(g, cx - s * 0.9, ry, s * 1.8, s * 0.55, seed + i * 5, { ...o, width: 1.3, passes: 1 });
          const on = Math.floor(this.scene.time.now / 250 + i * 1.7 + seed) % 3 !== 0 && this.ctl.sim.machineSpeed(m.id) > 0;
          g.fillStyle(on ? 0x2fb45a : 0x8c8a85).fillCircle(cx + s * 0.6, ry + s * 0.27, 1.6);
          g.lineStyle(1, INK, 0.6).lineBetween(cx - s * 0.65, ry + s * 0.27, cx + s * 0.2, ry + s * 0.27);
        }
        break;
      case 'assembler': { // a gear
        g.lineStyle(1.6, INK);
        for (let i = 0; i < 8; i++) {
          const a = (i / 8) * Math.PI * 2 + 0.2;
          sk.line(g, cx + Math.cos(a) * s * 0.7, cy + Math.sin(a) * s * 0.7, cx + Math.cos(a) * s * 1.05, cy + Math.sin(a) * s * 1.05, seed + i, { ...o, width: 2.6, passes: 1 });
        }
        sk.ellipse(g, cx, cy, s * 0.72, s * 0.72, seed + 10, o);
        sk.ellipse(g, cx, cy, s * 0.25, s * 0.25, seed + 11, { ...o, passes: 1 });
        break;
      }
      case 'shipIt': { // a little rocket
        const body: sk.Pt[] = [[cx, cy - s * 1.2], [cx + s * 0.45, cy - s * 0.4], [cx + s * 0.45, cy + s * 0.5], [cx - s * 0.45, cy + s * 0.5], [cx - s * 0.45, cy - s * 0.4]];
        sk.blob(g, body, seed, PAPER, 1, 0.5);
        sk.polyline(g, body, seed + 1, o, true);
        sk.polyline(g, [[cx - s * 0.45, cy + s * 0.1], [cx - s * 0.85, cy + s * 0.7], [cx - s * 0.45, cy + s * 0.5]], seed + 2, o);
        sk.polyline(g, [[cx + s * 0.45, cy + s * 0.1], [cx + s * 0.85, cy + s * 0.7], [cx + s * 0.45, cy + s * 0.5]], seed + 3, o);
        sk.ellipse(g, cx, cy - s * 0.3, s * 0.18, s * 0.18, seed + 4, { ...o, passes: 1, color: BLUE_INK });
        sk.blob(g, [[cx - s * 0.3, cy + s * 0.6], [cx + s * 0.3, cy + s * 0.6], [cx, cy + s * 1.2]], seed + 5, 0xff7a1a, 0.85, 0.6);
        break;
      }
    }
  }

  private powerBadge(cx: number, cy: number, k: number, color: number, blink: boolean, seed: number): void {
    const g = this.g;
    const alpha = blink && Math.floor(this.scene.time.now / 400) % 2 === 1 ? 0.35 : 1;
    g.fillStyle(PAPER, 0.95 * alpha).fillCircle(cx, cy, 7.5 * k);
    sk.ellipse(g, cx, cy, 7.5 * k, 7.5 * k, seed, { width: 1.3, color: INK, alpha, passes: 1 });
    const pts = ([[6, 0], [1, 8], [5, 8], [4, 14], [9, 5], [5, 5], [7, 0]] as const).map(([px, py]) => [cx + (px - 5) * k, cy + (py - 7) * k] as sk.Pt);
    sk.blob(g, pts, seed + 1, color, alpha, 0.3);
    sk.polyline(g, pts, seed + 2, { width: 0.9, color: INK, alpha, rough: 0.3, passes: 1 }, true);
  }

  /** A circled doodle: '…' waiting for input, '■' output blocked, '!' no compute. */
  private stallBadge(cx: number, cy: number, k: number, state: string, seed: number): void {
    const g = this.g;
    const color = STALL_BADGES[state]!;
    g.fillStyle(PAPER, 0.95).fillCircle(cx, cy, 7.5 * k);
    sk.ellipse(g, cx, cy, 7.5 * k, 7.5 * k, seed, { width: 1.6, color, passes: 1 });
    g.fillStyle(color, 1);
    if (state === 'starved') for (const dx of [-3, 0, 3]) g.fillCircle(cx + dx * k, cy + 1, 1.3 * k);
    else if (state === 'blocked') sk.blob(g, [[cx - 3 * k, cy - 3 * k], [cx + 3 * k, cy - 3 * k], [cx + 3 * k, cy + 3 * k], [cx - 3 * k, cy + 3 * k]], seed + 1, color, 1, 0.6);
    else {
      sk.line(g, cx, cy - 4.5 * k, cx, cy + 1 * k, seed + 2, { width: 2, color, rough: 0.4, passes: 1 });
      g.fillCircle(cx, cy + 3.3 * k, 1.2 * k);
    }
  }

  /** Power lines are yellow highlighter strokes; compute lines are blue ballpoint. */
  private drawLine(e: Entity): void {
    const sim = this.ctl.sim;
    const type = e.type as 'powerLine' | 'computeLine';
    const power = type === 'powerLine';
    const off = LINE_OFFSET[type];
    const cx = e.x * CELL + CELL / 2 + off;
    const cy = e.y * CELL + CELL / 2 + off;
    const g = this.g;
    let links = 0, mask = 0;
    for (let d = 0; d < 4; d++) {
      const n = sim.entityAt(e.x + DX[d]!, e.y + DY[d]!, type);
      if (n) (links++, (mask |= 1 << d));
      // Each link is drawn once, from the lower id, as one stroke from node to node.
      if (!n || n.id < e.id) continue;
      const nx = cx + DX[d]! * CELL, ny = cy + DY[d]! * CELL;
      const seed = seedOf(e.id, n.id);
      if (power) sk.line(g, cx, cy, nx, ny, seed, { width: 8, color: HIGHLIGHTER, passes: 1, rough: 0.5 }); // opaque, so joints don't show seams
      else sk.line(g, cx, cy, nx, ny, seed, { width: 1.5, color: COMPUTE_COLOR, rough: 0.9 });
    }
    const seed = seedOf(e.id, 99);
    // Straight runs get a small tick per cell; ends, corners and junctions get a circled node.
    const straight = links === 2 && (mask === 0b0101 || mask === 0b1010);
    if (power) {
      if (straight) g.fillStyle(0xb38f00, 0.55).fillCircle(cx, cy, 1.4);
      else {
        g.fillStyle(HIGHLIGHTER, 1).fillCircle(cx, cy, 4.6);
        sk.ellipse(g, cx, cy, 2.6, 2.6, seed, { width: 1.1, color: 0x8a6a00, passes: 1 });
      }
    } else g.fillStyle(COMPUTE_COLOR, 1).fillCircle(cx, cy, straight ? 1.3 : 2.2);
  }
}
