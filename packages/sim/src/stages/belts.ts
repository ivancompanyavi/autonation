/** Stage 3: belts move items, and deliver them to machines at their input ports. */
import { BELT_TIERS, BUILDINGS, FAKE_GREEN_NARRATION, HUMANS } from '../config';
import { narrateOnce } from '../tutorial';
import { acceptsKind, inputCapacity } from '../entities';
import { DX, DY, opposite } from '../grid';
import type { Layout } from '../layout';
import type { BeltEntity, Item, MachineEntity } from '../types';
import type { World } from '../world';

export function stageBelts(w: World, layout: Layout): void {
  for (const m of layout.machines) if (BUILDINGS[m.type].refusesDefective) m.jammed = false;
  for (const b of layout.belts) {
    const tpc = BELT_TIERS[b.tier]!.ticksPerCell;
    if (b.item && b.progress < tpc) b.progress++;
  }
  const visited = new Set<number>();
  for (const b of layout.belts) advanceBelt(w, b, layout, visited);
}

export function advanceBelt(w: World, b: BeltEntity, layout: Layout, visited: Set<number>): void {
  if (visited.has(b.id)) return;
  visited.add(b.id);
  if (!b.item || b.progress < BELT_TIERS[b.tier]!.ticksPerCell) return;
  const tx = b.x + DX[b.dir]!;
  const ty = b.y + DY[b.dir]!;
  if (!w.inBounds(tx, ty)) return;
  const tid = layout.building[w.cell(tx, ty)]!;
  if (!tid) return;
  const target = w.state.entities[tid]!;
  if (target.type === 'belt') {
    if (target.dir === opposite(b.dir)) return; // head-on belts never pass items
    if (target.item) advanceBelt(w, target, layout, visited);
    if (target.item) return;
    target.item = b.item;
    target.progress = 0;
    b.item = null;
    b.progress = 0;
    b.passed = (b.passed ?? 0) + 1;
    return;
  }
  const m = target as MachineEntity;
  // Only a belt on the outside cell of an input (or coffee) port, pointing into it, delivers.
  const port = layout.ports
    .get(m.id)!
    .find((p) => (p.kind === 'in' || p.kind === 'coffee') && p.ox === b.x && p.oy === b.y && b.dir === opposite(p.side));
  if (!port) return;
  if (port.kind === 'coffee' ? acceptCoffee(m, b.item) : accept(w, m, b.item)) {
    w.count(m, 'in', b.item.kind);
    b.item = null;
    b.progress = 0;
    b.passed = (b.passed ?? 0) + 1;
  }
}

/** A machine takes an item from a belt at one of its input ports, or refuses it (the belt then waits: a jam). */
export function accept(w: World, m: MachineEntity, item: Item): boolean {
  const def = BUILDINGS[m.type];
  if (def.sink === 'destroy') {
    w.state.stats.trashed++;
    return true;
  }
  if (!acceptsKind(m.type, item.kind)) return false;
  if (def.sink === 'ship') {
    ship(w);
    return true;
  }
  if (def.refusesDefective && item.defective) {
    // An assembler refuses defective blocks, fake-green ones included: the line jams.
    m.jammed = true;
    if (!item.refused) {
      item.refused = true;
      w.emit(
        'warn',
        item.fakeGreen
          ? 'Assembler jammed on a block that passed review. Its tests seem to be... missing.'
          : 'Assembler jammed on a defective code block. Clear the jam.',
      );
      if (item.fakeGreen) narrateOnce(w, 'fake-green', () => w.narrate(FAKE_GREEN_NARRATION));
    }
    return false;
  }
  if (m.input.length >= inputCapacity(m)) return false;
  m.input.push(item);
  return true;
}

/** A desk takes coffee at its coffee port while it has room for another cup. */
function acceptCoffee(m: MachineEntity, item: Item): boolean {
  if (item.kind !== 'coffee' || !m.coffee || m.coffee.length >= HUMANS.coffeeBuffer) return false;
  m.coffee.push(item);
  return true;
}

export function ship(w: World): void {
  const s = w.state.stats;
  s.shipped++;
  for (const model of Object.keys(s.shippedSince)) s.shippedSince[model]!++;
}
