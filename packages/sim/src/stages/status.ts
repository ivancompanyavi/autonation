/**
 * End of stage 4: record why each machine is not working, and for how long. Bookkeeping only:
 * it changes no item, cycle or network, so it never alters what the line produces.
 */
import { BUILDINGS } from '../config';
import { hasInputs, needsCompute, needsPower } from '../entities';
import { unstaffed } from '../humans';
import type { Layout } from '../layout';
import type { MachineEntity, StallReason } from '../types';
import type { World } from '../world';
import { isBurner } from './generation';
import { hasRoom } from './machines';

export function stallReason(w: World, m: MachineEntity): StallReason | undefined {
  const def = BUILDINGS[m.type];
  if (def.sink) return undefined; // sinks just wait, that is their job
  if (m.jammed) return 'jammed';
  if (!m.running && unstaffed(m)) return 'no-staff';
  if (needsPower(m.type) && (w.networkOf(m.id, 'powerLine')?.ratio ?? 0) === 0) return 'no-power';
  if (needsCompute(m.type) && (w.networkOf(m.id, 'computeLine')?.ratio ?? 0) === 0) return 'no-compute';
  if (!m.running && !hasRoom(w, m) && (def.input || def.output)) return 'blocked';
  if (isBurner(m.type)) return m.burn > 0 || m.input.length > 0 ? undefined : 'starved';
  if (def.labelsTraining && !w.state.training && !m.running) return 'starved';
  if (def.input && !m.running && !hasInputs(m)) return 'starved';
  return undefined;
}

export function trackStalls(w: World, layout: Layout): void {
  for (const m of layout.machines) {
    const reason = stallReason(w, m);
    if (reason === undefined) {
      delete m.stall;
      delete m.stallTicks;
    } else if (reason === m.stall) {
      m.stallTicks = (m.stallTicks ?? 0) + 1;
    } else {
      m.stall = reason;
      m.stallTicks = 1;
    }
  }
}
