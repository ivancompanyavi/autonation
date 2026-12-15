import { BELT_TIERS, BUILDINGS, TICKS_PER_SECOND } from './config';
import { cycleTicks, inputKind, inputPerCycle, isLine } from './entities';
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
  const kind = inputKind(m.type);
  const output = BUILDINGS[m.type].output;
  return {
    in: kind ? { [kind]: per(cycle, inputPerCycle(m)) } : {},
    out: output ? { [output]: per(cycle) } : {},
  };
}
