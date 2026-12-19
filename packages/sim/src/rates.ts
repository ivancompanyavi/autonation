import { BELT_TIERS, BUILDINGS, DEVELOPERS, TICKS_PER_SECOND, type MachineType } from './config';
import { crewOf, cycleTicks, isLine, needsCompute, needsPower, officeDeveloper, slotPerCycle, slotsOf } from './entities';
import type { BlueprintSource } from './blueprint';
import type { Sim } from './sim';
import type { Entity, MachineEntity } from './types';

export const TICKS_PER_MINUTE = TICKS_PER_SECOND * 60;

export interface Rates {
  /** items per minute, by flow key */
  in: Record<string, number>;
  out: Record<string, number>;
  /** game seconds the average covers (less than the window early on) */
  seconds: number;
}

interface Snapshot {
  tick: number;
  counts: Map<number, { in: Record<string, number>; out: Record<string, number> }>;
}

function countsOf(e: Entity): { in: Record<string, number>; out: Record<string, number> } | null {
  if (e.type === 'belt') return { in: {}, out: { item: e.passed ?? 0 } };
  if (isLine(e.type)) return null;
  const f = (e as MachineEntity).flow;
  return { in: { ...(f?.in ?? {}) }, out: { ...(f?.out ?? {}) } };
}

/**
 * Rolling averages of each machine's input and output, in items per minute.
 * Samples the sim's cumulative counters; lives outside the game state, so it never
 * affects determinism or saves.
 */
export class FlowRates {
  private snaps: Snapshot[] = [];
  private sim: Sim | null = null;

  constructor(
    readonly windowTicks = TICKS_PER_MINUTE,
    readonly sampleEvery = TICKS_PER_SECOND,
  ) {}

  /**
   * Call after every tick. Snapshots are taken on whole seconds of game time, so a rate always
   * compares two snapshots exactly `windowTicks` apart: a machine with a steady rhythm then
   * reads a constant rate instead of flickering as the window edge crosses an item.
   */
  sample(sim: Sim): void {
    const tick = sim.state.tick;
    if (this.sim !== sim || tick < (this.snaps[this.snaps.length - 1]?.tick ?? 0)) {
      this.snaps = [];
      this.sim = sim;
    }
    if (tick % this.sampleEvery !== 0) return;
    if (this.snaps[this.snaps.length - 1]?.tick === tick) return;
    const counts = new Map<number, { in: Record<string, number>; out: Record<string, number> }>();
    for (const e of Object.values(sim.state.entities)) {
      const c = countsOf(e);
      if (c) counts.set(e.id, c);
    }
    this.snaps.push({ tick, counts });
    while (this.snaps.length > 1 && tick - this.snaps[0]!.tick > this.windowTicks) this.snaps.shift();
  }

  /** Average rates over the last full window (or all history so far), or null without enough of it. */
  rates(sim: Sim, id: number): Rates | null {
    if (this.sim !== sim) return null;
    const latest = this.snaps[this.snaps.length - 1];
    const now = latest?.counts.get(id);
    if (!latest || !now) return null;
    // The snapshot one window back, or the oldest one that already knew this entity.
    const base = this.snaps.find((s) => s.counts.has(id))!;
    const dt = latest.tick - base.tick;
    if (dt <= 0) return null;
    const then = base.counts.get(id)!;
    const perMin = (a: Record<string, number>, b: Record<string, number>) => {
      const out: Record<string, number> = {};
      for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
        out[k] = (((a[k] ?? 0) - (b[k] ?? 0)) * TICKS_PER_MINUTE) / dt;
      }
      return out;
    };
    return { in: perMin(now.in, then.in), out: perMin(now.out, then.out), seconds: dt / TICKS_PER_SECOND };
  }
}

