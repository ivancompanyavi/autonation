/** Draws what the current tool shows under the pointer: hover boxes, build ghosts, move ghosts. */
import Phaser from 'phaser';
import {
  DX,
  DY,
  describePorts,
  isAgent,
  isLine,
  sizeOf,
  type Entity,
  type MachineEntity,
} from '@autonation/sim';
import type { Controller } from '../controller';
import { CELL, COLORS, LABELS, LINE_OFFSET, cablePort, isCablePort, itemPort } from './style';

export class OverlayRenderer {
  private readonly overlay: Phaser.GameObjects.Graphics;
  /** Name on the ghost of the building being placed. */
  private readonly ghostLabel: Phaser.GameObjects.Text;
  private preview: { key: string; ok: boolean; added: Entity[]; failed: boolean } | null = null;

  constructor(
    scene: Phaser.Scene,
    private readonly ctl: Controller,
  ) {
    this.overlay = scene.add.graphics().setDepth(10);
    this.ghostLabel = scene.add
      .text(0, 0, '', { fontFamily: 'system-ui, sans-serif', fontSize: '9px', color: '#e8eaf0', align: 'center' })
      .setOrigin(0.5)
      .setDepth(11)
      .setResolution(3)
      .setVisible(false);
  }

  draw(): void {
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
          if (isCablePort(p)) cablePort(o, p);
          else itemPort(o, p);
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
}
