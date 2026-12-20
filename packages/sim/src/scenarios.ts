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

// ------------------------------------------------------------------ the Garage: people only

/**
 * Grid positions of the Garage line's key machines: a university and a product owner feed an
 * office; its bugs and more juniors go to a bug bash, whose intermediates loop back into the office.
 */
export const GARAGE_LINE = {
  university: { x: 0, y: 3 },
  productOwner: { x: 0, y: 6 },
  office: { x: 8, y: 4 },
  bugBash: { x: 5, y: 1 },
  assembler: { x: 11, y: 3 },
  shipIt: { x: 16, y: 4 },
} as const;

export interface GarageLineOptions {
  seed?: number;
  /** false leaves out the bug bash: bugs pile up and the office stops */
  bugBash?: boolean;
}

/**
 * The Garage from the design doc ("A new first phase built from people"): a university and a
 * product owner feed an office, which makes code blocks and bugs. The bugs and more juniors go to a
 * bug bash; its intermediates join the juniors on their way into the office.
 */
export function garageLineActions(opts: GarageLineOptions = {}): Action[] {
  const G = GARAGE_LINE;
  const a: Action[] = [
    { kind: 'place', type: 'university', ...G.university, dir: E },
    // Juniors: the university's lower port feeds the office along row 4.
    ...belts([[2, 4, E], [3, 4, E], [4, 4, E], [5, 4, E], [6, 4, E], [7, 4, E]]),
    { kind: 'place', type: 'office', ...G.office, dir: E },
    // User stories come into the office's south port.
    { kind: 'place', type: 'productOwner', ...G.productOwner, dir: E },
    ...belts([[2, 6, E], [3, 6, E], [4, 6, E], [5, 6, E], [6, 6, E], [7, 6, E], [8, 6, N], [8, 5, N]]),
    // Code: east into the assembler, then Ship it.
    ...belts([[9, 4, E], [10, 4, E]]),
    { kind: 'place', type: 'assembler', ...G.assembler, dir: E },
    ...belts([[14, 4, E], [15, 4, E]]),
    { kind: 'place', type: 'shipIt', ...G.shipIt, dir: E },
  ];
  if (opts.bugBash ?? true) {
    a.push(
      { kind: 'place', type: 'bugBash', ...G.bugBash, dir: E },
      // Juniors from the university's upper port, round into the bug bash's lower input.
      ...belts([[2, 3, N], [2, 2, E], [3, 2, E], [4, 2, E]]),
      // Bugs leave the office north, loop over the top into the bug bash's upper input.
      ...belts([[8, 3, N], [8, 2, N], [8, 1, N], [8, 0, W], [7, 0, W], [6, 0, W], [5, 0, W], [4, 0, S], [4, 1, E]]),
      // Intermediates drop onto the junior belt into the office.
      ...belts([[7, 2, S], [7, 3, S]]),
    );
  }
  return a;
}

export function garageLine(opts: GarageLineOptions = {}): Sim {
  const sim = Sim.create(opts.seed ?? 42);
  for (const a of garageLineActions(opts)) sim.queue(a);
  sim.applyPending();
  return sim;
}

// ------------------------------------------------------------------ Series A: people and AI together

/**
 * Grid positions of the Series A line's key machines: the Garage's people, one office automated
 * into a Copilot office (so coal, a generator and a server), seniors from a hackathon staffing a
 * senior reviewer, and reviewed code into the assembler.
 */
export const SERIES_A_LINE = {
  university: { x: 0, y: 5 },
  productOwner: { x: 0, y: 8 },
  copilotDesk: { x: 6, y: 6 },
  bugBash: { x: 8, y: 2 },
  coffeeMachine: { x: 9, y: 4 },
  hackathon: { x: 12, y: 2 },
  seniorDesk: { x: 15, y: 6 },
  trash: { x: 15, y: 9 },
  assembler: { x: 17, y: 5 },
  shipIt: { x: 22, y: 6 },
  coalMine: { x: 0, y: 12 },
  generator: { x: 3, y: 12 },
  server: { x: 8, y: 10 },
} as const;

