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
import * as sk from './sketch';
import { BLUE_INK, INK, PENCIL, RED_INK } from './sketch';
import { CELL, COLORS, LABELS, LABEL_STYLE, LINE_OFFSET, cablePort, isCablePort, itemPort } from './style';

const OK_INK = 0x1f8a3c;
const WARN_INK = 0xe8890c;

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
      .text(0, 0, '', { ...LABEL_STYLE, fontSize: '15px', color: '#5a5650' })
      .setLineSpacing(-6)
      .setOrigin(0.5)
      .setDepth(11)
      .setResolution(5)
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
        // A sticky note not stuck down yet: pale, hatched, with a dashed-looking pencil outline.
        sk.markerFill(o, x + 3, y + 3, w - 6, w - 6, 77, fits ? COLORS[tool.type] ?? 0xdddddd : 0xff8a8a, fits ? 0.55 : 0.4);
        sk.hatch(o, x + 4, y + 4, w - 8, w - 8, 78, fits ? PENCIL : RED_INK, 0.25, 5);
        sk.rect(o, x + 3, y + 3, w - 6, w - 6, 79, { width: 1.6, color: fits ? PENCIL : RED_INK, alpha: 0.9, rough: 1.5 });
        const ghost = { type: tool.type, x: h.x, y: h.y, dir: this.ctl.dir } as MachineEntity;
        for (const p of describePorts(this.ctl.sim, ghost)) {
          if (isCablePort(p)) cablePort(o, p);
          else itemPort(o, p);
        }
        label = (LABELS[tool.type] ?? tool.type) + (isAgent(tool.type) ? `\n${this.ctl.model}` : '');
        this.ghostLabel.setPosition(x + w / 2, y + w / 2);
      } else {
        sk.hatch(o, x + 1, y + 1, w - 2, w - 2, 80, fits ? PENCIL : RED_INK, 0.3, 4);
        sk.rect(o, x + 1, y + 1, w - 2, w - 2, 81, { width: 1.3, color: fits ? PENCIL : RED_INK, alpha: 0.9, rough: 1 });
        if (tool.type === 'belt') {
          const d = this.ctl.dir;
          const cx = x + CELL / 2;
          const cy = y + CELL / 2;
          const tx = cx + DX[d] * CELL * 0.42, ty = cy + DY[d] * CELL * 0.42;
          sk.line(o, cx - DX[d] * CELL * 0.3, cy - DY[d] * CELL * 0.3, tx, ty, 82, { width: 2, color: INK });
          sk.polyline(o, [[tx - DX[d] * 6 - DY[d] * 6, ty - DY[d] * 6 + DX[d] * 6], [tx, ty], [tx - DX[d] * 6 + DY[d] * 6, ty - DY[d] * 6 - DX[d] * 6]], 83, { width: 2, color: INK });
        }
      }
    } else {
      const color = tool.kind === 'remove' ? RED_INK : tool.kind === 'inspect' ? INK : WARN_INK;
      sk.rect(o, h.x * CELL + 1, h.y * CELL + 1, CELL - 2, CELL - 2, 84, { width: 1.6, color, alpha: 0.85, rough: 1.2 });
      if (tool.kind === 'remove') {
        sk.line(o, h.x * CELL + 6, h.y * CELL + 6, h.x * CELL + CELL - 6, h.y * CELL + CELL - 6, 85, { width: 2, color });
        sk.line(o, h.x * CELL + CELL - 6, h.y * CELL + 6, h.x * CELL + 6, h.y * CELL + CELL - 6, 86, { width: 2, color });
      }
      // Ring the line the pointer is on, so it is clear which one a click removes or inspects.
      if (h.layer === 'powerLine' || h.layer === 'computeLine') {
        const off = LINE_OFFSET[h.layer];
        sk.ellipse(o, h.x * CELL + CELL / 2 + off, h.y * CELL + CELL / 2 + off, 6.5, 6.5, 87, { width: 1.6, color });
      }
    }
    const s = this.ctl.selected;
    if (s) sk.rect(o, s.x * CELL, s.y * CELL, CELL, CELL, 88, { width: 1.8, color: BLUE_INK, alpha: 0.9, rough: 1.4 });
    return label;
  }

  /** Selection box, and a ghost of the selection where it would land while dragging. */
  private drawMoveOverlay(): void {
    const o = this.overlay;
    const ctl = this.ctl;
    const s = ctl.selection;
    const h = ctl.hover;
    if (!s) {
      if (h) sk.rect(o, h.x * CELL + 1, h.y * CELL + 1, CELL - 2, CELL - 2, 89, { width: 1.5, color: BLUE_INK, alpha: 0.6, rough: 1.2 });
      return;
    }
    const ids = ctl.selectedIds();
    const ents = ids.map((id) => ctl.sim.state.entities[id]!);
    // Highlight what is selected.
    for (const e of ents) {
      const size = sizeOf(e.type);
      sk.hatch(o, e.x * CELL + 1, e.y * CELL + 1, size * CELL - 2, size * CELL - 2, e.id, BLUE_INK, isLine(e.type) ? 0.2 : 0.35, 4);
    }
    sk.rect(o, s.x0 * CELL, s.y0 * CELL, (s.x1 - s.x0 + 1) * CELL, (s.y1 - s.y0 + 1) * CELL, 90, { width: 1.8, color: BLUE_INK, rough: 2 });
    const g = ctl.grab;
    if (g && (g.dx || g.dy)) {
      // Dry-run the move (cached per offset) to preview the belts and lines auto-reconnect would lay.
      const key = `${s.x0},${s.y0},${s.x1},${s.y1},${g.dx},${g.dy},${ctl.sim.state.nextId}`;
      if (this.preview?.key !== key) this.preview = { key, ...ctl.sim.previewMove(s.x0, s.y0, s.x1, s.y1, g.dx, g.dy) };
      const { ok, added, failed } = this.preview;
      const color = ok ? OK_INK : RED_INK;
      for (const e of added) {
        const cx = e.x * CELL + CELL / 2;
        const cy = e.y * CELL + CELL / 2;
        if (e.type === 'belt') {
          sk.hatch(o, e.x * CELL + 3, e.y * CELL + 3, CELL - 6, CELL - 6, e.x * 97 + e.y, WARN_INK, 0.35, 4);
          sk.line(o, cx - DX[e.dir] * 8, cy - DY[e.dir] * 8, cx + DX[e.dir] * 10, cy + DY[e.dir] * 10, e.x * 31 + e.y, { width: 2, color: WARN_INK });
        } else {
          o.fillStyle(e.type === 'powerLine' ? 0xe0a800 : BLUE_INK, 0.8).fillCircle(cx + (e.type === 'powerLine' ? -5 : 5), cy + (e.type === 'powerLine' ? -5 : 5), 3);
        }
      }
      if (failed) sk.rect(o, (s.x0 + g.dx) * CELL - 3, (s.y0 + g.dy) * CELL - 3, (s.x1 - s.x0 + 1) * CELL + 6, (s.y1 - s.y0 + 1) * CELL + 6, 91, { width: 2, color: WARN_INK, rough: 2 });
      for (const e of ents) {
        const size = sizeOf(e.type);
        const x = (e.x + g.dx) * CELL;
        const y = (e.y + g.dy) * CELL;
        sk.hatch(o, x + 1, y + 1, size * CELL - 2, size * CELL - 2, e.id + 5, color, isLine(e.type) ? 0.2 : 0.4, 4);
        if (!isLine(e.type) && e.type !== 'belt') sk.rect(o, x + 2, y + 2, size * CELL - 4, size * CELL - 4, e.id, { width: 1.5, color, rough: 1.2 });
      }
    }
  }
}
