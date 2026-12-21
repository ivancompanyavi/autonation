import Phaser from 'phaser';
import { initSim } from '@autonation/sim';
import '@fontsource/caveat/400.css';
import '@fontsource/caveat/700.css';
import '@fontsource/patrick-hand/400.css';
import { Controller } from './controller';
import { watchLayout } from './layout';
import { GameScene } from './scene';
import { mountUI } from './ui';

// Every game rule runs in the Rust sim, compiled to WebAssembly: load it first.
await initSim();

// Set the layout first, so the panels mount into the right one.
watchLayout();
const controller = new Controller();
controller.say('Welcome to Autonation. Investors want AI.');
if (matchMedia('(pointer: coarse)').matches)
  controller.say('On touch: tap to use a tool, drag to pan, pinch to zoom (or the + − buttons). Rotate and Undo are at the start of the tool bar.');
mountUI(controller);

const parent = document.getElementById('game')!;
const game = new Phaser.Game({
  type: Phaser.AUTO,
  parent,
  backgroundColor: '#c4aa80',
  scale: { mode: Phaser.Scale.RESIZE, width: parent.clientWidth, height: parent.clientHeight },
  scene: [],
  render: { antialias: true },
});
// Map labels are canvas text: wait for the handwritten fonts so they are not drawn in a fallback face.
void Promise.all([document.fonts.load('700 16px Caveat'), document.fonts.load('16px "Patrick Hand"')])
  .catch(() => undefined)
  .then(() => game.scene.add('game', GameScene, true, { controller }));

// Expose for debugging in the console.
(window as unknown as { autonation: unknown }).autonation = { controller, game };