/**
 * The line a player has around Series A (Design doc: "From humans to AI"): a university and a
 * product owner feed a Copilot office; its bugs go to a bug bash, whose intermediates and coffee make
 * seniors at a hackathon; the seniors staff a senior reviewer that checks every code block before the
 * assembler. Coal powers a generator, which powers a server, and both feed the Copilot office.
 */
export function seriesALineActions(): Action[] {
  const L = SERIES_A_LINE;
  return [
    // Juniors: the university's lower port into the Copilot office's west port.
    { kind: 'place', type: 'university', ...L.university, dir: E },
    ...belts([[2, 6, E], [3, 6, E], [4, 6, E], [5, 6, E]]),
    { kind: 'place', type: 'copilotDesk', ...L.copilotDesk, dir: E },
    // User stories round into its south port.
    { kind: 'place', type: 'productOwner', ...L.productOwner, dir: E },
    ...belts([[2, 8, E], [3, 8, E], [4, 8, E], [5, 8, E], [6, 8, N], [6, 7, N]]),
    // Bugs leave north and go into the bug bash's lower input; juniors from the university's upper port into its upper one.
    { kind: 'place', type: 'bugBash', ...L.bugBash, dir: E },
    ...belts([[6, 5, N], [6, 4, N], [6, 3, E], [7, 3, E]]),
    ...belts([[2, 5, N], [2, 4, N], [2, 3, N], [2, 2, E], [3, 2, E], [4, 2, E], [5, 2, E], [6, 2, E], [7, 2, E]]),
    // Intermediates and coffee into the hackathon.
    ...belts([[10, 2, E], [11, 2, E]]),
    { kind: 'place', type: 'coffeeMachine', ...L.coffeeMachine, dir: E },
    ...belts([[11, 4, N], [11, 3, E]]),
    { kind: 'place', type: 'hackathon', ...L.hackathon, dir: E },
    // Seniors down into the senior reviewer's crew port (north).
    ...belts([[14, 3, S], [14, 4, S], [14, 5, E], [15, 5, S]]),
    // Code east into the senior reviewer; rejects south to a trash; reviewed code to the assembler and Ship it.
    ...belts([[7, 6, E], [8, 6, E], [9, 6, E], [10, 6, E], [11, 6, E], [12, 6, E], [13, 6, E], [14, 6, E]]),
    { kind: 'place', type: 'seniorDesk', ...L.seniorDesk, dir: E },
    ...belts([[15, 7, S], [15, 8, S]]),
    { kind: 'place', type: 'trash', ...L.trash, dir: S },
    ...belts([[16, 6, E]]),
    { kind: 'place', type: 'assembler', ...L.assembler, dir: E },
    ...belts([[20, 6, E], [21, 6, E]]),
    { kind: 'place', type: 'shipIt', ...L.shipIt, dir: E },
    // Coal into the generator; its power to the server and the Copilot office, the server's compute to the office.
    { kind: 'place', type: 'coalMine', ...L.coalMine, dir: E },
    ...belts([[2, 12, E]]),
    { kind: 'place', type: 'generator', ...L.generator, dir: E },
    { kind: 'place', type: 'server', ...L.server, dir: E },
    ...line('powerLine', 5, 13, 8, 13),
    ...line('powerLine', 8, 12, 8, 12),
    ...line('powerLine', 7, 5, 7, 12),
    ...line('powerLine', 6, 5, 6, 5),
    ...line('computeLine', 9, 12, 9, 13),
    ...line('computeLine', 7, 13, 8, 13),
    ...line('computeLine', 7, 5, 7, 12),
    ...line('computeLine', 6, 5, 6, 5),
  ];
}

export function seriesALine(seed = 42): Sim {
  const sim = Sim.create(seed);
  for (const a of seriesALineActions()) sim.queue(a);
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
