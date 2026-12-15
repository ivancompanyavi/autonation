/**
 * Inside the agent: model blueprints (Design doc: "Inside the agent").
 *
 * A blueprint is a small grid of inference pieces. Pieces connect when they touch side by side.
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

function touching(a: PlacedPiece, b: PlacedPiece): boolean {
  return Math.abs(a.x - b.x) + Math.abs(a.y - b.y) === 1;
}

/** Whether a layout works, and what each optional piece contributes. */
export function checkBlueprint(pieces: readonly PlacedPiece[]): BlueprintCheck {
  const errors: string[] = [];
  const notes: string[] = [];
  const of = (t: PieceType) => pieces.filter((p) => p.piece === t);
  for (const [type, def] of Object.entries(PIECES) as [PieceType, (typeof PIECES)[PieceType]][]) {
    if (def.required && of(type).length === 0) errors.push(`Needs a ${def.name.toLowerCase()}.`);
  }

  // Everything that touches the tokenizer, directly or through other pieces.
  const group = new Set<PlacedPiece>();
  const start = of('tokenizer')[0];
  if (start) {
    const queue = [start];
    group.add(start);
    while (queue.length) {
      const p = queue.shift()!;
      for (const q of pieces) if (!group.has(q) && touching(p, q)) (group.add(q), queue.push(q));
    }
  }
  const touches = (a: PieceType, b: PieceType) =>
    pieces.some((p) => p.piece === a && group.has(p) && pieces.some((q) => q.piece === b && group.has(q) && touching(p, q)));

  if (errors.length === 0) {
    if (!touches('tokenizer', 'prefill')) errors.push('The tokenizer must touch a prefill.');
    if (!touches('decode', 'prefill')) errors.push('The decode loop must touch a prefill connected to the tokenizer.');
    if (!touches('sampler', 'decode')) errors.push('The sampler must touch the decode loop.');
  }

  for (const p of pieces) {
    if (!group.has(p) && p.piece !== 'tokenizer') notes.push(`${PIECES[p.piece].name} isn't connected, so it does nothing.`);
  }
  const kvCache = touches('kvCache', 'decode');
  const draftModel = touches('draftModel', 'decode');
  for (const [t, on] of [['kvCache', kvCache], ['draftModel', draftModel]] as const) {
    if (!on && of(t).some((p) => group.has(p))) notes.push(`${PIECES[t].name} must touch the decode loop to help.`);
  }
  const prefillLanes = pieces.filter((p) => p.piece === 'prefill' && group.has(p)).length;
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
