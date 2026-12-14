/** Stage 4: agents, data mines and assemblers run their cycles and push items out of their ports. */
import { getModel, type ModelId } from '../config';
import { cycleTicks, inputPerCycle } from '../entities';
import { opposite } from '../grid';
import type { Layout } from '../layout';
import { nextRandom } from '../rng';
import type { BeltEntity, Item, MachineEntity } from '../types';
import type { World } from '../world';

export function stageMachines(w: World, layout: Layout): void {
  for (const m of layout.machines) {
    switch (m.type) {
      case 'dataMine':
        advanceCycle(w, m, w.speedOf(m), () => [w.newItem('data')]);
        break;
      case 'coder':
        advanceCycle(w, m, w.speedOf(m), () => [codeBlock(w, m.model!)]);
        break;
      case 'reviewer':
        advanceCycle(w, m, w.speedOf(m), (consumed) => {
          const block = consumed[0]!;
          if (reviewerRejects(m.model!, block)) {
            w.state.stats.rejected++;
            m.rejects.push(block);
            return [];
          }
          return [{ ...block, validated: true }];
        });
        break;
      case 'assembler':
        advanceCycle(w, m, w.speedOf(m), () => [w.newItem('feature')]);
        break;
    }
  }
  for (const m of layout.machines) {
    pushOut(w, m, m.output, 'out', layout, null);
    if (m.type === 'reviewer') pushOut(w, m, m.rejects, 'reject', layout, 'reject');
  }
}

export function codeBlock(w: World, model: ModelId): Item {
  const def = getModel(model);
  const r = nextRandom(w.state);
  const defective = r < def.defectRate + def.fakeGreenRate;
  const fakeGreen = defective && r >= def.defectRate;
  if (defective) w.state.stats.defectiveProduced++;
  if (fakeGreen) w.state.stats.fakeGreenProduced++;
  return w.newItem('code', {
    model,
    ...(defective ? { defective: true } : {}),
    ...(fakeGreen ? { fakeGreen: true } : {}),
  });
}

/**
 * A reviewer rejects every normal defective block. It rejects a fake-green block
 * only when its model differs from the model of the coder that made it.
 */
export function reviewerRejects(reviewerModel: ModelId, block: Item): boolean {
  if (!block.defective) return false;
  if (!block.fakeGreen) return true;
  return block.model !== reviewerModel;
}

/**
 * Generic cycle: start when inputs are buffered and outputs are clear, progress by `speed`
 * per tick, produce when progress reaches the cycle length.
 */
export function advanceCycle(w: World, m: MachineEntity, speed: number, produce: (consumed: Item[]) => Item[]): void {
  if (!m.running) {
    const need = inputPerCycle(m);
    if (m.input.length < need || m.output.length > 0 || m.rejects.length > 0) return;
    m.working = m.input.splice(0, need);
    m.running = true;
    m.progress = 0;
  }
  m.progress += speed;
  if (m.progress >= cycleTicks(m)) {
    m.output.push(...produce(m.working));
    m.working = [];
    m.running = false;
    m.progress = 0;
  }
}

/** Move finished items onto empty belts at ports of `kind`, round-robin, never onto a belt pointing back in. */
export function pushOut(w: World, m: MachineEntity, items: Item[], kind: 'out' | 'reject', layout: Layout, key: string | null): void {
  if (items.length === 0) return;
  const belts: BeltEntity[] = [];
  for (const p of layout.ports.get(m.id)!) {
    if (p.kind !== kind || !w.inBounds(p.ox, p.oy)) continue;
    const id = layout.building[w.cell(p.ox, p.oy)]!;
    const e = id ? w.state.entities[id] : undefined;
    if (e && e.type === 'belt' && e.dir !== opposite(p.side)) belts.push(e);
  }
  if (belts.length === 0) return;
  for (let i = 0; i < belts.length && items.length > 0; i++) {
    const b = belts[(m.rr + i) % belts.length]!;
    if (b.item) continue;
    b.item = items.shift()!;
    b.progress = 0;
    w.count(m, 'out', key ?? b.item.kind);
    m.rr = (m.rr + i + 1) % belts.length;
    break;
  }
}
