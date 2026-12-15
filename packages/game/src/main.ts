import Phaser from 'phaser';
import { Controller } from './controller';
import { GameScene } from './scene';
import { mountUI } from './ui';

const controller = new Controller();
controller.say('Welcome to Autonation. Investors want AI. Start with a coal mine, or press "Sample line".');
if (matchMedia('(pointer: coarse)').matches)
  controller.say('On touch: tap to use a tool, drag to pan, pinch to zoom (or the + − buttons). Rotate and Undo are at the start of the tool bar.');
mountUI(controller);

const parent = document.getElementById('game')!;
const game = new Phaser.Game({
  type: Phaser.AUTO,
  parent,
  backgroundColor: '#101216',
  scale: { mode: Phaser.Scale.RESIZE, width: parent.clientWidth, height: parent.clientHeight },
  scene: [],
  render: { antialias: true },
});
game.scene.add('game', GameScene, true, { controller });

// Expose for debugging in the console.
(window as unknown as { autonation: unknown }).autonation = { controller, game };
