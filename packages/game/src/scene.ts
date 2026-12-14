import Phaser from 'phaser';
import {
  BELT_TIERS,
  cycleTicks,
  DX,
  DY,
  isAgent,
  needsPower,
  needsCompute,
  inputPerCycle,
  isLine,
  describePorts,
  portsOf,
  sizeOf,
  type BeltEntity,
  type Dir,
  type Entity,
  type Item,
  type MachineEntity,
  type PortView,
} from '@autonation/sim';
import type { Cell, Controller, Layer } from './controller';

export const CELL = 32;

const COLORS: Record<string, number> = {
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

const LABELS: Record<string, string> = {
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

const POWER_COLOR = 0xf2c94c;
const COMPUTE_COLOR = 0x56ccf2;
/** Power and compute lines are drawn off-centre so both fit in one cell. */
const LINE_OFFSET = { powerLine: -5, computeLine: 5 } as const;
const PORT_COLORS = { in: 0xb8bec9, out: 0xffffff, reject: 0xef5d5d, power: POWER_COLOR, compute: COMPUTE_COLOR } as const;
const isCablePort = (p: PortView) => p.kind === 'power' || p.kind === 'compute';

export class GameScene extends Phaser.Scene {
  private ctl!: Controller;
  private g!: Phaser.GameObjects.Graphics;
  private overlay!: Phaser.GameObjects.Graphics;
  private labels = new Map<number, Phaser.GameObjects.Text>();
  /** Name on the ghost of the building being placed. */
  private ghostLabel!: Phaser.GameObjects.Text;
  private dragging: { x: number; y: number } | null = null;
  private panning: { x: number; y: number; sx: number; sy: number } | null = null;
  private lastPainted: string | null = null;
  private preview: { key: string; ok: boolean; added: Entity[]; failed: boolean } | null = null;

  constructor() {
    super('game');
  }

  init(data: { controller: Controller }): void {
    this.ctl = data.controller;
  }

  create(): void {
    const { width, height } = this.ctl.sim.state;
    this.g = this.add.graphics();
    this.overlay = this.add.graphics().setDepth(10);
    this.ghostLabel = this.add
      .text(0, 0, '', { fontFamily: 'system-ui, sans-serif', fontSize: '9px', color: '#e8eaf0', align: 'center' })
      .setOrigin(0.5)
      .setDepth(11)
      .setResolution(3)
      .setVisible(false);
    const cam = this.cameras.main;
    cam.setBackgroundColor('#101216');
    cam.setBounds(-CELL * 8, -CELL * 8, width * CELL + CELL * 16, height * CELL + CELL * 16);
    cam.setZoom(1.2);
    cam.centerOn(14 * CELL, 9 * CELL);
    this.input.mouse?.disableContextMenu();

    this.input.on('pointermove', (p: Phaser.Input.Pointer) => this.onMove(p));
    this.input.on('pointerdown', (p: Phaser.Input.Pointer) => this.onDown(p));
    this.input.on('pointerup', () => {
      this.ctl.endGesture();
      if (this.ctl.tool.kind === 'move' && !this.panning) this.ctl.moveRelease();
      this.dragging = null;
      this.panning = null;
      this.lastPainted = null;
    });
    this.input.on('wheel', (_p: Phaser.Input.Pointer, _o: unknown, _dx: number, dy: number) => {
      cam.setZoom(Phaser.Math.Clamp(cam.zoom * (dy > 0 ? 0.9 : 1.1), 0.4, 3));
    });
  }

  private cellAt(p: Phaser.Input.Pointer): Cell | null {
    const wp = this.cameras.main.getWorldPoint(p.x, p.y);
    const x = Math.floor(wp.x / CELL);
    const y = Math.floor(wp.y / CELL);
    const { width, height } = this.ctl.sim.state;
    if (x < 0 || y < 0 || x >= width || y >= height) return null;
    const layer = this.layerAt(x, y, wp.x, wp.y);
    return layer ? { x, y, layer } : { x, y };
  }

  /**
   * What the pointer is on in cell (x, y): a belt or building wins; otherwise the line whose
   * drawing (its node and the segments to its neighbours) is closest to the pointer.
   */
  private layerAt(x: number, y: number, wx: number, wy: number): Layer | undefined {
    const sim = this.ctl.sim;
    if (sim.entityAt(x, y)) return 'building';
    let best: Layer | undefined;
    let bestD = Infinity;
    for (const kind of ['powerLine', 'computeLine'] as const) {
      if (!sim.entityAt(x, y, kind)) continue;
      const off = LINE_OFFSET[kind];
      const nx = x * CELL + CELL / 2 + off;
      const ny = y * CELL + CELL / 2 + off;
      let d = Math.hypot(wx - nx, wy - ny);
      for (let dir = 0; dir < 4; dir++) {
        if (!sim.entityAt(x + DX[dir]!, y + DY[dir]!, kind)) continue;
        d = Math.min(d, distToSegment(wx, wy, nx, ny, nx + (DX[dir]! * CELL) / 2, ny + (DY[dir]! * CELL) / 2));
      }
      if (d < bestD) (bestD = d), (best = kind);
    }
    return best;
  }

  private onDown(p: Phaser.Input.Pointer): void {
    if (p.middleButtonDown() || (p.leftButtonDown() && this.input.keyboard?.checkDown(this.input.keyboard.addKey('SPACE')))) {
      const cam = this.cameras.main;
      this.panning = { x: p.x, y: p.y, sx: cam.scrollX, sy: cam.scrollY };
      return;
    }
    const c = this.cellAt(p);
    if (!c) return;
    this.ctl.beginGesture();
    if (this.ctl.tool.kind === 'place' && p.rightButtonDown()) {
      // Right-click while building leaves building mode instead of removing.
      this.ctl.setTool({ kind: 'inspect' });
      return;
    }
    if (this.ctl.tool.kind === 'move') {
      if (p.rightButtonDown()) this.ctl.clearSelection();
      else this.ctl.movePress(c.x, c.y);
      return;
    }
    this.ctl.click(c.x, c.y, p.rightButtonDown(), c.layer);
    this.dragging = c;
    this.lastPainted = `${c.x},${c.y}`;
  }

  private onMove(p: Phaser.Input.Pointer): void {
    if (this.panning) {
      const cam = this.cameras.main;
      cam.scrollX = this.panning.sx - (p.x - this.panning.x) / cam.zoom;
      cam.scrollY = this.panning.sy - (p.y - this.panning.y) / cam.zoom;
      return;
    }
    const c = this.cellAt(p);
    this.ctl.hover = c;
    if (c && p.isDown && this.ctl.tool.kind === 'move') {
      this.ctl.moveDragTo(c.x, c.y);
      return;
    }
    if (!c || !this.dragging || !p.isDown) return;
    const key = `${c.x},${c.y}`;
    if (key === this.lastPainted) return;
    const tool = this.ctl.tool;
    // Dragging paints belts and lines; belts face the drag direction.
    if (p.rightButtonDown()) {
      this.ctl.click(c.x, c.y, true, c.layer);
    } else if (tool.kind === 'place' && (tool.type === 'belt' || isLine(tool.type))) {
      const dx = c.x - this.dragging.x;
      const dy = c.y - this.dragging.y;
      if (tool.type === 'belt' && Math.abs(dx) + Math.abs(dy) === 1) {
        const dir: Dir = dx === 1 ? 1 : dx === -1 ? 3 : dy === 1 ? 2 : 0;
        this.ctl.dir = dir;
        // Re-place the previous belt facing the new direction instead of rotating blindly.
        this.ctl.act({ kind: 'remove', ...this.dragging, layer: 'building' });
        this.ctl.act({ kind: 'place', type: 'belt', ...this.dragging, dir });
      }
      this.ctl.click(c.x, c.y, false);
    } else if (tool.kind === 'remove' || tool.kind === 'clearJam') {
      this.ctl.click(c.x, c.y, false, c.layer);
    }
    this.dragging = c;
    this.lastPainted = key;
  }

  override update(_time: number, delta: number): void {
    this.ctl.update(delta);
    this.panKeys(delta);
    this.draw();
  }

  private panKeys(delta: number): void {
    const kb = this.input.keyboard;
    if (!kb) return;
    const cam = this.cameras.main;
    const v = (0.6 * delta) / cam.zoom;
    // Arrow keys nudge the move selection instead of panning while one exists.
    const arrowsFree = !(this.ctl.tool.kind === 'move' && this.ctl.selection);
    const k = (name: string) =>
      (arrowsFree || !['LEFT', 'RIGHT', 'UP', 'DOWN'].includes(name)) && kb.checkDown(kb.addKey(name, false));
    if (k('A') || k('LEFT')) cam.scrollX -= v;
    if (k('D') || k('RIGHT')) cam.scrollX += v;
    if (k('W') || k('UP')) cam.scrollY -= v;
    if (k('S') || k('DOWN')) cam.scrollY += v;
  }

  // ------------------------------------------------------------------ drawing

  private draw(): void {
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
        for (const p of describePorts(sim, e as MachineEntity)) if (isCablePort(p)) this.cablePort(p);
    for (const e of entities) if (e.type === 'belt' && e.item) this.drawBeltItem(e);
    for (const [id, t] of this.labels) if (!seen.has(id)) (t.destroy(), this.labels.delete(id));

    this.drawOverlay();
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
    for (const p of describePorts(this.ctl.sim, m)) if (!isCablePort(p)) this.itemPort(p);

    // Generator flame
    if (m.type === 'generator' && m.burn > 0) {
      g.fillStyle(0xff9f43, 0.85).fillCircle(x + w / 2, y + w / 2 + 6, 6 + (m.burn % 8) / 2);
    }

    // Cycle progress bar
    if (m.running) {
      const frac = Math.min(1, m.progress / Math.max(1, cycleTicks(m)));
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

    if (m.type === 'assembler' && m.jammed) {
      const blink = Math.floor(this.time.now / 300) % 2 === 0;
      g.lineStyle(3, 0xef5d5d, blink ? 1 : 0.3).strokeRect(x, y, w, w);
    }

    let text = LABELS[m.type] ?? m.type;
    if (m.model) text += `\n${m.model}`;
    if (m.type === 'assembler') text += `\n${m.input.length}/${inputPerCycle(m)}${m.jammed ? '\nJAMMED' : ''}`;
    let label = this.labels.get(m.id);
    if (!label) {
      label = this.add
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

  /** Selection box, and a ghost of the selection where it would land while dragging. */
  private drawMoveOverlay(): void {
    const o = this.overlay;
    const ctl = this.ctl;
    const s = ctl.selection;
    const h = ctl.hover;
    if (!s) {
      if (h) o.lineStyle(2, 0x56ccf2, 0.6).strokeRect(h.x * CELL, h.y * CELL, CELL, CELL);
      return;
    }
    const ids = ctl.selectedIds();
    const ents = ids.map((id) => ctl.sim.state.entities[id]!);
    // Highlight what is selected.
    for (const e of ents) {
      const size = sizeOf(e.type);
      o.fillStyle(0x56ccf2, isLine(e.type) ? 0.12 : 0.22).fillRect(e.x * CELL, e.y * CELL, size * CELL, size * CELL);
    }
    o.lineStyle(2, 0x56ccf2, 0.9).strokeRect(s.x0 * CELL, s.y0 * CELL, (s.x1 - s.x0 + 1) * CELL, (s.y1 - s.y0 + 1) * CELL);
    const g = ctl.grab;
    if (g && (g.dx || g.dy)) {
      // Dry-run the move (cached per offset) to preview the belts and lines auto-reconnect would lay.
      const key = `${s.x0},${s.y0},${s.x1},${s.y1},${g.dx},${g.dy},${ctl.sim.state.nextId}`;
      if (this.preview?.key !== key) this.preview = { key, ...ctl.sim.previewMove(s.x0, s.y0, s.x1, s.y1, g.dx, g.dy) };
      const { ok, added, failed } = this.preview;
      const color = ok ? 0x6ee7a8 : 0xef5d5d;
      for (const e of added) {
        const cx = e.x * CELL + CELL / 2;
        const cy = e.y * CELL + CELL / 2;
        if (e.type === 'belt') {
          o.fillStyle(0xf2c94c, 0.35).fillRect(e.x * CELL + 3, e.y * CELL + 3, CELL - 6, CELL - 6);
          o.lineStyle(2, 0xf2c94c, 0.9).lineBetween(cx - DX[e.dir] * 8, cy - DY[e.dir] * 8, cx + DX[e.dir] * 10, cy + DY[e.dir] * 10);
        } else {
          o.fillStyle(e.type === 'powerLine' ? 0xf2c94c : 0x56ccf2, 0.8).fillCircle(cx + (e.type === 'powerLine' ? -5 : 5), cy + (e.type === 'powerLine' ? -5 : 5), 3);
        }
      }
      if (failed) o.lineStyle(2, 0xf6b04d, 0.9).strokeRect((s.x0 + g.dx) * CELL - 3, (s.y0 + g.dy) * CELL - 3, (s.x1 - s.x0 + 1) * CELL + 6, (s.y1 - s.y0 + 1) * CELL + 6);
      for (const e of ents) {
        const size = sizeOf(e.type);
        const x = (e.x + g.dx) * CELL;
        const y = (e.y + g.dy) * CELL;
        o.fillStyle(color, isLine(e.type) ? 0.15 : 0.35).fillRect(x + 1, y + 1, size * CELL - 2, size * CELL - 2);
        if (!isLine(e.type) && e.type !== 'belt') o.lineStyle(1, color, 0.9).strokeRect(x + 1, y + 1, size * CELL - 2, size * CELL - 2);
      }
    }
  }

  private powerBadge(cx: number, cy: number, k: number, color: number, blink: boolean): void {
    const g = this.g;
    const alpha = blink && Math.floor(this.time.now / 400) % 2 === 1 ? 0.35 : 1;
    g.fillStyle(0x101216, 0.85 * alpha).fillCircle(cx, cy, 7 * k);
    g.lineStyle(1, color, alpha).strokeCircle(cx, cy, 7 * k);
    // A lightning bolt in a 10×14 box centred on (cx, cy).
    const pts = [[6, 0], [1, 8], [5, 8], [4, 14], [9, 5], [5, 5], [7, 0]].map(
      ([px, py]) => new Phaser.Math.Vector2(cx + (px! - 5) * k, cy + (py! - 7) * k),
    );
    g.fillStyle(color, alpha).fillPoints(pts, true);
  }

  /** Belt port: a socket on the cell edge with an arrow pointing in (input) or out (output, reject). */
  private itemPort(p: PortView, g: Phaser.GameObjects.Graphics = this.g): void {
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
  private cablePort(p: PortView, g: Phaser.GameObjects.Graphics = this.g): void {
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

  private drawOverlay(): void {
    const o = this.overlay;
    o.clear();
    const label = this.drawToolShapes(o);
    this.ghostLabel.setVisible(label !== '');
    if (label && this.ghostLabel.text !== label) this.ghostLabel.setText(label);
  }

  /** Draws the current tool's hover shapes; returns the ghost's name, if a building is being placed. */
  private drawToolShapes(o: Phaser.GameObjects.Graphics): string {
    let label = '';
    if (this.ctl.tool.kind === 'move') {
      this.drawMoveOverlay();
      return '';
    }
    const h = this.ctl.hover;
    if (!h) return '';
    const tool = this.ctl.tool;
    if (tool.kind === 'place') {
      const size = sizeOf(tool.type);
      const fits = this.ctl.sim.canPlace(tool.type, h.x, h.y).ok;
      const x = h.x * CELL, y = h.y * CELL, w = size * CELL;
      if (!isLine(tool.type) && tool.type !== 'belt') {
        // Ghost: the building as it will look, with its ports for the current rotation. Red if it does not fit.
        o.fillStyle(fits ? COLORS[tool.type] ?? 0x555555 : 0xef5d5d, fits ? 0.6 : 0.35).fillRect(x + 1, y + 1, w - 2, w - 2);
        o.lineStyle(2, fits ? 0x6ee7a8 : 0xef5d5d, 0.9).strokeRect(x + 1, y + 1, w - 2, w - 2);
        const ghost = { type: tool.type, x: h.x, y: h.y, dir: this.ctl.dir } as MachineEntity;
        for (const p of describePorts(this.ctl.sim, ghost)) {
          if (isCablePort(p)) this.cablePort(p, o);
          else this.itemPort(p, o);
        }
        label = (LABELS[tool.type] ?? tool.type) + (isAgent(tool.type) ? `\n${this.ctl.model}` : '');
        this.ghostLabel.setPosition(x + w / 2, y + w / 2);
      } else {
        o.fillStyle(fits ? 0x6ee7a8 : 0xef5d5d, 0.18).fillRect(x, y, w, w);
        o.lineStyle(1, fits ? 0x6ee7a8 : 0xef5d5d, 0.8).strokeRect(x, y, w, w);
        if (tool.type === 'belt') {
          const d = this.ctl.dir;
          const cx = x + CELL / 2;
          const cy = y + CELL / 2;
          o.lineStyle(2, 0xffffff, 0.9).lineBetween(cx, cy, cx + DX[d] * CELL * 0.45, cy + DY[d] * CELL * 0.45);
        }
      }
    } else {
      const color = tool.kind === 'remove' ? 0xef5d5d : tool.kind === 'inspect' ? 0xffffff : 0xf6b04d;
      o.lineStyle(2, color, 0.8).strokeRect(h.x * CELL, h.y * CELL, CELL, CELL);
      // Ring the line the pointer is on, so it is clear which one a click removes or inspects.
      if (h.layer === 'powerLine' || h.layer === 'computeLine') {
        const off = LINE_OFFSET[h.layer];
        o.lineStyle(2, color, 1).strokeCircle(h.x * CELL + CELL / 2 + off, h.y * CELL + CELL / 2 + off, 6);
      }
    }
    const s = this.ctl.selected;
    if (s) o.lineStyle(2, 0x56ccf2, 0.9).strokeRect(s.x * CELL, s.y * CELL, CELL, CELL);
    return label;
  }
}

function distToSegment(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const vx = bx - ax, vy = by - ay;
  const t = Math.max(0, Math.min(1, ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy || 1)));
  return Math.hypot(px - (ax + t * vx), py - (ay + t * vy));
}
