import { COMPUTE_LINE_TIERS, POWER_LINE_TIERS } from './config';
import { isLine, sizeOf } from './entities';
import { DX, DY } from './grid';
import { portsOf, type Port } from './ports';
import type { BeltEntity, GameState, LineEntity, LineType, MachineEntity } from './types';

/** Everything derived from where things are. Rebuilt when the layout changes; never saved. */
export interface Layout {
  building: Int32Array;
  powerLine: Int32Array;
  computeLine: Int32Array;
  belts: BeltEntity[];
  machines: MachineEntity[];
  networks: Record<LineType, { lines: number[]; machines: number[]; capacity: number }[]>;
  /** cell index -> network index per line layer (-1 = none) */
  netOfCell: Record<LineType, Int32Array>;
  /** machine id -> network index per line layer */
  netOfMachine: Record<LineType, Map<number, number>>;
  /** machine id -> its ports in world coordinates */
  ports: Map<number, Port[]>;
}

/** Index the grid and find the line networks. A pure function of the state. */
export function buildLayout(state: GameState): Layout {
  const { width, height } = state;
  const cell = (x: number, y: number) => y * width + x;
  const n = width * height;
  const layout: Layout = {
    building: new Int32Array(n),
    powerLine: new Int32Array(n),
    computeLine: new Int32Array(n),
    belts: [],
    machines: [],
    networks: { powerLine: [], computeLine: [] },
    netOfCell: { powerLine: new Int32Array(n).fill(-1), computeLine: new Int32Array(n).fill(-1) },
    netOfMachine: { powerLine: new Map(), computeLine: new Map() },
    ports: new Map(),
  };
  const ids = Object.keys(state.entities)
    .map(Number)
    .sort((a, b) => a - b);
  for (const id of ids) {
    const e = state.entities[id]!;
    const size = sizeOf(e.type);
    const layer = isLine(e.type) ? e.type : 'building';
    for (let dy = 0; dy < size; dy++)
      for (let dx = 0; dx < size; dx++) layout[layer][cell(e.x + dx, e.y + dy)] = id;
    if (e.type === 'belt') layout.belts.push(e);
    else if (!isLine(e.type)) {
      layout.machines.push(e as MachineEntity);
      layout.ports.set(e.id, portsOf(e as MachineEntity));
    }
  }
  for (const kind of ['powerLine', 'computeLine'] as const) buildNetworks(state, layout, kind);
  return layout;
}

function buildNetworks(state: GameState, layout: Layout, kind: LineType): void {
  const { width, height } = state;
  const inBounds = (x: number, y: number) => x >= 0 && y >= 0 && x < width && y < height;
  const lines = layout[kind];
  const netOf = layout.netOfCell[kind];
  const tiers = kind === 'powerLine' ? POWER_LINE_TIERS : COMPUTE_LINE_TIERS;
  for (let c = 0; c < lines.length; c++) {
    if (!lines[c] || netOf[c]! >= 0) continue;
    const index = layout.networks[kind].length;
    const net = { lines: [] as number[], machines: [] as number[], capacity: Infinity };
    const stack = [c];
    netOf[c] = index;
    while (stack.length) {
      const cur = stack.pop()!;
      const line = state.entities[lines[cur]!] as LineEntity;
      net.lines.push(line.id);
      net.capacity = Math.min(net.capacity, tiers[line.tier]!.capacity);
      const x = cur % width;
      const y = (cur - x) / width;
      for (let d = 0; d < 4; d++) {
        const nx = x + DX[d]!;
        const ny = y + DY[d]!;
        if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
        const nc = ny * width + nx;
        if (lines[nc] && netOf[nc]! < 0) {
          netOf[nc] = index;
          stack.push(nc);
        }
      }
    }
    layout.networks[kind].push(net);
  }
  // A machine joins the lowest-index network of a line on the outside cell of one of its ports of this kind.
  const portKind = kind === 'powerLine' ? 'power' : 'compute';
  for (const m of layout.machines) {
    let best = -1;
    for (const p of layout.ports.get(m.id)!) {
      if (p.kind !== portKind || !inBounds(p.ox, p.oy)) continue;
      const idx = netOf[p.oy * width + p.ox]!;
      if (idx >= 0 && (best < 0 || idx < best)) best = idx;
    }
    if (best >= 0) {
      layout.netOfMachine[kind].set(m.id, best);
      layout.networks[kind][best]!.machines.push(m.id);
    }
  }
}
