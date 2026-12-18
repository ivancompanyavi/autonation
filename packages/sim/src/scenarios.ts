import type { ModelId } from './config';
import { Sim } from './sim';
import type { Action, Dir, LineType } from './types';

const N: Dir = 0, E: Dir = 1, S: Dir = 2, W: Dir = 3;

export interface BasicLineOptions {
  seed?: number;
  coderModel?: ModelId;
  /** false builds the line without a reviewer (coder belts straight to the assembler) */
  reviewer?: boolean;
  reviewerModel?: ModelId;
  /** models to unlock up front (for tests that skip the training run) */
  unlock?: ModelId[];
}

/** Grid positions of the basic line's key machines, for tests and the UI. */
export const BASIC_LINE = {
  coalMine: { x: 2, y: 2 },
  generatorA: { x: 6, y: 2 },
  generatorB: { x: 3, y: 6 },
  dataMine: { x: 10, y: 9 },
  server: { x: 14, y: 6 },
  coder: { x: 14, y: 9 },
  reviewer: { x: 16, y: 9 },
  trash: { x: 16, y: 12 },
  assembler: { x: 19, y: 8 },
  shipIt: { x: 24, y: 9 },
  /** a compute-line cell, used to pick the network for a training run */
  computeCell: { x: 15, y: 8 },
  /** the belt cell feeding the assembler */
  assemblerInput: { x: 18, y: 9 },
} as const;

function line(type: LineType, x0: number, y0: number, x1: number, y1: number): Action[] {
  const out: Action[] = [];
  for (let y = Math.min(y0, y1); y <= Math.max(y0, y1); y++)
    for (let x = Math.min(x0, x1); x <= Math.max(x0, x1); x++) out.push({ kind: 'place', type, x, y });
  return out;
}

function belts(cells: Array<[number, number, Dir]>): Action[] {
  return cells.map(([x, y, dir]) => ({ kind: 'place', type: 'belt', x, y, dir }));
}

/**
 * The "first hour" line from the design doc: coal mine feeding 2 generators, data mine,
 * server, coder, reviewer, assembler and Ship it.
 */
export function basicLineActions(opts: BasicLineOptions = {}): Action[] {
  const L = BASIC_LINE;
  const withReviewer = opts.reviewer ?? true;
  const actions: Action[] = [
    // Coal: the mine has two output ports on its east side, it alternates between their belts.
    { kind: 'place', type: 'coalMine', ...L.coalMine, dir: E },
    ...belts([[4, 2, E], [5, 2, E]]),
    { kind: 'place', type: 'generator', ...L.generatorA, dir: E },
    ...belts([[4, 3, S], [4, 4, S], [4, 5, S]]),
    { kind: 'place', type: 'generator', ...L.generatorB, dir: S },
    // Power: each line touches a power port. A spur from generator A down to a trunk along row 8.
    ...line('powerLine', 8, 2, 8, 7),
    ...line('powerLine', 3, 8, 18, 8),
    // Data and compute.
    { kind: 'place', type: 'dataMine', ...L.dataMine, dir: E },
    { kind: 'place', type: 'server', ...L.server, dir: E },
    ...line('computeLine', 13, 8, 17, 8),
    ...belts([[12, 9, E], [13, 9, E]]),
    { kind: 'place', type: 'coder', ...L.coder, dir: E, model: opts.coderModel ?? '1.0' },
    ...belts([[15, 9, E]]),
  ];
  if (withReviewer) {
    actions.push(
      { kind: 'place', type: 'reviewer', ...L.reviewer, dir: E, model: opts.reviewerModel ?? '1.0' },
      // Rejects leave by the reviewer's reject port (south when facing east).
      ...belts([[16, 10, S], [16, 11, S]]),
      { kind: 'place', type: 'trash', ...L.trash, dir: S },
    );
  } else {
    actions.push(...belts([[16, 9, E]]));
  }
  actions.push(
    ...belts([[17, 9, E], [18, 9, E]]),
    { kind: 'place', type: 'assembler', ...L.assembler, dir: E },
    ...belts([[22, 9, E], [23, 9, E]]),
    { kind: 'place', type: 'shipIt', ...L.shipIt, dir: E },
  );
  return actions;
}

export function basicLine(opts: BasicLineOptions = {}): Sim {
  const sim = Sim.create(opts.seed ?? 42);
  for (const m of opts.unlock ?? []) {
    if (!sim.state.unlockedModels.includes(m)) {
      sim.state.unlockedModels.push(m);
      sim.state.stats.shippedSince[m] = 0;
    }
  }
  for (const a of basicLineActions(opts)) sim.queue(a);
  sim.applyPending();
  return sim;
}

