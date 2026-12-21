/** Moving a selection, and auto-reconnecting the belts and lines that crossed its edge. */
import { isLine, sizeOf } from './entities';
import { DX, DY, opposite } from './grid';
import { portsOf } from './ports';
import { bestTier } from './upgrades';
import type { Action, Dir, Entity, LineType, MachineEntity } from './types';
import type { World } from './world';

interface BeltLink {
  /** the cell the source feeds after the move: the run starts here */
  start: [number, number];
  /** the entity that should receive from the run's last belt */
  target: number;
}

interface LineLink {
  kind: LineType;
  from: [number, number];
  toCell?: [number, number];
  toMachine?: number;
}


/** Ids of every entity (buildings, belts, lines) with at least one cell in the rectangle, inclusive. */
export function entitiesInRect(w: World, x0: number, y0: number, x1: number, y1: number): number[] {
  const [ax, bx] = [Math.min(x0, x1), Math.max(x0, x1)];
  const [ay, by] = [Math.min(y0, y1), Math.max(y0, y1)];
  const ids: number[] = [];
  for (const e of Object.values(w.state.entities)) {
    const size = sizeOf(e.type);
    if (e.x <= bx && e.x + size - 1 >= ax && e.y <= by && e.y + size - 1 >= ay) ids.push(e.id);
  }
  return ids;
}

/** Whether the entities in the rectangle can shift by (dx, dy): in bounds, and only onto free cells or their own. */
export function canMove(w: World, x0: number, y0: number, x1: number, y1: number, dx: number, dy: number): boolean {
  const ids = entitiesInRect(w, x0, y0, x1, y1);
  if (ids.length === 0) return false;
  const moving = new Set(ids);
  const layout = w.layout();
  for (const id of ids) {
    const e = w.state.entities[id]!;
    const size = sizeOf(e.type);
    const layer = isLine(e.type) ? e.type : 'building';
    for (let oy = 0; oy < size; oy++) {
      for (let ox = 0; ox < size; ox++) {
        const x = e.x + ox + dx;
        const y = e.y + oy + dy;
        if (!w.inBounds(x, y)) return false;
        const occupant = layout[layer][w.cell(x, y)]!;
        if (occupant && !moving.has(occupant)) return false;
      }
    }
  }
  return true;
}

export function move(w: World, a: Action & { kind: 'move' }): void {
  const { dx, dy } = a;
  if (dx === 0 && dy === 0) return;
  if (!canMove(w, a.x0, a.y0, a.x1, a.y1, dx, dy))
    return w.emit('warn', "Can't move there: it's blocked or off the map.");
  const ids = entitiesInRect(w, a.x0, a.y0, a.x1, a.y1);
  const moving = new Set(ids);
  const reconnect = a.reconnect ?? true;
  const beltLinks = reconnect ? brokenBeltLinks(w, moving, dx, dy) : [];
  const lineLinks = reconnect ? brokenLineLinks(w, moving, dx, dy) : [];

  // Items on belts and in machine buffers travel with their entity.
  for (const id of ids) {
    const e = w.state.entities[id]!;
    e.x += dx;
    e.y += dy;
  }
  const t = w.state.training;
  if (t) {
    const inRect = t.x >= Math.min(a.x0, a.x1) && t.x <= Math.max(a.x0, a.x1) && t.y >= Math.min(a.y0, a.y1) && t.y <= Math.max(a.y0, a.y1);
    // Keep the training run pointed at its network if the marked cell moved.
    if (inRect) {
      t.x += dx;
      t.y += dy;
    }
  }
  w.invalidate();

  let belts = 0;
  let lines = 0;
  let failed = 0;
  for (const link of beltLinks) {
    const n = layBeltPath(w, link);
    if (n < 0) failed++;
    else belts += n;
  }
  for (const link of lineLinks) {
    const n = layLinePath(w, link);
    if (n < 0) failed++;
    else lines += n;
  }
  if (belts || lines) w.emit('info', `Reconnected: laid ${belts} belt(s) and ${lines} line cell(s).`);
  if (failed) w.emit('warn', `Couldn't reconnect ${failed} connection(s): no free path. Reconnect them by hand.`);
}

/**
 * Belt connections that cross the edge of the moved set. Each becomes a belt run to lay after the
 * move, from `start` (the cell the source now feeds) to any cell that feeds `target` correctly.
 * If the target already sits on `start`, nothing is needed.
 */
