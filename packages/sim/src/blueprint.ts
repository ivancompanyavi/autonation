/**
 * Inside the agent: model blueprints (Design doc: "Inside the agent").
 *
 * A blueprint is a small grid of inference pieces and cables. As with power and compute lines on
 * the map, touching cables form one link and every piece beside a link joins it; pieces that only
 * touch each other are not connected.
 * Every agent running a model uses that model's applied blueprint; the player edits a draft and
 * applies it once it works. The blueprint changes speed, power and compute, never the defect rate.
 */
import {
  BLUEPRINT_HEIGHT,
  BLUEPRINT_TUNING as T,
  BLUEPRINT_WIDTH,
  DEFAULT_BLUEPRINT,
  MILESTONES,
  PIECES,
  type AgentStats,
  type ModelId,
  type PieceType,
  type PlacedPiece,
} from './config';
import type { GameState, ModelBlueprint } from './types';

/** Anything that holds blueprints: the game state, or nothing for spec-sheet numbers. */
export type BlueprintSource = Pick<GameState, 'blueprints'> | null;

export interface BlueprintCheck {
  /** every required piece is there and connected: agents can run it */
  valid: boolean;
  /** what stops it from working */
  errors: string[];
  /** pieces that are placed but do nothing */
  notes: string[];
  /** prefill pieces working in parallel */
  prefillLanes: number;
  kvCache: boolean;
  draftModel: boolean;
}

export interface BlueprintEffect {
  /** multiplier on the model's cycle ticks */
  cycle: number;
  /** multiplier on the model's compute */
  compute: number;
  /** MW added on top of the model's power */
  power: number;
}

const NEUTRAL: BlueprintEffect = { cycle: 1, compute: 1, power: 0 };

export function inBlueprint(x: number, y: number): boolean {
  return x >= 0 && y >= 0 && x < BLUEPRINT_WIDTH && y < BLUEPRINT_HEIGHT;
}

function touching(a: { x: number; y: number }, b: { x: number; y: number }): boolean {
  return Math.abs(a.x - b.x) + Math.abs(a.y - b.y) === 1;
}

/** For each piece (not cable), the cable links (groups of touching cables) it sits beside. */
function cableLinks(pieces: readonly PlacedPiece[]): Map<PlacedPiece, Set<number>> {
  const cables = pieces.filter((p) => p.piece === 'cable');
  const link = new Map<PlacedPiece, number>();
  let next = 0;
  for (const c of cables) {
    if (link.has(c)) continue;
    const id = next++;
    const queue = [c];
    link.set(c, id);
    while (queue.length) {
      const a = queue.shift()!;
      for (const b of cables) if (!link.has(b) && touching(a, b)) (link.set(b, id), queue.push(b));
    }
  }
  const out = new Map<PlacedPiece, Set<number>>();
  for (const p of pieces) {
    if (p.piece === 'cable') continue;
    out.set(p, new Set(cables.filter((c) => touching(c, p)).map((c) => link.get(c)!)));
  }
  return out;
}