/** Rates at full speed with inputs never short: what a machine can do at best, per minute. */
export function maxRates(e: Entity, src: BlueprintSource): { in: Record<string, number>; out: Record<string, number> } | null {
  const per = (cycle: number, n = 1) => (n * TICKS_PER_MINUTE) / cycle;
  if (e.type === 'belt') return { in: {}, out: { item: per(BELT_TIERS[e.tier]!.ticksPerCell) } };
  if (isLine(e.type)) return null;
  const m = e as MachineEntity;
  const cycle = cycleTicks(m, src);
  if (cycle <= 0) return null; // sinks and servers run no cycle
  const def = BUILDINGS[m.type];
  const takes: Record<string, number> = {};
  for (const slot of slotsOf(m.type)) takes[slot.kind] = per(cycle, slotPerCycle(m, slot));
  // A human job uses up one developer every `cycles` cycles.
  const crew = crewOf(m);
  if (crew) takes.crew = per(cycle * crew.cycles);
  const makes: Record<string, number> = {};
  if (def.writesCode) {
    // An office: blocks and bugs by the level of the developer at work (a junior when idle).
    const level = DEVELOPERS[officeDeveloper(m)];
    const blocks = level.blocks * def.writesCode.blocksFactor;
    makes[def.output!] = per(cycle, blocks);
    makes.bug = per(cycle, blocks * level.bugRate);
  } else if (def.output) makes[def.output] = per(cycle);
  return { in: takes, out: makes };
}

// ------------------------------------------------------------------ slowest link

/** One kind of machine on the way to Ship it, and how many features per minute it could feed. */
export interface LinkView {
  type: MachineType;
  name: string;
  /** machines of this type on the map */
  count: number;
  /** features per minute all of them could support at their current speed, inputs never short */
  featuresPerMinute: number;
  /** what slows them below full speed right now, if anything */
  limitedBy: 'power' | 'compute' | null;
}

/** Item kinds that end up in a feature, with how many of each one feature takes. */
function unitsPerFeature(machines: readonly MachineEntity[], src: BlueprintSource): Map<string, number> {
  const units = new Map<string, number>([['feature', 1]]);
  // Walk back from features: a producer of a known kind makes its input kind known too.
  for (let changed = true; changed; ) {
    changed = false;
    for (const [type, def] of Object.entries(BUILDINGS) as [MachineType, (typeof BUILDINGS)[MachineType]][]) {
      if (!def.output || !units.has(def.output)) continue;
      for (const slot of slotsOf(type)) {
        const kind = slot.kind;
        if (units.has(kind)) continue;
        // Agents' and offices' input per output depends on their model or developer: average the ones on the map.
        let inSum = 0;
        let outSum = 0;
        for (const m of machines) {
          if (m.type !== type) continue;
          const r = maxRates(m, src);
          inSum += r?.in[kind] ?? 0;
          outSum += r?.out[def.output] ?? 0;
        }
        const ratio = outSum > 0 ? inSum / outSum : slot.perCycle || 1;
        units.set(kind, units.get(def.output)! * ratio);
        changed = true;
      }
    }
  }
  return units;
}

/**
 * The production chain from raw data to Ship it, one entry per machine type, and the one that caps
 * how many features per minute the line can ship. Power and compute shortages show up as a lower
 * speed on the machines that need them.
 */
export function slowestLink(sim: Sim): { links: LinkView[]; slowest: LinkView | null } {
  const machines = Object.values(sim.state.entities).filter(
    (e): e is MachineEntity => e.type !== 'belt' && !isLine(e.type),
  );
  const units = unitsPerFeature(machines, sim.state);
  const byType = new Map<MachineType, LinkView>();
  for (const m of machines) {
    const r = maxRates(m, sim.state);
    if (!r) continue;
    const def = BUILDINGS[m.type];
    // A machine's place in the chain is what it makes, or for a checker like the reviewer, what it takes.
    const kind = def.output && units.has(def.output) ? def.output : def.input && units.has(def.input.kind) ? def.input.kind : null;
    if (!kind) continue;
    const perMin = (def.output === kind ? r.out[kind] : r.in[kind]) ?? 0;
    const speed = sim.machineSpeed(m.id);
    const link = byType.get(m.type) ?? { type: m.type, name: def.name, count: 0, featuresPerMinute: 0, limitedBy: null };
    link.count++;
    link.featuresPerMinute += (perMin * speed) / units.get(kind)!;
    if (speed < 1 && !link.limitedBy) {
      const power = needsPower(m.type) ? (sim.networkOf(m.id, 'powerLine')?.ratio ?? 0) : 1;
      const compute = needsCompute(m.type) ? (sim.networkOf(m.id, 'computeLine')?.ratio ?? 0) : 1;
      link.limitedBy = power <= compute ? 'power' : 'compute';
    }
    byType.set(m.type, link);
  }
  const links = [...byType.values()].sort((a, b) => b.featuresPerMinute - a.featuresPerMinute);
  return { links, slowest: links.length ? links[links.length - 1]! : null };
}
