/** Stage 2: each power and compute network's supply, demand and ratio for this tick. */
import { GENERATOR, RESEARCH, SERVER } from '../config';
import { computeDemand, powerDemand } from '../entities';
import type { Layout } from '../layout';
import type { LineType, MachineEntity } from '../types';
import type { NetworkInfo, World } from '../world';

export function stageNetworks(w: World, layout: Layout): void {
  const ent = w.state.entities;
  const power: NetworkInfo[] = layout.networks.powerLine.map((n, index) => {
    let supply = 0;
    let demand = 0;
    for (const id of n.machines) {
      const m = ent[id] as MachineEntity;
      if (m.type === 'generator' && m.burn > 0) supply += GENERATOR.supplyMW;
      demand += powerDemand(m);
    }
    return netInfo('powerLine', index, n, supply, demand);
  });
  w.nets.powerLine = power;
  const trainingNet = w.state.training ? trainingNetworkIndex(w, layout) : -1;
  const trainingDemand = w.state.training
    ? RESEARCH.find((r) => r.id === w.state.training!.research)!.computeDemand
    : 0;
  w.nets.computeLine = layout.networks.computeLine.map((n, index) => {
    let supply = 0;
    let demand = index === trainingNet ? trainingDemand : 0;
    for (const id of n.machines) {
      const m = ent[id] as MachineEntity;
      if (m.type === 'server') {
        const pIdx = layout.netOfMachine.powerLine.get(m.id);
        const pRatio = pIdx === undefined ? 0 : power[pIdx]!.ratio;
        supply += SERVER.supplyTokS * pRatio;
      }
      demand += computeDemand(m);
    }
    return netInfo('computeLine', index, n, supply, demand);
  });
}

function netInfo(
  kind: LineType,
  index: number,
  n: { machines: number[]; capacity: number },
  supply: number,
  demand: number,
): NetworkInfo {
  const usable = Math.min(supply, n.capacity);
  const ratio = demand <= 0 ? 1 : Math.min(1, usable / demand);
  return { kind, index, supply, demand, capacity: n.capacity, ratio, machines: n.machines };
}

export function trainingNetworkIndex(w: World, layout: Layout): number {
  const t = w.state.training!;
  if (!w.inBounds(t.x, t.y)) return -1;
  const idx = layout.netOfCell.computeLine[w.cell(t.x, t.y)]!;
  if (idx >= 0) return idx;
  const id = layout.building[w.cell(t.x, t.y)]!;
  const e = id ? w.state.entities[id] : undefined;
  if (e && e.type === 'server') return layout.netOfMachine.computeLine.get(e.id) ?? -1;
  return -1;
}