export { N, E, S, W };

// ------------------------------------------------------------------ the Garage: humans only

/** Grid positions of the Garage line's key machines: two developers, a senior reviewer, no AI, no power. */
export const GARAGE_LINE = {
  consultancy: { x: 2, y: 14 },
  ticketBoard: { x: 2, y: 4 },
  deskA: { x: 8, y: 4 },
  deskB: { x: 8, y: 9 },
  coffeeA: { x: 5, y: 5 },
  coffeeB: { x: 5, y: 10 },
  coffeeSenior: { x: 13, y: 6 },
  senior: { x: 12, y: 9 },
  trash: { x: 12, y: 12 },
  assembler: { x: 15, y: 8 },
  shipIt: { x: 20, y: 9 },
} as const;

export interface GarageLineOptions {
  seed?: number;
  /** false leaves out the coffee machines: the developers work tired */
  coffee?: boolean;
  /** false belts the developers straight to the assembler, without a senior reviewer */
  reviewer?: boolean;
}

/**
 * The Garage from the design doc ("From humans to AI"): a ticket board feeds two developer desks,
 * each with its own coffee machine; a senior reviewer checks their code before the assembler.
 */
export function garageLineActions(opts: GarageLineOptions = {}): Action[] {
  const G = GARAGE_LINE;
  const coffee = opts.coffee ?? true;
  const reviewer = opts.reviewer ?? true;
  const a: Action[] = [
    { kind: 'place', type: 'consultancy', ...G.consultancy, dir: E },
    { kind: 'place', type: 'ticketBoard', ...G.ticketBoard, dir: E },
    // Tickets: the board's top port feeds desk A along row 4; its bottom port runs down to desk B on row 9.
    ...belts([[4, 4, E], [5, 4, E], [6, 4, E], [7, 4, E]]),
    { kind: 'place', type: 'devDesk', ...G.deskA, dir: E },
    ...belts([[4, 5, S], [4, 6, S], [4, 7, S], [4, 8, S], [4, 9, E], [5, 9, E], [6, 9, E], [7, 9, E]]),
    { kind: 'place', type: 'devDesk', ...G.deskB, dir: E },
  ];
  if (coffee) {
    a.push(
      // Each desk's coffee port is on its south side: a belt pointing north brings the cups.
      { kind: 'place', type: 'coffeeMachine', ...G.coffeeA, dir: E },
      ...belts([[7, 5, E], [8, 5, N]]),
      { kind: 'place', type: 'coffeeMachine', ...G.coffeeB, dir: E },
      ...belts([[7, 10, E], [8, 10, N]]),
    );
  }
  // Code: both desks join a trunk down column 10, then east along row 9.
  a.push(...belts([[9, 4, E], [10, 4, S], [10, 5, S], [10, 6, S], [10, 7, S], [10, 8, S], [9, 9, E], [10, 9, E], [11, 9, E]]));
  if (reviewer) {
    a.push(
      { kind: 'place', type: 'seniorDesk', ...G.senior, dir: E },
      // Rejects leave south to a trash; the senior's coffee comes in from the north.
      ...belts([[12, 10, S], [12, 11, S]]),
      { kind: 'place', type: 'trash', ...G.trash, dir: S },
    );
    if (coffee) a.push({ kind: 'place', type: 'coffeeMachine', ...G.coffeeSenior, dir: W }, ...belts([[12, 7, S], [12, 8, S]]));
  } else {
    a.push(...belts([[12, 9, E]]));
  }
  a.push(
    ...belts([[13, 9, E], [14, 9, E]]),
    { kind: 'place', type: 'assembler', ...G.assembler, dir: E },
    ...belts([[18, 9, E], [19, 9, E]]),
    { kind: 'place', type: 'shipIt', ...G.shipIt, dir: E },
  );
  return a;
}

export function garageLine(opts: GarageLineOptions = {}): Sim {
  const sim = Sim.create(opts.seed ?? 42);
  for (const a of garageLineActions(opts)) sim.queue(a);
  sim.applyPending();
  return sim;
}

/** Copies of the basic line stacked 12 rows apart: a mid-size factory (5 copies ≈ 225 entities) for scale tests and the benchmark. */
export function bigFactory(seed: number, copies = 5): Sim {
  const sim = Sim.create(seed);
  for (let copy = 0; copy < copies; copy++)
    for (const a of basicLineActions()) sim.queue('x' in a ? { ...a, y: a.y + copy * 12 } : a);
  sim.applyPending();
  return sim;
}
