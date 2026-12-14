/** Stage 1: extraction (producers that need no power, e.g. coal mines) and generators taking coal. */
import { BUILDINGS } from '../config';
import { needsPower } from '../entities';
import type { Layout } from '../layout';
import type { World } from '../world';
import { advanceCycle } from './machines';

export function stageGeneration(w: World, layout: Layout): void {
  for (const m of layout.machines) {
    const def = BUILDINGS[m.type];
    if (def.output && !needsPower(m.type)) {
      // Extractors need no power, so they run before the networks are balanced.
      advanceCycle(w, m, 1, () => [w.newItem(def.output!)]);
    } else if (isBurner(m.type) && m.burn <= 0 && m.input.length > 0) {
      // A generator burns one piece of input for `cycleTicks`, supplying power meanwhile.
      m.input.shift();
      m.burn = def.cycleTicks;
    }
  }
}

/** Buildings that supply power by burning their input (generators). */
export function isBurner(type: keyof typeof BUILDINGS): boolean {
  return BUILDINGS[type].supplies?.unit === 'MW';
}
