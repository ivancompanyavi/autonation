/**
 * The payoff when a feature ships: a "+$" note floats up from that shipping dock and fades. Reads the
 * sim's counters only; the dollar amount comes from the sim's company view.
 */
import Phaser from 'phaser';
import { companyView, type MachineEntity, type Sim } from '@autonation/sim';
import type { Controller } from '../controller';
import { money } from '../ui/format';
import { playShip } from '../sound';
import { CELL, HAND_FONT } from './style';

/** At most this many notes on screen; at 8× speed the rest only ring the till. */
const MAX_POPS = 12;

export class ShipPops {
  private seen = new Map<number, number>();
  private sim: Sim | null = null;
  private live = 0;

  constructor(
    private readonly scene: Phaser.Scene,
    private readonly ctl: Controller,
  ) {}

  draw(): void {
    const sim = this.ctl.sim;
    const fresh = sim !== this.sim;
    this.sim = sim;
    if (fresh) this.seen.clear();
    const value = money(companyView(sim).featureValue);
    for (const e of Object.values(sim.state.entities)) {
      if (e.type !== 'shipIt') continue;
      const m = e as MachineEntity;
      const n = m.flow?.in.feature ?? 0;
      const before = this.seen.get(m.id);
      this.seen.set(m.id, n);
      if (fresh || before === undefined || n <= before) continue;
      playShip();
      this.pop(m, `+${value}`);
    }
  }

  private pop(m: MachineEntity, text: string): void {
    if (this.live >= MAX_POPS) return;
    this.live++;
    const x = m.x * CELL + CELL;
    const y = m.y * CELL;
    const t = this.scene.add
      .text(x, y, text, { fontFamily: HAND_FONT, fontSize: '20px', fontStyle: 'bold', color: '#1f8a3c', stroke: '#fffaf0', strokeThickness: 4 })
      .setOrigin(0.5, 1)
      .setDepth(50);
    this.scene.tweens.add({
      targets: t,
      y: y - CELL * 1.4,
      alpha: 0,
      duration: 1100,
      ease: 'Cubic.easeOut',
      onComplete: () => {
        t.destroy();
        this.live--;
      },
    });
  }
}
