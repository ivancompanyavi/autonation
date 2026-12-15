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
  type Dir,
  type Entity,
  type Item,
  type MachineEntity,
} from '@autonation/sim';
import type { Controller } from '../controller';
import { CELL, COLORS, COMPUTE_COLOR, LABELS, LINE_OFFSET, POWER_COLOR, cablePort, isCablePort, itemPort } from './style';

/** Stall badge colours; power and jams have their own markers (bolt, blinking outline). */
const STALL_BADGES: Record<string, number> = { starved: 0x9aa3b2, blocked: 0xf6b04d, 'no-compute': COMPUTE_COLOR };

export class WorldRenderer {
  private readonly g: Phaser.GameObjects.Graphics;
  private readonly labels = new Map<number, Phaser.GameObjects.Text>();

  constructor(
    private readonly scene: Phaser.Scene,
    private readonly ctl: Controller,
  ) {
    this.g = scene.add.graphics();
  }

  draw(): void {
    const sim = this.ctl.sim;
    const g = this.g;
    g.clear();
    const { width, height } = sim.state;

    // Grid
    g.fillStyle(0x15181d).fillRect(0, 0, width * CELL, height * CELL);
    g.lineStyle(1, 0x1f232a, 1);
    for (let x = 0; x <= width; x++) g.lineBetween(x * CELL, 0, x * CELL, height * CELL);
    for (let y = 0; y <= height; y++) g.lineBetween(0, y * CELL, width * CELL, y * CELL);

    const entities = Object.values(sim.state.entities);
    const seen = new Set<number>();
    for (const e of entities) if (e.type === 'belt') this.drawBelt(e);
    for (const e of entities) if (e.type !== 'belt' && !isLine(e.type)) this.drawMachine(e as MachineEntity, seen);
    for (const e of entities) if (isLine(e.type)) this.drawLine(e);
    for (const e of entities)
      if (e.type !== 'belt' && !isLine(e.type))
        for (const p of describePorts(sim, e as MachineEntity)) if (isCablePort(p)) cablePort(this.g, p);
    for (const e of entities) if (e.type === 'belt' && e.item) this.drawBeltItem(e);
    for (const [id, t] of this.labels) if (!seen.has(id)) (t.destroy(), this.labels.delete(id));
  }

  private drawBelt(b: BeltEntity): void {
    const g = this.g;
    const x = b.x * CELL;
    const y = b.y * CELL;
    g.fillStyle(0x2b2f37).fillRect(x + 2, y + 2, CELL - 4, CELL - 4);
    this.chevron(b.x, b.y, b.dir, 0x3c414b, 0.2);
  }

  private chevron(cx: number, cy: number, dir: Dir, color: number, scale: number): void {
    const mx = cx * CELL + CELL / 2;
    const my = cy * CELL + CELL / 2;
    const s = CELL * scale;
    const fx = DX[dir], fy = DY[dir];
    const px = -fy, py = fx;
    this.g.fillStyle(color).fillTriangle(
      mx + fx * s, my + fy * s,
      mx - fx * s * 0.6 + px * s, my - fy * s * 0.6 + py * s,
      mx - fx * s * 0.6 - px * s, my - fy * s * 0.6 - py * s,
    );
  }

  private drawBeltItem(b: BeltEntity): void {
    const item = b.item!;
    const tpc = BELT_TIERS[b.tier]!.ticksPerCell;
    const p = Math.min(1, (b.progress + (b.progress < tpc ? this.ctl.alpha : 0)) / tpc);
    const x = b.x * CELL + CELL / 2 + DX[b.dir] * (p - 0.5) * CELL;
    const y = b.y * CELL + CELL / 2 + DY[b.dir] * (p - 0.5) * CELL;
    this.drawItem(item, x, y, CELL * 0.22);
  }

  /** Fake-green blocks are drawn exactly like good ones: that is the joke. */
  private drawItem(item: Item, x: number, y: number, r: number): void {
    const g = this.g;
    switch (item.kind) {
      case 'coal':
        g.fillStyle(0x111111).fillCircle(x, y, r);
        g.lineStyle(1, 0x555555).strokeCircle(x, y, r);
        break;
      case 'data':
        g.fillStyle(0x4aa3ff).fillRect(x - r, y - r, r * 2, r * 2);
        break;
      case 'code': {
        const looksBad = item.defective && !item.fakeGreen;
        g.fillStyle(looksBad ? 0xef5d5d : 0x6ee7a8).fillRect(x - r, y - r * 0.8, r * 2, r * 1.6);
        if (item.validated) g.lineStyle(2, 0xffffff).strokeRect(x - r, y - r * 0.8, r * 2, r * 1.6);
        break;
      }
      case 'feature':
        g.fillStyle(0xffd166).fillTriangle(x, y - r * 1.2, x + r * 1.2, y + r, x - r * 1.2, y + r);
        break;
    }
  }

