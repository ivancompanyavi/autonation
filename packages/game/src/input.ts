/**
 * Pointer and pan-key input on the map: turns clicks and drags into controller calls.
 * Touch: a tap uses the tool. A one-finger drag paints with tools that paint (belts, lines,
 * Remove, Clear jam, Move) and pans with every other tool. Two fingers pan and pinch-zoom;
 * lifting one keeps panning with the other, and a flick keeps the map gliding.
 * Mouse: the wheel (or a trackpad pinch) zooms towards the pointer.
 */
import Phaser from 'phaser';
import { DX, DY, isLine, sizeOf, type Dir } from '@autonation/sim';
import type { Cell, Controller, Layer } from './controller';
import { CELL, LINE_OFFSET, distToSegment } from './render/style';

const MIN_ZOOM = 0.3;
const MAX_ZOOM = 3;
/** How far (screen px) a finger may move and still count as a tap. */
const TAP_SLOP = 10;
/** Flick speed is measured over the last this many ms of the drag. */
const FLING_WINDOW_MS = 80;
/** Slowest flick (screen px per ms) that still glides. */
const FLING_MIN_SPEED = 0.3;
/** Fraction of glide speed kept after each ms. */
const GLIDE_DECAY_PER_MS = 0.995;
/** Empty cells kept around the built area when fitting it in view. */
const FIT_MARGIN = 2;

export class MapInput {
  private dragging: { x: number; y: number } | null = null;
  private panning: { x: number; y: number; sx: number; sy: number } | null = null;
  private lastPainted: string | null = null;
  /** A touch that has not yet become a tap, a drag or a pinch. */
  private pendingTouch: { x: number; y: number; cell: Cell | null } | null = null;
  private pinch: { worldX: number; worldY: number; dist: number; zoom: number } | null = null;
  /** Recent finger positions while panning by touch, to measure a flick. */
  private trail: { x: number; y: number; t: number }[] = [];
  /** Glide after a flick, in screen pixels per millisecond. */
  private glide: { vx: number; vy: number } | null = null;

  constructor(
    private readonly scene: Phaser.Scene,
    private readonly ctl: Controller,
  ) {
    const cam = scene.cameras.main;
    scene.input.mouse?.disableContextMenu();
    scene.input.addPointer(1);
    // Runs before Phaser sees a new touch: frees pointers whose lift Phaser never saw.
    const sync = (ev: TouchEvent) => this.dropStaleTouches(ev);
    window.addEventListener('touchstart', sync, { capture: true, passive: true });
    scene.events.once('shutdown', () => window.removeEventListener('touchstart', sync, { capture: true }));
    scene.input.on('pointermove', (p: Phaser.Input.Pointer) => (p.wasTouch ? this.onTouchMove(p) : this.onMove(p)));
    scene.input.on('pointerdown', (p: Phaser.Input.Pointer) => (p.wasTouch ? this.onTouchDown(p) : this.onDown(p)));
    scene.input.on('pointerup', (p: Phaser.Input.Pointer) => {
      if (p.wasTouch && !this.onTouchUp()) return;
      this.ctl.endGesture();
      if (this.ctl.tool.kind === 'move' && !this.panning) this.ctl.moveRelease();
      this.dragging = null;
      this.panning = null;
      this.lastPainted = null;
    });
    scene.input.on('wheel', (p: Phaser.Input.Pointer, _o: unknown, _dx: number, dy: number) => {
      this.glide = null;
      // A trackpad pinch arrives as a wheel with Ctrl held and small deltas: zoom smoothly.
      const pinchLike = (p.event as WheelEvent | undefined)?.ctrlKey;
      const factor = pinchLike ? Math.exp(-dy * 0.01) : dy > 0 ? 0.9 : 1.1;
      this.zoomAt(p.x, p.y, cam.zoom * factor);
    });
  }