export function brokenBeltLinks(w: World, moving: Set<number>, dx: number, dy: number): BeltLink[] {
  const layout = w.layout();
  const links: BeltLink[] = [];
  const at = (x: number, y: number) => (w.inBounds(x, y) ? layout.building[w.cell(x, y)]! : 0);
  for (const b of layout.belts) {
    const tx = b.x + DX[b.dir]!;
    const ty = b.y + DY[b.dir]!;
    const tid = at(tx, ty);
    if (!tid) continue;
    const target = w.state.entities[tid]!;
    if (target.type === 'belt' && target.dir === opposite(b.dir)) continue;
    if (!moving.has(b.id) && moving.has(tid)) {
      // An outside belt fed something that moved: run from where it points to the target's new side.
      links.push({ start: [tx, ty], target: tid });
    } else if (moving.has(b.id) && !moving.has(tid)) {
      // A moved belt fed something that stayed: run from where it now points back to its old cell.
      links.push({ start: [tx + dx, ty + dy], target: tid });
    }
  }
  for (const m of layout.machines) {
    if (!moving.has(m.id)) continue;
    for (const p of layout.ports.get(m.id)!) {
      if (p.kind !== 'out' && p.kind !== 'reject') continue;
      const id = at(p.ox, p.oy);
      const e = id ? w.state.entities[id]! : undefined;
      if (!e || e.type !== 'belt' || moving.has(id) || e.dir === opposite(p.side)) continue;
      // A moved machine output onto a belt that stayed: run from the port's new outside cell back to that belt.
      links.push({ start: [p.ox + dx, p.oy + dy], target: id });
    }
  }
  return links;
}

/** Line connections that cross the edge: an outside line cell that must reach a moved line cell or machine. */
export function brokenLineLinks(w: World, moving: Set<number>, dx: number, dy: number): LineLink[] {
  const layout = w.layout();
  const links: LineLink[] = [];
  for (const kind of ['powerLine', 'computeLine'] as const) {
    const seen = new Set<string>();
    for (const id of moving) {
      const e = w.state.entities[id]!;
      if (e.type !== kind) continue;
      for (let d = 0; d < 4; d++) {
        const nx = e.x + DX[d]!;
        const ny = e.y + DY[d]!;
        if (!w.inBounds(nx, ny)) continue;
        const nid = layout[kind][w.cell(nx, ny)]!;
        if (!nid || moving.has(nid)) continue;
        const key = `${nx},${ny}`;
        if (seen.has(key)) continue;
        seen.add(key);
        links.push({ kind, from: [nx, ny], toCell: [e.x + dx, e.y + dy] });
      }
    }
    // Machines that moved away from a line that stayed.
    for (const m of layout.machines) {
      if (!moving.has(m.id)) continue;
      const portKind = kind === 'powerLine' ? 'power' : 'compute';
      let from: [number, number] | null = null;
      for (const p of layout.ports.get(m.id)!) {
        if (from || p.kind !== portKind || !w.inBounds(p.ox, p.oy)) continue;
        const lid = layout[kind][w.cell(p.ox, p.oy)]!;
        if (lid && !moving.has(lid)) from = [p.ox, p.oy];
      }
      if (from) links.push({ kind, from, toMachine: m.id });
    }
  }
  return links;
}

export function addEntity(w: World, e: Entity): void {
  w.state.entities[e.id] = e;
  w.invalidate();
}

/** Cells (with the direction their belt must face) from which a belt feeds entity `id` correctly. */
export function feedCells(w: World, id: number): Array<[number, Dir]> {
  const e = w.state.entities[id]!;
  const out: Array<[number, Dir]> = [];
  if (e.type === 'belt') {
    for (let d = 0; d < 4; d++) {
      if (d === opposite(e.dir)) continue; // would be head-on
      const x = e.x - DX[d]!;
      const y = e.y - DY[d]!;
      if (w.inBounds(x, y)) out.push([w.cell(x, y), d as Dir]);
    }
    return out;
  }
  if (isLine(e.type)) return out;
  const m = e as MachineEntity;
  for (const p of portsOf(m))
    if (p.kind === 'in' && w.inBounds(p.ox, p.oy)) out.push([w.cell(p.ox, p.oy), opposite(p.side)]);
  return out;
}