/** Whether a layout works, and what each optional piece contributes. */
export function checkBlueprint(pieces: readonly PlacedPiece[]): BlueprintCheck {
  const errors: string[] = [];
  const notes: string[] = [];
  const links = cableLinks(pieces);
  const parts = [...links.keys()];
  const of = (t: PieceType) => parts.filter((p) => p.piece === t);
  for (const [type, def] of Object.entries(PIECES) as [PieceType, (typeof PIECES)[PieceType]][]) {
    if (def.required && of(type).length === 0) errors.push(`Needs a ${def.name.toLowerCase()}.`);
  }
  const linked = (a: PlacedPiece, b: PlacedPiece) => [...links.get(a)!].some((l) => links.get(b)!.has(l));

  // Everything cabled to the tokenizer, directly or through other pieces.
  const group = new Set<PlacedPiece>();
  const start = of('tokenizer')[0];
  if (start) {
    const queue = [start];
    group.add(start);
    while (queue.length) {
      const p = queue.shift()!;
      for (const q of parts) if (!group.has(q) && linked(p, q)) (group.add(q), queue.push(q));
    }
  }
  const cabled = (a: PieceType, b: PieceType) =>
    parts.some((p) => p.piece === a && group.has(p) && parts.some((q) => q.piece === b && group.has(q) && linked(p, q)));

  if (errors.length === 0) {
    if (!cabled('tokenizer', 'prefill')) errors.push('Cable the tokenizer to a prefill.');
    if (!cabled('decode', 'prefill')) errors.push('Cable the decode loop to a prefill that is cabled to the tokenizer.');
    if (!cabled('sampler', 'decode')) errors.push('Cable the sampler to the decode loop.');
  }

  for (const p of parts) {
    if (!group.has(p) && p.piece !== 'tokenizer') notes.push(`${PIECES[p.piece].name} isn't cabled to the rest, so it does nothing.`);
  }
  if (parts.some((p) => parts.some((q) => touching(p, q) && !linked(p, q))))
    notes.push('Pieces that only touch each other are not connected: run a cable beside both.');
  const kvCache = cabled('kvCache', 'decode');
  const draftModel = cabled('draftModel', 'decode');
  for (const [t, on] of [['kvCache', kvCache], ['draftModel', draftModel]] as const) {
    if (!on && of(t).some((p) => group.has(p))) notes.push(`${PIECES[t].name} must be cabled to the decode loop to help.`);
  }
  const prefillLanes = of('prefill').filter((p) => group.has(p)).length;
  return { valid: errors.length === 0, errors, notes: [...new Set(notes)], prefillLanes, kvCache, draftModel };
}

/** What a working layout does to an agent's numbers. */
export function blueprintEffect(pieces: readonly PlacedPiece[]): BlueprintEffect {
  const c = checkBlueprint(pieces);
  if (!c.valid) return NEUTRAL;
  const lanes = Math.max(1, c.prefillLanes);
  const decode = (c.kvCache ? T.kvCacheDecode : 1) * (c.draftModel ? T.draftModelDecode : 1);
  return {
    cycle: T.prefillShare / lanes + T.decodeShare * decode,
    compute: (1 + T.extraPrefillCompute * (lanes - 1)) * (c.draftModel ? 1 + T.draftModelCompute : 1),
    power: c.kvCache ? T.kvCachePower : 0,
  };
}

/** The blueprint agents of `model` run: the applied one, or the default. */
export function appliedBlueprint(src: BlueprintSource, model: ModelId): readonly PlacedPiece[] {
  return src?.blueprints?.[model]?.applied ?? DEFAULT_BLUEPRINT;
}

/** The draft the player is editing for `model`. */
export function draftBlueprint(src: BlueprintSource, model: ModelId): readonly PlacedPiece[] {
  const bp = src?.blueprints?.[model];
  return bp?.draft ?? bp?.applied ?? DEFAULT_BLUEPRINT;
}

/** An agent's spec-sheet numbers after its model's blueprint. */
export function withBlueprint(stats: AgentStats, effect: BlueprintEffect): AgentStats {
  return {
    cycleTicks: Math.max(1, Math.round(stats.cycleTicks * effect.cycle)),
    compute: Math.round(stats.compute * effect.compute),
    power: stats.power + effect.power,
  };
}

export function modelDesignerUnlocked(state: Pick<GameState, 'milestonesReached'>): boolean {
  return MILESTONES.some((m) => m.unlocksModelDesigner && state.milestonesReached.includes(m.index));
}

/** The editable record for `model`, created on first edit from what agents run now. */
export function editableBlueprint(state: GameState, model: ModelId): ModelBlueprint {
  state.blueprints ??= {};
  const bp = (state.blueprints[model] ??= { applied: DEFAULT_BLUEPRINT.map((p) => ({ ...p })) });
  bp.draft ??= bp.applied.map((p) => ({ ...p }));
  return bp;
}