  /** Sets the zoom while keeping the world point under screen point (sx, sy) where it is. */
  zoomAt(sx: number, sy: number, zoom: number): void {
    const cam = this.scene.cameras.main;
    const before = cam.getWorldPoint(sx, sy);
    const z = Phaser.Math.Clamp(zoom, MIN_ZOOM, MAX_ZOOM);
    cam.setZoom(z);
    cam.scrollX = before.x - cam.width / 2 - (sx - cam.width / 2) / z;
    cam.scrollY = before.y - cam.height / 2 - (sy - cam.height / 2) / z;
  }

  /** Zooms in (factor > 1) or out around the centre of the view, for the on-screen buttons. */
  zoomBy(factor: number): void {
    const cam = this.scene.cameras.main;
    this.glide = null;
    this.zoomAt(cam.width / 2, cam.height / 2, cam.zoom * factor);
  }

  /** Zooms and centres on everything built so far (the whole map when nothing is built yet). */
  fitMap(): void {
    const cam = this.scene.cameras.main;
    const { width, height, entities } = this.ctl.sim.state;
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const e of Object.values(entities)) {
      const size = sizeOf(e.type);
      x0 = Math.min(x0, e.x);
      y0 = Math.min(y0, e.y);
      x1 = Math.max(x1, e.x + size);
      y1 = Math.max(y1, e.y + size);
    }
    if (x0 === Infinity) (x0 = 0), (y0 = 0), (x1 = width), (y1 = height);
    const w = (x1 - x0 + FIT_MARGIN * 2) * CELL;
    const h = (y1 - y0 + FIT_MARGIN * 2) * CELL;
    this.glide = null;
    cam.setZoom(Phaser.Math.Clamp(Math.min(cam.width / w, cam.height / h), MIN_ZOOM, MAX_ZOOM));
    cam.centerOn(((x0 + x1) / 2) * CELL, ((y0 + y1) / 2) * CELL);
  }

  private cellAt(p: Phaser.Input.Pointer): Cell | null {
    const wp = this.scene.cameras.main.getWorldPoint(p.x, p.y);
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
    this.glide = null;
    if (p.middleButtonDown() || (p.leftButtonDown() && this.scene.input.keyboard?.checkDown(this.scene.input.keyboard.addKey('SPACE')))) {
      const cam = this.scene.cameras.main;
      this.panning = { x: p.x, y: p.y, sx: cam.scrollX, sy: cam.scrollY };
      return;
    }
    const c = this.cellAt(p);
    if (c) this.press(c, p.rightButtonDown());
  }

  /** Starts a tool use on cell c: a click, or the start of a drag. */
  private press(c: Cell, right: boolean): void {
    this.ctl.beginGesture();
    if (this.ctl.tool.kind === 'place' && right) {
      // Right-click while building leaves building mode instead of removing.
      this.ctl.setTool({ kind: 'inspect' });
      return;
    }
    if (this.ctl.tool.kind === 'move') {
      if (right) this.ctl.clearSelection();
      else this.ctl.movePress(c.x, c.y);
      return;
    }
    this.ctl.click(c.x, c.y, right, c.layer);
    this.dragging = c;
    this.lastPainted = `${c.x},${c.y}`;
  }

  private onMove(p: Phaser.Input.Pointer): void {
    if (this.panning) {
      const cam = this.scene.cameras.main;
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
    // A fast drag can skip cells between two events: paint every cell on the way, one step at a time.
    const right = p.rightButtonDown();
    while (this.dragging && (this.dragging.x !== c.x || this.dragging.y !== c.y)) {
      const dx = c.x - this.dragging.x;
      const dy = c.y - this.dragging.y;
      const next: Cell =
        Math.abs(dx) >= Math.abs(dy)
          ? { x: this.dragging.x + Math.sign(dx), y: this.dragging.y, layer: c.layer }
          : { x: this.dragging.x, y: this.dragging.y + Math.sign(dy), layer: c.layer };
      this.paintStep(next.x === c.x && next.y === c.y ? c : next, right);
    }
  }

  /** Paints one cell next to the last one painted in a drag. */
  private paintStep(c: Cell, right: boolean): void {
    const key = `${c.x},${c.y}`;
    if (key === this.lastPainted) return;
    const tool = this.ctl.tool;
    // Dragging paints belts and lines; belts face the drag direction.
    if (right) {
      this.ctl.click(c.x, c.y, true, c.layer);
    } else if (tool.kind === 'place' && (tool.type === 'belt' || isLine(tool.type))) {
      const dx = c.x - this.dragging!.x;
      const dy = c.y - this.dragging!.y;
      if (tool.type === 'belt' && Math.abs(dx) + Math.abs(dy) === 1) {
        const dir: Dir = dx === 1 ? 1 : dx === -1 ? 3 : dy === 1 ? 2 : 0;
        this.ctl.dir = dir;
        // Re-place the previous belt facing the new direction instead of rotating blindly.
        this.ctl.act({ kind: 'remove', ...this.dragging!, layer: 'building' });
        this.ctl.act({ kind: 'place', type: 'belt', ...this.dragging!, dir, ...this.ctl.layTier('belt') });
      }
      this.ctl.click(c.x, c.y, false);
    } else if (tool.kind === 'remove' || tool.kind === 'clearJam' || tool.kind === 'upgrade') {
      this.ctl.click(c.x, c.y, false, c.layer);
    }
    this.dragging = c;
    this.lastPainted = key;
  }

  // ------------------------------------------------------------------ touch

  private touches(): Phaser.Input.Pointer[] {
    return this.scene.input.manager.pointers.filter((q) => q.isDown && q.wasTouch);
  }

  /** Whether a one-finger drag with the current tool paints (true) or pans the map (false). */
  private dragPaints(): boolean {
    const tool = this.ctl.tool;
    if (tool.kind === 'place') return tool.type === 'belt' || isLine(tool.type);
    return tool.kind === 'remove' || tool.kind === 'clearJam' || tool.kind === 'upgrade' || tool.kind === 'move';
  }

  /**
   * A finger lifted from a part of the page that was rebuilt while it was down (a panel or window
   * redrawn under the finger) never reports its lift to Phaser, so Phaser thinks it is still down.
   * That ghost finger turns every later tap into a pinch and, with two ghosts, Phaser has no free
   * pointer left. On each new touch, drop every pointer the browser no longer lists as touching.
   */
  private dropStaleTouches(ev: TouchEvent): void {
    const live = new Set(Array.from(ev.touches, (t) => t.identifier));
    let dropped = false;
    for (const q of this.scene.input.manager.pointers) {
      if (!q.active || !q.wasTouch || live.has(q.identifier)) continue;
      q.active = false;
      q.isDown = false;
      q.primaryDown = false;
      q.buttons = 0;
      dropped = true;
    }
    if (dropped && this.touches().length === 0) {
      if (this.dragging || this.pinch || this.panning) this.ctl.endGesture();
      this.pendingTouch = null;
      this.pinch = null;
      this.panning = null;
      this.dragging = null;
      this.lastPainted = null;
    }
  }

  private onTouchDown(p: Phaser.Input.Pointer): void {
    this.glide = null;
    const fingers = this.touches();
    if (fingers.length >= 2) {
      // A second finger turns whatever the first one started into a pinch.
      this.pendingTouch = null;
      this.dragging = null;
      this.panning = null;
      this.ctl.endGesture();
      if (this.ctl.tool.kind === 'move') this.ctl.moveRelease();
      this.startPinch(fingers[0]!, fingers[1]!);
      return;
    }
    // Wait to see whether this is a tap, a drag or the start of a pinch.
    this.pendingTouch = { x: p.x, y: p.y, cell: this.cellAt(p) };
    this.ctl.hover = this.pendingTouch.cell;
  }

  private onTouchMove(p: Phaser.Input.Pointer): void {
    if (this.pinch) {
      const [a, b] = this.touches();
      if (a && b) {
        this.updatePinch(a, b);
        this.track((a.x + b.x) / 2, (a.y + b.y) / 2);
      }
      return;
    }
    const pending = this.pendingTouch;
    if (pending) {
      if (Math.hypot(p.x - pending.x, p.y - pending.y) < TAP_SLOP) return;
      this.pendingTouch = null;
      if (!this.dragPaints()) this.startPan(pending.x, pending.y);
      else if (pending.cell) this.press(pending.cell, false);
    }
    if (this.panning) this.track(p.x, p.y);
    this.onMove(p);
  }

  /** Returns true when the lift should end the gesture like a mouse button release. */
  private onTouchUp(): boolean {
    const left = this.touches();
    if (this.pinch) {
      this.pinch = null;
      // The finger still down carries on panning, so the map never sticks.
      if (left.length === 1) this.startPan(left[0]!.x, left[0]!.y);
      else this.fling();
      return false;
    }
    if (left.length > 0) return false;
    if (this.pendingTouch) {
      // A tap: use the tool once.
      if (this.pendingTouch.cell) this.press(this.pendingTouch.cell, false);
      this.pendingTouch = null;
    }
    if (this.panning) this.fling();
    return true;
  }

  private startPan(x: number, y: number): void {
    const cam = this.scene.cameras.main;
    this.panning = { x, y, sx: cam.scrollX, sy: cam.scrollY };
    this.trail = [];
    this.track(x, y);
  }

  private track(x: number, y: number): void {
    const t = performance.now();
    this.trail.push({ x, y, t });
    while (this.trail.length > 2 && t - this.trail[0]!.t > FLING_WINDOW_MS) this.trail.shift();
  }

  /** If the fingers were still moving when lifted, keep the map gliding. */
  private fling(): void {
    const first = this.trail[0];
    const last = this.trail[this.trail.length - 1];
    this.trail = [];
    if (!first || !last || performance.now() - last.t > FLING_WINDOW_MS) return;
    const dt = Math.max(1, last.t - first.t);
    const vx = (last.x - first.x) / dt;
    const vy = (last.y - first.y) / dt;
    if (Math.hypot(vx, vy) > FLING_MIN_SPEED) this.glide = { vx, vy };
  }

  private startPinch(a: Phaser.Input.Pointer, b: Phaser.Input.Pointer): void {
    const cam = this.scene.cameras.main;
    const mid = cam.getWorldPoint((a.x + b.x) / 2, (a.y + b.y) / 2);
    this.pinch = { worldX: mid.x, worldY: mid.y, dist: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)), zoom: cam.zoom };
    this.trail = [];
  }

  /** Zooms by the change in finger distance and keeps the world point under the fingers there. */
  private updatePinch(a: Phaser.Input.Pointer, b: Phaser.Input.Pointer): void {
    const pinch = this.pinch!;
    const cam = this.scene.cameras.main;
    const zoom = Phaser.Math.Clamp((pinch.zoom * Math.hypot(a.x - b.x, a.y - b.y)) / pinch.dist, MIN_ZOOM, MAX_ZOOM);
    cam.setZoom(zoom);
    const mx = (a.x + b.x) / 2;
    const my = (a.y + b.y) / 2;
    cam.scrollX = pinch.worldX - cam.width / 2 - (mx - cam.width / 2) / zoom;
    cam.scrollY = pinch.worldY - cam.height / 2 - (my - cam.height / 2) / zoom;
  }

  /** Per-frame camera motion: the glide after a flick. */
  update(delta: number): void {
    if (!this.glide) return;
    const cam = this.scene.cameras.main;
    const sx = cam.scrollX;
    const sy = cam.scrollY;
    cam.scrollX -= (this.glide.vx * delta) / cam.zoom;
    cam.scrollY -= (this.glide.vy * delta) / cam.zoom;
    const decay = Math.pow(GLIDE_DECAY_PER_MS, delta);
    this.glide.vx *= decay;
    this.glide.vy *= decay;
    // Stop when slow, or when the camera bounds stop the map.
    if (Math.hypot(this.glide.vx, this.glide.vy) < 0.02 || (cam.scrollX === sx && cam.scrollY === sy)) this.glide = null;
  }

  panKeys(delta: number): void {
    const kb = this.scene.input.keyboard;
    if (!kb) return;
    const cam = this.scene.cameras.main;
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
}
