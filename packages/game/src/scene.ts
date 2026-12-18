import Phaser from 'phaser';
import type { Controller } from './controller';
import { MapInput } from './input';
import { OverlayRenderer } from './render/overlay-renderer';
import { ShipPops } from './render/ship-pops';
import { CELL } from './render/style';
import { WorldRenderer } from './render/world-renderer';
import { mountZoomControls } from './ui/zoom-controls';

export { CELL } from './render/style';

/** The Phaser scene: wires input and the renderers to the controller. Holds no game logic. */
export class GameScene extends Phaser.Scene {
  private ctl!: Controller;
  private input2!: MapInput;
  private world!: WorldRenderer;
  private overlay!: OverlayRenderer;
  private pops!: ShipPops;

  constructor() {
    super('game');
  }

  init(data: { controller: Controller }): void {
    this.ctl = data.controller;
  }

  create(): void {
    const { width, height } = this.ctl.sim.state;
    const cam = this.cameras.main;
    cam.setBackgroundColor('#c4aa80');
    cam.setBounds(-CELL * 8, -CELL * 8, width * CELL + CELL * 16, height * CELL + CELL * 16);
    cam.setZoom(1.2);
    cam.centerOn(14 * CELL, 9 * CELL);
    this.world = new WorldRenderer(this, this.ctl);
    this.overlay = new OverlayRenderer(this, this.ctl);
    this.pops = new ShipPops(this, this.ctl);
    this.input2 = new MapInput(this, this.ctl);
    mountZoomControls(this.game.canvas.parentElement!, this.input2);
  }

  override update(_time: number, delta: number): void {
    this.ctl.update(delta);
    this.input2.panKeys(delta);
    this.input2.update(delta);
    this.world.draw();
    this.overlay.draw();
    this.pops.draw();
  }
}