  private drawMachine(m: MachineEntity, seen: Set<number>): void {
    const g = this.g;
    const size = sizeOf(m.type);
    const x = m.x * CELL;
    const y = m.y * CELL;
    const w = size * CELL;
    const speed = this.ctl.sim.machineSpeed(m.id);
    const color = COLORS[m.type] ?? 0x555555;
    g.fillStyle(color, speed > 0 || m.type === 'generator' ? 1 : 0.45).fillRect(x + 1, y + 1, w - 2, w - 2);
    g.lineStyle(1, 0x000000, 0.5).strokeRect(x + 1, y + 1, w - 2, w - 2);

    // Item ports (belts) are drawn here; power and compute ports after the lines, with their cables.
    for (const p of describePorts(this.ctl.sim, m)) if (!isCablePort(p)) itemPort(this.g, p);

    // Generator flame
    if (m.type === 'generator' && m.burn > 0) {
      g.fillStyle(0xff9f43, 0.85).fillCircle(x + w / 2, y + w / 2 + 6, 6 + (m.burn % 8) / 2);
    }

    // Cycle progress bar
    if (m.running) {
      const frac = Math.min(1, m.progress / Math.max(1, cycleTicks(m, this.ctl.sim.state)));
      g.fillStyle(0x000000, 0.5).fillRect(x + 3, y + w - 6, w - 6, 3);
      g.fillStyle(0x6ee7a8).fillRect(x + 3, y + w - 6, (w - 6) * frac, 3);
    }

    // Shortfall: amber when slowed, red when stopped.
    const needs = needsPower(m.type) || needsCompute(m.type);
    if (needs && speed < 1) {
      g.lineStyle(2, speed === 0 ? 0xef5d5d : 0xf6b04d, 1).strokeRect(x + 2, y + 2, w - 4, w - 4);
    }

    // Power badge: red bolt = no power, yellow bolt = running below 100% power.
    if (needsPower(m.type)) {
      const ratio = this.ctl.sim.networkOf(m.id, 'powerLine')?.ratio ?? 0;
      if (ratio < 1) {
        const k = size === 1 ? 0.7 : 1; // smaller, tucked into the corner on 1×1 agents
        this.powerBadge(x + w - 8 * k + (size === 1 ? 2 : 0), y + 8 * k - (size === 1 ? 2 : 0), k, ratio === 0 ? 0xef5d5d : 0xf2c94c, ratio === 0);
      }
    }

    // Stall badge (bottom-left, clear of the power badge and most ports): why a machine has stopped,
    // once the sim says it is worth flagging.
    const status = machineStatus(this.ctl.sim, m.id);
    if (status?.alert && STALL_BADGES[status.state]) {
      const k = size === 1 ? 0.7 : 1;
      this.stallBadge(x + 9 * k - (size === 1 ? 2 : 0), y + w - 9 * k + (size === 1 ? 2 : 0), k, status.state);
    }

    if (m.jammed) {
      const blink = Math.floor(this.scene.time.now / 300) % 2 === 0;
      g.lineStyle(3, 0xef5d5d, blink ? 1 : 0.3).strokeRect(x, y, w, w);
    }

    let text = LABELS[m.type] ?? m.type;
    if (m.model) text += `\n${m.model}`;
    if (m.type === 'assembler') text += `\n${m.input.length}/${inputPerCycle(m)}${m.jammed ? '\nJAMMED' : ''}`;
    let label = this.labels.get(m.id);
    if (!label) {
      label = this.scene.add
        .text(0, 0, '', { fontFamily: 'system-ui, sans-serif', fontSize: '9px', color: '#e8eaf0', align: 'center' })
        .setOrigin(0.5)
        .setDepth(5)
        .setResolution(3);
      this.labels.set(m.id, label);
    }
    label.setPosition(x + w / 2, y + w / 2 - (m.running ? 2 : 0));
    if (label.text !== text) label.setText(text);
    seen.add(m.id);
  }

  private powerBadge(cx: number, cy: number, k: number, color: number, blink: boolean): void {
    const g = this.g;
    const alpha = blink && Math.floor(this.scene.time.now / 400) % 2 === 1 ? 0.35 : 1;
    g.fillStyle(0x101216, 0.85 * alpha).fillCircle(cx, cy, 7 * k);
    g.lineStyle(1, color, alpha).strokeCircle(cx, cy, 7 * k);
    // A lightning bolt in a 10×14 box centred on (cx, cy).
    const pts = [[6, 0], [1, 8], [5, 8], [4, 14], [9, 5], [5, 5], [7, 0]].map(
      ([px, py]) => new Phaser.Math.Vector2(cx + (px! - 5) * k, cy + (py! - 7) * k),
    );
    g.fillStyle(color, alpha).fillPoints(pts, true);
  }

  /** A round badge with a glyph: '…' waiting for input, '■' output blocked, '!' no compute. */
  private stallBadge(cx: number, cy: number, k: number, state: string): void {
    const g = this.g;
    const color = STALL_BADGES[state]!;
    g.fillStyle(0x101216, 0.9).fillCircle(cx, cy, 7 * k);
    g.lineStyle(1.5, color, 1).strokeCircle(cx, cy, 7 * k);
    g.fillStyle(color, 1);
    if (state === 'starved') for (const dx of [-3, 0, 3]) g.fillCircle(cx + dx * k, cy, 1.2 * k);
    else if (state === 'blocked') g.fillRect(cx - 3 * k, cy - 3 * k, 6 * k, 6 * k);
    else {
      g.fillRect(cx - 1 * k, cy - 4 * k, 2 * k, 5 * k);
      g.fillCircle(cx, cy + 3 * k, 1.1 * k);
    }
  }

  private drawLine(e: Entity): void {
    const sim = this.ctl.sim;
    const color = e.type === 'powerLine' ? POWER_COLOR : COMPUTE_COLOR;
    const off = LINE_OFFSET[e.type as 'powerLine' | 'computeLine'];
    const cx = e.x * CELL + CELL / 2 + off;
    const cy = e.y * CELL + CELL / 2 + off;
    const g = this.g;
    g.lineStyle(2, color, 0.85);
    for (let d = 0; d < 4; d++) {
      const n = sim.entityAt(e.x + DX[d]!, e.y + DY[d]!, e.type as 'powerLine' | 'computeLine');
      if (n) g.lineBetween(cx, cy, cx + (DX[d]! * CELL) / 2, cy + (DY[d]! * CELL) / 2);
    }
    g.fillStyle(color).fillCircle(cx, cy, 2.5);
  }
}
