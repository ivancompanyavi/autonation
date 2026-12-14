/** Pointer and pan-key input on the map: turns clicks and drags into controller calls. */
import Phaser from 'phaser';
import { DX, DY, isLine, type Dir } from '@autonation/sim';
import type { Cell, Controller, Layer } from './controller';
import { CELL, LINE_OFFSET, distToSegment } from './render/style';

export class MapInput {
  private dragging: { x: number; y: number } | null = null;
  private panning: { x: number; y: number; sx: number; sy: number } | null = null;
  private lastPainted: string | null = null;

  constructor(
    private readonly scene: Phaser.Scene,
    private readonly ctl: Controller,
  ) {
    const cam = scene.cameras.main;
    scene.input.mouse?.disableContextMenu();
    scene.input.on('pointermove', (p: Phaser.Input.Pointer) => this.onMove(p));
    scene.input.on('pointerdown', (p: Phaser.Input.Pointer) => this.onDown(p));
    scene.input.on('pointerup', () => {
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
