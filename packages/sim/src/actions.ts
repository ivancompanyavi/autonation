/** Player actions other than move and undo: build, remove, rotate, models, training, clearing jams. */
import { MILESTONES, MODELS, PIECES, RESEARCH, modelOrder, tiersOf, type ModelId, type PieceType } from './config';
import { checkBlueprint, editableBlueprint, inBlueprint, modelDesignerUnlocked } from './blueprint';
import { isAgent, isLine, sizeOf } from './entities';
import { becomeStep, humanName, ladderPosition } from './humans';
import { pay, payToBuild, priceOf, refund } from './cash';
import { bestTier, buyPitch, buyUpgrade, tierOpen, type ConnectionType } from './upgrades';
import { opposite, rotateCW } from './grid';
import { move } from './move';
import { isUnlocked, skipTutorial } from './tutorial';
import { portsOf } from './ports';
import type { Action, BeltEntity, Dir, Entity, EntityType, LineEntity, LineType, MachineEntity } from './types';
import type { World } from './world';

export function applyAction(w: World, a: Action): void {
  switch (a.kind) {
    case 'place': return place(w, a.type, a.x, a.y, a.dir ?? 1, a.model, a.tier);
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
      if (e?.type === 'belt') return raiseTier(w, e);
      if (!e || !isAgent(e.type)) {
        // Every line on the cell (power and compute can share one) rises; warn only if none can.
        const lines = (['computeLine', 'powerLine'] as const).map((l) => w.entityAt(a.x, a.y, l) as LineEntity | undefined).filter((l): l is LineEntity => !!l);
        if (!lines.length) return w.emit('warn', 'Only agents, belts and lines can be upgraded.');
        const raisable = lines.filter((l) => l.tier < bestTier(w.state, l.type as ConnectionType));
        if (!raisable.length) return raiseTier(w, lines[0]!);
        for (const l of raisable) raiseTier(w, l);
        return;
      }
      const m = e as MachineEntity;
      const next = nextModel(w, m.model!);
      if (!next) return w.emit('warn', `Model ${m.model} is already the smartest model ever created.`);
      m.model = next;
      return w.emit('info', `Upgraded ${m.type} to model ${next}.`);
    }
    case 'automate': return climb(w, a.x, a.y, +1);
    case 'rehire': return climb(w, a.x, a.y, -1);
    case 'startTraining': return startTraining(w, a.research, a.x, a.y);
    case 'buy': return buyUpgrade(w, a.upgrade);
    case 'pitch': return buyPitch(w);
    case 'clearJam': return clearJam(w, a.x, a.y);
    case 'move': return move(w, a);
    case 'blueprintPlace': return blueprintPlace(w, a.model, a.piece, a.x, a.y);
    case 'blueprintRemove': {
      if (!designerReady(w, a.model)) return;
      const bp = editableBlueprint(w.state, a.model);
      bp.draft = bp.draft!.filter((p) => p.x !== a.x || p.y !== a.y);
      return;
    }
    case 'blueprintApply': return blueprintApply(w, a.model);
    case 'skipTutorial': return skipTutorial(w);
    case 'dismissTip': {
      const seen = w.state.tutorial.tipsSeen;
      if (!seen.includes(a.tip)) seen.push(a.tip);
      return;
    }
    case 'blueprintDiscard': {
      if (!designerReady(w, a.model)) return;
      const bp = editableBlueprint(w.state, a.model);
      delete bp.draft;
      return;
    }
  }
}

function designerReady(w: World, model: ModelId): boolean {
  if (!modelDesignerUnlocked(w.state)) {
    w.emit('warn', 'The model designer opens when you close the Series A round.');
    return false;
  }
  if (!w.state.unlockedModels.includes(model)) {
    w.emit('warn', `Model ${model} is not available yet.`);
    return false;
  }
  return true;
}

function blueprintPlace(w: World, model: ModelId, piece: PieceType, x: number, y: number): void {
  if (!designerReady(w, model)) return;
  const def = PIECES[piece];
  if (!def) return w.emit('warn', `Unknown piece ${piece}.`);
  if (!inBlueprint(x, y)) return w.emit('warn', 'Outside the blueprint.');
  const bp = editableBlueprint(w.state, model);
  const draft = bp.draft!.filter((p) => p.x !== x || p.y !== y);
  const same = draft.filter((p) => p.piece === piece).length;
  if (same >= def.max) {
    return w.emit(
      'warn',
      piece === 'decode'
        ? 'Only one decode loop: decoding is sequential, each token waits for the one before, so a second loop cannot help.'
        : `A blueprint holds at most ${def.max} ${def.name.toLowerCase()}${def.max > 1 ? 's' : ''}.`,
    );
  }
  draft.push({ piece, x, y });
  bp.draft = draft;
}

function blueprintApply(w: World, model: ModelId): void {
  if (!designerReady(w, model)) return;
  const bp = editableBlueprint(w.state, model);
  const check = checkBlueprint(bp.draft!);
  if (!check.valid) return w.emit('warn', `Model ${model} can't run this blueprint: ${check.errors[0]}`);
  bp.applied = bp.draft!;
  delete bp.draft;
  w.emit('success', `Model ${model} redeployed with the new blueprint. Same model, new speed: no training needed.`);
}

