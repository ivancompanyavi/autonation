/** Stage 4: agents, data mines and assemblers run their cycles and push items out of their ports. */
import { BUILDINGS, getModel, type MachineType, type ModelId } from '../config';
import { cycleTicks, inputPerCycle, isExtractor } from '../entities';
import { approverCatchChance, humanShareOf, recordWork } from '../humans';
import { opposite } from '../grid';
import type { Layout } from '../layout';
import { nextRandom } from '../rng';
import type { BeltEntity, Item, MachineEntity } from '../types';
import type { World } from '../world';
import { trackStalls } from './status';

/**
 * What a cycle makes, for buildings that do more than make one item of their output kind.
 * Everything else with an output just makes `BUILDINGS[type].output`.
 */
const PRODUCERS: Partial<Record<MachineType, (w: World, m: MachineEntity, consumed: Item[]) => Item[]>> = {
  coder: (w, m) => {
    const block = codeBlock(w, m.model!);
    recordWork(w.state, humanShareOf(m));
    // A human approver sends a defective block back, if they look closely enough: the cycle is wasted.
    if (block.defective && m.approver && nextRandom(w.state) < approverCatchChance(cycleTicks(m, w.state))) {
      w.state.stats.rejected++;
      return [];
    }
    return [block];
  },
  reviewer: (w, m, consumed) => {
    const block = consumed[0]!;
    const approverCatches =
      block.defective && m.approver && nextRandom(w.state) < approverCatchChance(cycleTicks(m, w.state));
    if (reviewerRejects(m.model!, block) || approverCatches) return reject(w, m, block);
    return [{ ...block, validated: true }];
  },
  // Preference data: each pair a human ranks pushes the training run forward.
  labelDesk: (w, m) => {
    if (w.state.training) w.state.training.progress += BUILDINGS[m.type].labelsTraining!;
    w.state.stats.labelled = (w.state.stats.labelled ?? 0) + 1;
    return [];
  },
  devDesk: (w, m) => humanBlock(w, m),
  copilotDesk: (w, m) => humanBlock(w, m),
  // A senior reviewer reads every line: every defective block is rejected, fake-green ones included.
  seniorDesk: (w, m, consumed) => {
    const block = consumed[0]!;
    if (block.defective) return reject(w, m, block);
    return [{ ...block, validated: true }];
  },
};

function reject(w: World, m: MachineEntity, block: Item): Item[] {
  w.state.stats.rejected++;
  m.rejects.push(block);
  return [];
}

/** A code block written at a desk: defective at the desk's rate, never fake-green (humans don't delete tests). */
function humanBlock(w: World, m: MachineEntity): Item[] {
  const defective = nextRandom(w.state) < (BUILDINGS[m.type].defectRate ?? 0);
  if (defective) w.state.stats.defectiveProduced++;
  recordWork(w.state, humanShareOf(m));
  return [w.newItem('code', defective ? { defective: true } : {})];
}

export function stageMachines(w: World, layout: Layout): void {
  for (const m of layout.machines) {
    const def = BUILDINGS[m.type];
    // Extractors already ran in stage 1.
    if ((!def.output && !def.labelsTraining) || isExtractor(m.type)) continue;
    // Labellers rank answers for a model in training: with no training run they wait.
    if (def.labelsTraining && !w.state.training) continue;
    const produce = PRODUCERS[m.type] ?? (() => [w.newItem(def.output!)]);
    advanceCycle(w, m, w.speedOf(m), (consumed) => produce(w, m, consumed));
  }
  for (const m of layout.machines) {
    pushOut(w, m, m.output, 'out', layout, null);
    pushOut(w, m, m.rejects, 'reject', layout, 'reject');
  }
  trackStalls(w, layout);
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
  if (m.progress >= cycleTicks(m, w.state)) {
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
