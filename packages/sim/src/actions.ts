/** Player actions other than move and undo: build, remove, rotate, models, training, clearing jams. */
import { MODELS, RESEARCH, modelOrder, type ModelId } from './config';
import { isAgent, isLine, sizeOf } from './entities';
import { opposite, rotateCW } from './grid';
import { move } from './move';
import { portsOf } from './ports';
import type { Action, BeltEntity, Dir, Entity, EntityType, LineType, MachineEntity } from './types';
import type { World } from './world';

export function applyAction(w: World, a: Action): void {
  switch (a.kind) {
    case 'place': return place(w, a.type, a.x, a.y, a.dir ?? 1, a.model);
    case 'remove': return remove(w, a.x, a.y, a.layer);
    case 'rotate': {
      const e = w.entityAt(a.x, a.y);
      if (!e) return w.emit('warn', 'Nothing to rotate there.');
      e.dir = rotateCW(e.dir);
      w.invalidate();
      return;
    }
    case 'setModel': {
      const e = w.entityAt(a.x, a.y);
      if (!e || !isAgent(e.type)) return w.emit('warn', 'Only agents run models.');
      if (!w.state.unlockedModels.includes(a.model))
        return w.emit('warn', `Model ${a.model} is not available yet.`);
      (e as MachineEntity).model = a.model;
      return;
    }
    case 'upgrade': {
      const e = w.entityAt(a.x, a.y);
      if (!e || !isAgent(e.type)) return w.emit('warn', 'Only agents can be upgraded.');
      const m = e as MachineEntity;
      const next = nextModel(w, m.model!);
      if (!next) return w.emit('warn', `Model ${m.model} is already the smartest model ever created.`);
      m.model = next;
      return w.emit('info', `Upgraded ${m.type} to model ${next}.`);
    }
    case 'upgradeAll': {
      const newest = w.newestModel();
      let count = 0;
      for (const e of Object.values(w.state.entities)) {
        if (isAgent(e.type) && (e as MachineEntity).model !== newest) {
          (e as MachineEntity).model = newest;
          count++;
        }
      }
      return w.emit(
        'info',
        count ? `Upgraded ${count} agent(s) to model ${newest}. What could go wrong?` : 'Everything already runs the newest model.',
      );
    }
    case 'startTraining': return startTraining(w, a.research, a.x, a.y);
    case 'clearJam': return clearJam(w, a.x, a.y);
    case 'move': return move(w, a);
  }
}

export function nextModel(w: World, current: ModelId): ModelId | undefined {
  const order = modelOrder(current);
  return MODELS.map((m) => m.id)
    .filter((id) => w.state.unlockedModels.includes(id) && modelOrder(id) > order)
    .sort((a, b) => modelOrder(a) - modelOrder(b))[0];
}

/** Whether `type` fits with its top-left cell at (x, y): inside the map and on free cells of its layer. */
export function canPlace(w: World, type: EntityType, x: number, y: number): { ok: boolean; reason?: string } {
  const size = sizeOf(type);
  const layer = isLine(type) ? type : 'building';
  const layout = w.layout();
  for (let dy = 0; dy < size; dy++) {
    for (let dx = 0; dx < size; dx++) {
      if (!w.inBounds(x + dx, y + dy)) return { ok: false, reason: 'Out of the map.' };
      if (layout[layer][w.cell(x + dx, y + dy)]) return { ok: false, reason: 'That space is taken.' };
    }
  }
  return { ok: true };
}

export function place(w: World, type: EntityType, x: number, y: number, dir: Dir, model?: ModelId): void {
  const fit = canPlace(w, type, x, y);
  if (!fit.ok) return w.emit('warn', fit.reason!);
  const id = w.state.nextId++;
  let entity: Entity;
  if (type === 'belt') {
    entity = { id, type, x, y, dir, tier: 0, item: null, progress: 0 };
  } else if (isLine(type)) {
    entity = { id, type, x, y, dir, tier: 0 };
  } else {
    let agentModel: ModelId | undefined;
    if (isAgent(type)) {
      agentModel = model ?? w.newestModel();
      if (!w.state.unlockedModels.includes(agentModel))
        return w.emit('warn', `Model ${agentModel} is not available yet.`);
    }
    entity = {
      id,
      type,
      x,
      y,
      dir,
      ...(agentModel ? { model: agentModel } : {}),
      input: [],
      output: [],
      rejects: [],
      progress: 0,
      running: false,
      working: [],
      burn: 0,
      rr: 0,
      jammed: false,
    };
  }
  w.state.entities[id] = entity;
  w.invalidate();
}

export function remove(w: World, x: number, y: number, layer?: 'building' | LineType): void {
  const layers = layer ? [layer] : (['building', 'computeLine', 'powerLine'] as const);
  for (const l of layers) {
    const e = w.entityAt(x, y, l);
    if (e) {
      delete w.state.entities[e.id];
      w.invalidate();
      return;
    }
  }
}

export function startTraining(w: World, researchId: string, x: number, y: number): void {
  const r = RESEARCH.find((r) => r.id === researchId);
  if (!r) return w.emit('warn', `Unknown research ${researchId}.`);
  if (w.state.training) return w.emit('warn', 'A training run is already in progress.');
  if (w.state.completedResearch.includes(r.id)) return w.emit('warn', `${r.name} is already done.`);
  if (!w.state.milestonesReached.includes(r.requiresMilestone))
    return w.emit('warn', `${r.name} needs milestone ${r.requiresMilestone} first.`);
  if (!w.computeNetworkAt(x, y))
    return w.emit('warn', 'Pick a compute line or server to train on.');
  w.state.training = { research: r.id, x, y, progress: 0 };
  w.emit('info', `${r.name} started. Production will slow while the GPUs dream.`);
}

export function clearJam(w: World, x: number, y: number): void {
  const e = w.entityAt(x, y);
  if (!e) return;
  const belts: BeltEntity[] = [];
  if (e.type === 'belt') belts.push(e);
  else if (e.type === 'assembler' || !isLine(e.type)) {
    for (const p of portsOf(e as MachineEntity)) {
      if (p.kind !== 'in') continue;
      const b = w.entityAt(p.ox, p.oy);
      if (b && b.type === 'belt' && b.item && b.dir === opposite(p.side)) belts.push(b);
    }
  }
  for (const b of belts) {
    if (b.item) {
      b.item = null;
      b.progress = 0;
      w.state.stats.trashed++;
    }
  }
  if (e.type === 'assembler') (e as MachineEntity).jammed = false;
}
