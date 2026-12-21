/** Draws the map: belts, machines and their ports, lines and cables, items. Reads the sim only. */
import Phaser from 'phaser';
import {
  BELT_TIERS,
  DX,
  DY,
  cycleTicks,
  describeMachine,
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
import * as ch from './characters';
import * as sk from './sketch';
import { BLUE_INK, INK, PAPER, PENCIL, RED_INK, seedOf } from './sketch';
import { BELT_TIER_COLORS, CELL, COLORS, COMPUTE_COLOR, LABELS, LABEL_STYLE, LINE_OFFSET, POWER_COLOR, cablePort, isCablePort, itemPort } from './style';
import { drawPaper } from './paper';

/** Stall badge colours; power and jams have their own markers (bolt, blinking scribble). */
const STALL_BADGES: Record<string, number> = { starved: PENCIL, blocked: 0xe8890c, 'no-compute': COMPUTE_COLOR, 'no-staff': 0x7a4a24 };
const ORANGE_MARKER = 0xf29a1f;
/** Highlighter yellow as it looks on cream paper. */
const HIGHLIGHTER = 0xfbe57c;
/** Name badges use the rounder print hand so small model numbers stay legible. */
const BADGE_FONT = '"Patrick Hand", cursive';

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
    // Marker colour by tier (plain grey, fast red, express blue), so slow belts stand out after an upgrade.
    sk.blob(g, corners, seed, BELT_TIER_COLORS[b.tier] ?? BELT_TIER_COLORS[0]!, b.tier ? 0.7 : 0.45, 1.2);
    for (const side of [-1, 1])
      sk.line(g, mx - fx * hw + px * lane * side, my - fy * hw + py * lane * side, mx + fx * hw + px * lane * side, my + fy * hw + py * lane * side, seed + side, {
        width: 1.1, color: PENCIL, alpha: 0.55, passes: 1, rough: 0.9,
      });
    // Arrow shaft and head.
    sk.line(g, mx - fx * hw * 0.8, my - fy * hw * 0.8, mx + fx * hw * 0.55, my + fy * hw * 0.55, seed + 5, { width: 1.3, color: INK, alpha: 0.42, passes: 1, rough: 0.8 });
    const tx = mx + fx * 7, ty = my + fy * 7, s = 5;
    // One chevron per tier step: faster belts get more.
    for (let k = 0; k <= b.tier; k++) {
      const ax = tx - fx * k * 5, ay = ty - fy * k * 5;
      sk.polyline(g, [[ax - fx * s + px * s, ay - fy * s + py * s], [ax, ay], [ax - fx * s - px * s, ay - fy * s - py * s]], seed + 9 + k, {
        width: 1.7, color: INK, alpha: 0.6, passes: 1, rough: 0.6,
      });
    }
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
      case 'story':
        sk.blob(g, box(r * 0.9, r * 0.9), seed, 0xfff07a, 1, 0.6);
        sk.rect(g, x - r * 0.9, y - r * 0.9, r * 1.8, r * 1.8, seed + 1, { width: 1, color: INK, rough: 0.5, passes: 1 });
        g.lineStyle(0.9, PENCIL, 0.9).lineBetween(x - r * 0.5, y - r * 0.2, x + r * 0.5, y - r * 0.2).lineBetween(x - r * 0.5, y + r * 0.3, x + r * 0.2, y + r * 0.3);
        break;
      case 'junior':
      case 'intermediate':
      case 'senior': {
        // A little person: shirt colour by level, grey hair for seniors.
        const shirt = item.kind === 'junior' ? 0x9fd4ff : item.kind === 'intermediate' ? 0xb6ef8f : 0xe6c8f2;
        sk.blob(g, [[x - r, y + r], [x - r * 0.7, y + r * 0.1], [x + r * 0.7, y + r * 0.1], [x + r, y + r]], seed, shirt, 1, 0.4);
        g.fillStyle(0xf6d5b8, 1).fillCircle(x, y - r * 0.35, r * 0.5);
        g.lineStyle(0.9, INK, 1).strokeCircle(x, y - r * 0.35, r * 0.5);
        g.lineStyle(1.6, item.kind === 'senior' ? 0xb8b8b8 : 0x4a3426, 1).beginPath().arc(x, y - r * 0.35, r * 0.5, Math.PI * 1.05, Math.PI * 1.95).strokePath();
        break;
      }
      case 'bug':
        g.fillStyle(0x2f8f3a, 1).fillEllipse(x, y, r * 1.1, r * 1.5);
        g.lineStyle(0.9, INK, 1).strokeEllipse(x, y, r * 1.1, r * 1.5);
        g.lineBetween(x - r * 0.9, y - r * 0.3, x + r * 0.9, y + r * 0.3).lineBetween(x + r * 0.9, y - r * 0.3, x - r * 0.9, y + r * 0.3);
        break;
      case 'coffee':
        g.fillStyle(0x6b4226, 1).fillCircle(x, y, r * 0.75);
        g.lineStyle(1, INK, 1).strokeCircle(x, y, r * 0.75);
        break;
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
    // Tape on a corner, so the hat slot at the top stays free.
    if (size > 1) sk.tape(g, x + pad + 6, y + pad + 4, 18 + size * 3, 7, -0.75 + ((seed % 9) - 4) * 0.03, seed + 3, 0.7);

    // The character: a mood face plus a job prop (or a whole chibi for the 1x1 agents).
    const mood = this.mood(m, speed);
    const badge = this.character(m, x, y, w, size, color, mood, seed + 20);

    // Item ports (belts) are drawn here, over the character so they stay visible; power and compute ports after the lines.
    for (const p of describePorts(this.ctl.sim, m)) if (!isCablePort(p)) itemPort(this.g, p);
    const hasIcon = size > 1;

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

    // Agents wear their model number on a badge (the chibi says what the agent is); trash needs no words.
    let text = badge ? (m.model ?? '') : m.type === 'trash' ? '' : LABELS[m.type] ?? m.type;
    if (!badge && m.model) text += `\n${m.model}`;
    if (m.type === 'assembler') text += `\n${m.input.length}/${inputPerCycle(m)}${m.jammed ? '\nJAMMED!' : ''}`;
    let label = this.labels.get(m.id);
    if (!label) {
      const fs = badge ? 8 : size === 1 ? 13 : size === 2 ? 15 : 18;
      const style = badge ? { ...LABEL_STYLE, fontFamily: BADGE_FONT, fontStyle: 'normal' } : LABEL_STYLE;
      label = this.scene.add
        .text(0, 0, '', { ...style, fontSize: `${fs}px`, padding: { x: 2, y: 1 } })
        .setOrigin(0.5)
        .setLineSpacing(size === 1 ? -7 : -6)
        .setDepth(5)
        .setResolution(5)
        .setAngle(badge ? 0 : ((seed % 5) - 2) * 0.8);
      this.labels.set(m.id, label);
    }
    label.setColor(m.jammed ? '#c62828' : '#2b2a35');
    if (badge) label.setPosition(badge[0], badge[1]);
    else label.setPosition(x + w / 2, hasIcon ? y + w * (size === 3 ? 0.77 : 0.8) : y + w / 2);
    if (label.text !== text) label.setText(text);
    seen.add(m.id);
  }

  /**
   * The face's mood, read only from what the sim reports: jammed = dizzy; short of power or compute,
   * or blocked for long enough to flag = sweating; starved long enough to flag = asleep; otherwise content.
   */
  private mood(m: MachineEntity, speed: number): ch.Mood {
    const sim = this.ctl.sim;
    if (m.jammed) return 'dizzy';
    const status = machineStatus(sim, m.id);
    if (status?.state === 'jammed') return 'dizzy';
    if (needsPower(m.type) && (sim.networkOf(m.id, 'powerLine')?.ratio ?? 0) < 1) return 'sweat';
    if ((needsPower(m.type) || needsCompute(m.type)) && speed < 1) return 'sweat';
    if (status?.state === 'no-power' || status?.state === 'no-compute') return 'sweat';
    if (status?.alert && status.state === 'blocked') return 'sweat';
    if (status?.alert && status.state === 'starved') return 'sleepy';
    if (m.type === 'generator' && m.burn <= 0) return 'sleepy';
    // Human jobs: asleep with nobody at work.
    if (status?.state === 'no-staff') return 'sleepy';
    return 'work';
  }

  /** Draws the face and job prop. For the 1x1 agents, returns where their model badge text goes. */
  private character(m: MachineEntity, x: number, y: number, w: number, size: number, color: number, mood: ch.Mood, seed: number): sk.Pt | null {
    const g = this.g;
    const t = this.scene.time.now;
    const cx = x + w / 2;
    const working = mood === 'work';
    switch (m.type) {
      case 'coder':
      case 'reviewer': {
        const badge = (m.type === 'coder' ? ch.coder : ch.reviewer)(g, x, y, w, color, mood, seed, t);
        if (m.approver) ch.approver(g, x, y, w, seed + 11, t, describeMachine(this.ctl.sim, m.id)?.human?.staffed ?? false);
        return badge;
      }
      case 'office':
      case 'copilotDesk':
      case 'seniorDesk':
      case 'labelDesk': {
        const view = describeMachine(this.ctl.sim, m.id);
        const level = view?.office?.developer;
        const extra = m.type === 'copilotDesk' ? 'copilot' : m.type === 'seniorDesk' || level === 'senior' ? 'senior' : m.type === 'labelDesk' ? 'label' : undefined;
        const bugs = view?.office ? view.office.bugs / Math.max(1, view.office.bugStorage) : 0;
        ch.human(g, x, y, w, color, mood, seed, t, { coffee: mood === 'work', ...(extra ? { extra } : {}) });
        if (bugs > 0) ch.bugs(g, x, y, w, seed + 30, bugs, t);
        return null;
      }
      case 'trash':
        ch.trashCan(g, x, y, w, mood, seed, t);
        return null;
    }
    const s = size === 3 ? 1.75 : 1.3;
    const fy = y + w * (size === 3 ? 0.47 : 0.47);
    const hatY = y + w * (size === 3 ? 0.3 : 0.29);
    switch (m.type) {
      case 'coalMine':
        ch.pickaxe(g, x + 9, y + w - 20, 1, seed + 5, working ? Math.abs(Math.sin(t / 160 + seed)) : 0);
        ch.face(g, cx + 3, fy, s, mood, seed, t, { look: [-0.5, 0.5] });
        ch.hardHat(g, cx + 3, hatY, 1, seed + 1, working);
        break;
      case 'generator':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [0, -0.6] });
        ch.flameHair(g, cx, hatY + 1, 1, seed + 1, m.burn > 0, t);
        break;
      case 'dataMine':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [0.7, 0.2] });
        ch.dbHat(g, cx, hatY, 1, seed + 1);
        break;
      case 'server':
        ch.face(g, cx, fy + 1, s, mood, seed, t, { look: [Math.sin(t / 900 + seed) * 0.8, 0] });
        ch.antennae(g, cx, hatY - 3, 1, seed + 1, this.ctl.sim.machineSpeed(m.id) > 0, t);
        break;
      case 'assembler':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [-0.7, 0.3] });
        ch.gearHat(g, cx, y + w * 0.2, 14, seed + 1, (m.running && working ? t / 700 : 0) + 0.2);
        break;
      case 'shipIt':
        ch.face(g, cx, fy + 2, s, mood, seed, t, { look: [0, -0.7] });
        ch.rocketHat(g, cx, hatY, 1, seed + 1, working, t);
        break;
      case 'university':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [0.6, 0] });
        ch.gradCap(g, cx, hatY, 1, seed + 1);
        break;
      case 'bugBash':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [-0.6, 0.4] });
        ch.bugs(g, cx - w / 2, hatY - w * 0.3, w, seed + 1, 0.6, t);
        break;
      case 'hackathon':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [0.4, -0.4] });
        ch.pizzaHat(g, cx, hatY, 1, seed + 1);
        break;
      case 'coffeeMachine':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [0, 0.6] });
        ch.mug(g, cx - 6, hatY - 8, 2.2, seed + 1, true, t);
        break;
      case 'productOwner':
        ch.face(g, cx, fy, s, mood, seed, t, { look: [0.7, 0] });
        ch.storyHat(g, cx, hatY, 1, seed + 1);
        break;
    }
    return null;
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
      // Faster tiers draw thicker; a link is as thick as its slower end.
      const tier = Math.min((e as { tier: number }).tier, (n as { tier: number }).tier);
      if (power) sk.line(g, cx, cy, nx, ny, seed, { width: 8 + tier * 3, color: HIGHLIGHTER, passes: 1, rough: 0.5 }); // opaque, so joints don't show seams
      else sk.line(g, cx, cy, nx, ny, seed, { width: 1.5 + tier * 1.5, color: COMPUTE_COLOR, rough: 0.9 });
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
