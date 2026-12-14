/** Stage 1: extraction (coal mines) and generators starting to burn coal. */
import { GENERATOR } from '../config';
import type { Layout } from '../layout';
import type { World } from '../world';
import { advanceCycle } from './machines';

export function stageGeneration(w: World, layout: Layout): void {
  for (const m of layout.machines) {
    if (m.type === 'coalMine') {
      // Extractors need no power.
      advanceCycle(w, m, 1, () => [w.newItem('coal')]);
    } else if (m.type === 'generator') {
      if (m.burn <= 0 && m.input.length > 0) {
        m.input.shift();
        m.burn = GENERATOR.burnTicks;
      }
    }
  }
}