/**
 * Move a building one step along its job ladder (Design doc: "From humans to AI"): up = automate,
 * down = rehire. Steps unlock with the building they turn into.
 */
function climb(w: World, x: number, y: number, by: 1 | -1): void {
  const e = w.entityAt(x, y);
  const pos = e && w.isMachine(e) ? ladderPosition(e) : null;
  if (!e || !pos) return w.emit('warn', by > 0 ? 'Only offices, human jobs and agents can be automated.' : 'Nobody can be rehired there.');
  const step = pos.ladder[pos.index + by];
  if (!step) {
    return w.emit(
      'warn',
      by > 0 ? 'Fully automated already. Nobody left to replace.' : 'That job is already done by a human.',
    );
  }
  if (!isUnlocked(w.state, step.type))
    return w.emit('warn', `${step.title} is not available yet: close the next funding round, or buy its upgrade in Research.`);
  // Automating costs the next step's price; rehiring is free and refunds nothing.
  if (by > 0) {
    const price = step.price ?? 0;
    if (!pay(w, price, `automating to ${step.title}`)) return;
    if (w.state.campaign && price > 0) e.paid = (e.paid ?? 0) + price;
  }
  becomeStep(w, e as MachineEntity, step);
  w.emit('info', step.arrive.replaceAll('{name}', humanName(e.id)));
}

export function nextModel(w: World, current: ModelId): ModelId | undefined {
  const order = modelOrder(current);
  return MODELS.map((m) => m.id)
    .filter((id) => w.state.unlockedModels.includes(id) && modelOrder(id) > order)
    .sort((a, b) => modelOrder(a) - modelOrder(b))[0];
}

/** Whether `type` fits with its top-left cell at (x, y): inside the map and on free cells of its layer. */
export function canPlace(w: World, type: EntityType, x: number, y: number): { ok: boolean; reason?: string } {
  if (!isUnlocked(w.state, type)) return { ok: false, reason: 'Locked: finish the current onboarding step first.' };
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

export function place(w: World, type: EntityType, x: number, y: number, dir: Dir, model?: ModelId, tier = 0): void {
  const fit = canPlace(w, type, x, y);
  if (!fit.ok) return w.emit('warn', fit.reason!);
  const connection = type === 'belt' || isLine(type);
  if (!connection) tier = 0;
  else if (!Number.isInteger(tier) || !tierOpen(w.state, type, tier))
    return w.emit('warn', `${tiersOf(type)[tier]?.name ?? 'That tier'} is not open yet: buy it in Research.`);
  const id = w.state.nextId++;
  let entity: Entity;
  if (type === 'belt') {
    entity = { id, type, x, y, dir, tier, item: null, progress: 0 };
  } else if (isLine(type)) {
    entity = { id, type, x, y, dir, tier };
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
  const paid = payToBuild(w, type, tier);
  if (paid === null) return;
  if (paid > 0) entity.paid = paid;
  w.state.entities[id] = entity;
  w.invalidate();
}

/**
 * The Upgrade tool on a belt or line: raise it to the fastest open tier, paying the difference in
 * price (refunds on removal then give back the whole amount paid).
 */
function raiseTier(w: World, e: Entity): void {
  const type = e.type as ConnectionType;
  const tiers = tiersOf(type);
  const target = bestTier(w.state, type);
  const now = (e as { tier: number }).tier;
  if (now >= target) {
    const next = tiers[now + 1];
    return w.emit('warn', next ? `${tiers[now]!.name}: already the fastest open tier. ${next.name}s open in Research.` : `${tiers[now]!.name}: already the fastest there is.`);
  }
  const cost = priceOf(type, target) - priceOf(type, now);
  if (!pay(w, cost, `a ${tiers[target]!.name.toLowerCase()}`)) return;
  if (w.state.campaign) e.paid = (e.paid ?? 0) + cost;
  (e as { tier: number }).tier = target;
  w.invalidate();
}

export function remove(w: World, x: number, y: number, layer?: 'building' | LineType): void {
  const layers = layer ? [layer] : (['building', 'computeLine', 'powerLine'] as const);
  for (const l of layers) {
    const e = w.entityAt(x, y, l);
    if (e) {
      refund(w, e.paid ?? 0);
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
    return w.emit('warn', `${r.name} needs the ${roundOf(r.requiresMilestone)} round closed first.`);
  if (!w.computeNetworkAt(x, y))
    return w.emit('warn', 'Pick a compute line or server to train on.');
  if (!pay(w, r.price, r.name)) return;
  w.state.training = { research: r.id, x, y, progress: 0 };
  w.emit('info', `${r.name} started. Production will slow while the GPUs dream.`);
}

function roundOf(milestone: number): string {
  return MILESTONES.find((m) => m.index === milestone)?.round ?? `milestone ${milestone}`;
}

export function clearJam(w: World, x: number, y: number): void {
  const e = w.entityAt(x, y);
  if (!e) return;
  const belts: BeltEntity[] = [];
  if (e.type === 'belt') belts.push(e);
  else if (!isLine(e.type)) {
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
  if (e.type !== 'belt' && !isLine(e.type)) (e as MachineEntity).jammed = false;
}
