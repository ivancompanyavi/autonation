/** Stage 4: agents, data mines and assemblers run their cycles and push items out of their ports. */
import { BUILDINGS, DEVELOPERS, getModel, type DeveloperKind, type MachineType, type ModelId } from '../config';
import { cycleTicks, hasInputs, isDeveloper, isExtractor, slotPerCycle, slotsOf, slotTakes } from '../entities';
import { approverCatchChance, endShift, humanShareOf, recordWork, staffCycle } from '../humans';
import { bugStorage } from '../upgrades';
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
  office: (w, m, consumed) => writeCode(w, m, consumed),
  copilotDesk: (w, m, consumed) => writeCode(w, m, consumed),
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

/**
 * An office spends one developer and one user story: the developer writes code blocks by their
 * level, and each block may also make a bug, which leaves by the bug port (Design doc: "A new first
 * phase built from people"). People write clean blocks; their mistakes are the bugs.
 */
function writeCode(w: World, m: MachineEntity, consumed: Item[]): Item[] {
  const dev = consumed.find((i) => isDeveloper(i.kind))?.kind as DeveloperKind | undefined;
  const level = DEVELOPERS[dev ?? 'junior'];
  const n = level.blocks * (BUILDINGS[m.type].writesCode?.blocksFactor ?? 1);
  const blocks: Item[] = [];
  for (let i = 0; i < n; i++) {
    blocks.push(w.newItem('code'));
    recordWork(w.state, humanShareOf(m));
    if (nextRandom(w.state) < level.bugRate) (m.bugs ??= []).push(w.newItem('bug'));
  }
  return blocks;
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
    if (m.bugs?.length) pushOut(w, m, m.bugs, 'bug', layout, 'bug');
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

/** Whether a machine has room to store what its next cycle makes (Satisfactory-style output storage). */
export function hasRoom(w: World, m: MachineEntity): boolean {
  if (m.output.length >= (BUILDINGS[m.type].storage ?? 1) || m.rejects.length > 0) return false;
  return (m.bugs?.length ?? 0) < bugStorage(w.state);
}

/**
 * Generic cycle: start when every input slot has what a cycle needs, someone is at work (crewed
 * buildings) and there is room for the output; progress by `speed` per tick, produce when
 * progress reaches the cycle length.
 */
export function advanceCycle(w: World, m: MachineEntity, speed: number, produce: (consumed: Item[]) => Item[]): void {
  if (!m.running) {
    if (!hasInputs(m) || !hasRoom(w, m) || !staffCycle(m)) return;
    m.working = takeInputs(m);
    m.running = true;
    m.progress = 0;
  }
  m.progress += speed;
  if (m.progress >= cycleTicks(m, w.state)) {
    m.output.push(...produce(m.working));
    m.working = [];
    m.running = false;
    m.progress = 0;
    endShift(m);
  }
}

/** Take one cycle's worth of every input slot out of the buffer, oldest first. */
function takeInputs(m: MachineEntity): Item[] {
  const taken: Item[] = [];
  for (const slot of slotsOf(m.type)) {
    let need = slotPerCycle(m, slot);
    for (let i = 0; i < m.input.length && need > 0; ) {
      if (slotTakes(slot, m.input[i]!.kind)) {
        taken.push(...m.input.splice(i, 1));
        need--;
      } else i++;
    }
  }
  return taken;
}

/** Move finished items onto empty belts at ports of `kind`, round-robin, never onto a belt pointing back in. */
export function pushOut(w: World, m: MachineEntity, items: Item[], kind: 'out' | 'reject' | 'bug', layout: Layout, key: string | null): void {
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
