/**
 * Pointer and pan-key input on the map: turns clicks and drags into controller calls.
 * Touch: one finger uses the tool (with Inspect it pans), two fingers pan and pinch-zoom.
 */
import Phaser from 'phaser';
import { DX, DY, isLine, type Dir } from '@autonation/sim';
import type { Cell, Controller, Layer } from './controller';
import { CELL, LINE_OFFSET, distToSegment } from './render/style';

export class MapInput {
  private dragging: { x: number; y: number } | null = null;
  private panning: { x: number; y: number; sx: number; sy: number } | null = null;
  private lastPainted: string | null = null;
  /** A touch that has not yet become a tap, a drag or a pinch. */
  private pendingTouch: { x: number; y: number; cell: Cell | null } | null = null;
  private pinch: { worldX: number; worldY: number; dist: number; zoom: number } | null = null;
  /** After a pinch, ignore the remaining finger until every finger is lifted. */
  private touchCancelled = false;

  constructor(
    private readonly scene: Phaser.Scene,
    private readonly ctl: Controller,
  ) {
    const cam = scene.cameras.main;
    scene.input.mouse?.disableContextMenu();
    scene.input.addPointer(1);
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
    scene.input.on('wheel', (_p: Phaser.Input.Pointer, _o: unknown, _dx: number, dy: number) => {
      cam.setZoom(Phaser.Math.Clamp(cam.zoom * (dy > 0 ? 0.9 : 1.1), 0.4, 3));
    });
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

  // ------------------------------------------------------------------ touch

  private touches(): Phaser.Input.Pointer[] {
    return this.scene.input.manager.pointers.filter((q) => q.isDown && q.wasTouch);
  }

  private onTouchDown(p: Phaser.Input.Pointer): void {
    if (this.touchCancelled) return;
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
      if (a && b) this.updatePinch(a, b);
      return;
    }
    if (this.touchCancelled) return;
    const pending = this.pendingTouch;
    if (pending) {
      if (Math.hypot(p.x - pending.x, p.y - pending.y) < 10) return;
      this.pendingTouch = null;
      if (this.ctl.tool.kind === 'inspect') {
        // With Inspect, one finger pans the map.
        const cam = this.scene.cameras.main;
        this.panning = { x: pending.x, y: pending.y, sx: cam.scrollX, sy: cam.scrollY };
      } else if (pending.cell) {
        this.press(pending.cell, false);
      }
    }
    this.onMove(p);
  }

  /** Returns true when the lift should end the gesture like a mouse button release. */
  private onTouchUp(): boolean {
    const left = this.touches().length;
    if (this.pinch || this.touchCancelled) {
      this.pinch = null;
      this.touchCancelled = left > 0;
      return false;
    }
    if (this.pendingTouch) {
      // A tap: use the tool once.
      if (this.pendingTouch.cell) this.press(this.pendingTouch.cell, false);
      this.pendingTouch = null;
    }
    return true;
  }

  private startPinch(a: Phaser.Input.Pointer, b: Phaser.Input.Pointer): void {
    const cam = this.scene.cameras.main;
    const mid = cam.getWorldPoint((a.x + b.x) / 2, (a.y + b.y) / 2);
    this.pinch = { worldX: mid.x, worldY: mid.y, dist: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)), zoom: cam.zoom };
    this.touchCancelled = true;
  }

  /** Zooms by the change in finger distance and keeps the world point under the fingers there. */
  private updatePinch(a: Phaser.Input.Pointer, b: Phaser.Input.Pointer): void {
    const pinch = this.pinch!;
    const cam = this.scene.cameras.main;
    const zoom = Phaser.Math.Clamp((pinch.zoom * Math.hypot(a.x - b.x, a.y - b.y)) / pinch.dist, 0.4, 3);
    cam.setZoom(zoom);
    const mx = (a.x + b.x) / 2;
    const my = (a.y + b.y) / 2;
    cam.scrollX = pinch.worldX - cam.width / 2 - (mx - cam.width / 2) / zoom;
    cam.scrollY = pinch.worldY - cam.height / 2 - (my - cam.height / 2) / zoom;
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
