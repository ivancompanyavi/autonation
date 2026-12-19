/** Undo history for build actions. Player history, not game state: never saved. */
import { UNDO_LIMIT, type ModelId } from './config';
import { money } from './cash';
import type { Action, Dir, Entity } from './types';
import type { World } from './world';

/** Actions that change what is where, and so can be undone. */
export const UNDOABLE = new Set<Action['kind']>(['place', 'remove', 'rotate', 'setModel', 'upgrade', 'automate', 'rehire', 'move']);

interface Step {
  group: number | undefined;
  /** entity id -> how it was before the step (null = it did not exist) */
  before: Map<number, Entity | null>;
  /** $ the step took from the bank (negative: it refunded); undoing gives it back */
  spent: number;
}

export class UndoHistory {
  private steps: Step[] = [];

  get depth(): number {
    return this.steps.length;
  }

  /** Apply a build action and remember what it changed, merging into the last step if it shares a group. */
  record(w: World, a: Action, apply: () => void): void {
    const before = new Map<number, Entity>();
    for (const [k, e] of Object.entries(w.state.entities)) before.set(Number(k), structuredClone(e));
    const cash = w.state.company.cash;
    apply();
    const spent = cash - w.state.company.cash;
    const changed = new Map<number, Entity | null>();
    for (const [id, old] of before) {
      const now = w.state.entities[id];
      if (!now || !samePlacement(old, now)) changed.set(id, old);
    }
    for (const k of Object.keys(w.state.entities)) if (!before.has(Number(k))) changed.set(Number(k), null);
    if (changed.size === 0) return;
    const last = this.steps[this.steps.length - 1];
    if (last && a.group !== undefined && last.group === a.group) {
      // The earliest state of each entity in the step wins.
      for (const [id, old] of changed) if (!last.before.has(id)) last.before.set(id, old);
      last.spent += spent;
      return;
    }
    this.steps.push({ group: a.group, before: changed, spent });
    if (this.steps.length > UNDO_LIMIT) this.steps.shift();
  }

  undo(w: World): void {
    const step = this.steps.pop();
    if (!step) return w.emit('info', 'Nothing to undo.');
    // Undoing a removal buys the building back at the refund it gave; never below zero.
    const c = w.state.company;
    if (c.cash + step.spent < 0) {
      this.steps.push(step);
      return w.emit('warn', `Not enough cash to undo that: it costs ${money(-step.spent)} and you have ${money(c.cash)}.`);
    }
    c.cash += step.spent;
    for (const [id, old] of step.before) {
      if (old === null) {
        delete w.state.entities[id];
        continue;
      }
      const now = w.state.entities[id];
      // An entity that only changed gets its placement back and keeps what it is carrying.
      if (now) Object.assign(now, placementOf(old));
      else w.state.entities[id] = old;
    }
    w.invalidate();
  }
}

type Placement = Pick<Entity, 'type' | 'x' | 'y'> & { dir?: Dir; tier?: number; model?: ModelId; paid?: number };

/** The fields a build action can change: where an entity is and what it is. */
function placementOf(e: Entity): Placement {
  const out: Placement = { type: e.type, x: e.x, y: e.y };
  if ('dir' in e) out.dir = e.dir;
  if ('tier' in e) out.tier = e.tier;
  if ('model' in e) out.model = e.model;
  out.paid = e.paid;
  return out;
}

function samePlacement(a: Entity, b: Entity): boolean {
  const pa = placementOf(a);
  const pb = placementOf(b);
  return (
    pa.type === pb.type && pa.x === pb.x && pa.y === pb.y && pa.dir === pb.dir && pa.tier === pb.tier && pa.model === pb.model && pa.paid === pb.paid
  );
}