/** Lay a belt run for a broken link. Returns belts laid, or -1 if no path. */
export function layBeltPath(w: World, link: BeltLink): number {
  const layout = w.layout();
  const [sx, sy] = link.start;
  if (!w.inBounds(sx, sy) || !w.state.entities[link.target]) return -1;
  const startC = w.cell(sx, sy);
  const startOcc = layout.building[startC]!;
  if (startOcc === link.target) return 0; // still connected after the move
  if (startOcc) return -1;

  // Cells a new belt must avoid: fed by some other belt, or outside a machine's output port.
  const W = w.state.width;
  const forbidden = new Uint8Array(W * w.state.height);
  for (const b of layout.belts) {
    const x = b.x + DX[b.dir]!;
    const y = b.y + DY[b.dir]!;
    if (w.inBounds(x, y)) forbidden[w.cell(x, y)] = 1;
  }
  for (const m of layout.machines)
    for (const p of layout.ports.get(m.id)!)
      if ((p.kind === 'out' || p.kind === 'reject') && w.inBounds(p.ox, p.oy))
        forbidden[w.cell(p.ox, p.oy)] = 1;
  const free = (c: number) => c === startC || (!layout.building[c] && !forbidden[c]);
  const goalDir = new Map<number, Dir>();
  for (const [c, d] of feedCells(w, link.target)) if (free(c)) goalDir.set(c, d);
  if (goalDir.size === 0) return -1;

  const prev = new Int32Array(W * w.state.height).fill(-2);
  prev[startC] = -1;
  const queue = [startC];
  let hit = goalDir.has(startC) ? startC : -1;
  for (let qi = 0; qi < queue.length && hit < 0; qi++) {
    const c = queue[qi]!;
    const x = c % W;
    const y = (c - x) / W;
    for (let d = 0; d < 4; d++) {
      const nx = x + DX[d]!;
      const ny = y + DY[d]!;
      if (!w.inBounds(nx, ny)) continue;
      const nc = w.cell(nx, ny);
      if (prev[nc] !== -2 || !free(nc)) continue;
      prev[nc] = c;
      if (goalDir.has(nc)) {
        hit = nc;
        break;
      }
      queue.push(nc);
    }
  }
  if (hit < 0) return -1;
  const path: number[] = [];
  for (let c = hit; c !== -1; c = prev[c]!) path.push(c);
  path.reverse();
  for (let i = 0; i < path.length; i++) {
    const c = path[i]!;
    const x = c % W;
    const y = (c - x) / W;
    let dir = goalDir.get(hit)!;
    if (i < path.length - 1) {
      const n = path[i + 1]!;
      const nx = n % W;
      dir = (nx > x ? 1 : nx < x ? 3 : n > c ? 2 : 0) as Dir;
    }
    addEntity(w, { id: w.state.nextId++, type: 'belt', x, y, dir, tier: bestTier(w.state, 'belt'), item: null, progress: 0 });
  }
  return path.length;
}

/** Lay line cells so an outside line reaches a moved line cell or machine again. Returns cells laid, or -1. */
export function layLinePath(w: World, link: LineLink): number {
  const kind = link.kind;
  const layout = w.layout();
  const W = w.state.width;
  const [fx, fy] = link.from;
  const fromC = w.cell(fx, fy);
  const fromNet = layout.netOfCell[kind][fromC]!;
  if (fromNet < 0) return -1;
  // Goal cells, and whether we are already connected.
  const goal = new Set<number>();
  if (link.toCell) {
    const [tx, ty] = link.toCell;
    if (layout.netOfCell[kind][w.cell(tx, ty)] === fromNet) return 0;
    goal.add(w.cell(tx, ty));
  } else {
    const m = w.state.entities[link.toMachine!] as MachineEntity;
    if (layout.netOfMachine[kind].get(m.id) === fromNet) return 0;
    if (layout.netOfMachine[kind].has(m.id)) return 0; // it joined another network of this kind
    const portKind = kind === 'powerLine' ? 'power' : 'compute';
    for (const p of layout.ports.get(m.id)!)
      if (p.kind === portKind && w.inBounds(p.ox, p.oy)) goal.add(w.cell(p.ox, p.oy));
  }
  const targetNet = link.toCell ? layout.netOfCell[kind][[...goal][0]!]! : -1;
  // Avoid touching unrelated networks, so a reconnect never merges them.
  const touchesOther = (x: number, y: number) => {
    for (let d = -1; d < 4; d++) {
      const nx = d < 0 ? x : x + DX[d]!;
      const ny = d < 0 ? y : y + DY[d]!;
      if (!w.inBounds(nx, ny)) continue;
      const net = layout.netOfCell[kind][w.cell(nx, ny)]!;
      if (net >= 0 && net !== fromNet && net !== targetNet) return true;
    }
    return false;
  };
  const prev = new Int32Array(W * w.state.height).fill(-2);
  prev[fromC] = -1;
  const queue = [fromC];
  let hit = -1;
  for (let qi = 0; qi < queue.length && hit < 0; qi++) {
    const c = queue[qi]!;
    const x = c % W;
    const y = (c - x) / W;
    for (let d = 0; d < 4; d++) {
      const nx = x + DX[d]!;
      const ny = y + DY[d]!;
      if (!w.inBounds(nx, ny)) continue;
      const nc = w.cell(nx, ny);
      if (prev[nc] !== -2) continue;
      if (goal.has(nc)) {
        prev[nc] = c;
        hit = nc;
        break;
      }
      if (layout[kind][nc] || touchesOther(nx, ny)) continue;
      prev[nc] = c;
      queue.push(nc);
    }
  }
  if (hit < 0) return -1;
  let laid = 0;
  for (let c = hit; c !== fromC; c = prev[c]!) {
    if (layout[kind][c]) continue; // the goal line cell itself
    const x = c % W;
    w.state.entities[w.state.nextId] = { id: w.state.nextId, type: kind, x, y: (c - x) / W, dir: 1, tier: bestTier(w.state, kind) };
    w.state.nextId++;
    laid++;
  }
  w.invalidate();
  return laid;
}
