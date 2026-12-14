import {
  FlowRates,
  Sim,
  TICKS_PER_SECOND,
  basicLineActions,
  type Action,
  type Dir,
  type EntityType,
  type ModelId,
  type SimEvent,
} from '@autonation/sim';

export type Tool =
  | { kind: 'inspect' }
  | { kind: 'place'; type: EntityType }
  | { kind: 'remove' }
  | { kind: 'clearJam' }
  | { kind: 'upgrade' }
  | { kind: 'train' };

const SAVE_KEY = 'autonation-save';

/**
 * Owns the Sim and the clock. The renderer and the UI read from it and only change the game
 * by queueing actions, so the simulation stays the single source of truth.
 */
export class Controller {
  sim: Sim;
  tool: Tool = { kind: 'inspect' };
  dir: Dir = 1;
  model: ModelId = '1.0';
  speed = 1;
  hover: { x: number; y: number } | null = null;
  selected: { x: number; y: number } | null = null;
  log: SimEvent[] = [];
  /** rolling per-minute input/output averages, sampled from the sim */
  readonly rates = new FlowRates();
  private acc = 0;
  private listeners: Array<() => void> = [];

  constructor() {
    this.sim = Sim.create(Date.now() >>> 0);
  }

  onChange(fn: () => void): void {
    this.listeners.push(fn);
  }

  changed(): void {
    for (const fn of this.listeners) fn();
  }

  /** Advance the simulation by real elapsed time (ms). Returns true if any tick ran. */
  update(deltaMs: number): boolean {
    if (this.speed === 0) {
      // Still apply queued actions while paused so building feels immediate.
      if (this.sim.state.pending.length) this.record(this.sim.applyPending());
      return false;
    }
    this.acc += Math.min(deltaMs, 250) * this.speed;
    const tickMs = 1000 / TICKS_PER_SECOND;
    let ran = false;
    while (this.acc >= tickMs) {
      this.acc -= tickMs;
      this.record(this.sim.step());
      this.rates.sample(this.sim);
      ran = true;
    }
    if (!ran && this.sim.state.pending.length) this.record(this.sim.applyPending());
    return ran;
  }

  /** Fraction of the next tick already elapsed, for smooth item motion. */
  get alpha(): number {
    return this.speed === 0 ? 0 : Math.min(1, this.acc / (1000 / TICKS_PER_SECOND));
  }

  act(action: Action): void {
    this.sim.queue(action);
  }

  private record(events: SimEvent[]): void {
    if (!events.length) return;
    this.log.push(...events);
    if (this.log.length > 200) this.log.splice(0, this.log.length - 200);
    this.changed();
  }

  say(text: string, level: SimEvent['level'] = 'info'): void {
    this.record([{ tick: this.sim.state.tick, level, text }]);
  }

  newGame(): void {
    this.sim = Sim.create(Date.now() >>> 0);
    this.log = [];
    this.say('New game. The board wants AI. Build a coal line first.');
  }

  loadSampleLine(): void {
    this.sim = Sim.create(42);
    for (const a of basicLineActions()) this.sim.queue(a);
    this.sim.applyPending();
    this.log = [];
    this.say('Loaded the sample line from the design doc (coal → power, data → coder → reviewer → assembler → Ship it).');
  }

  save(): void {
    localStorage.setItem(SAVE_KEY, this.sim.serialize());
    this.say('Game saved.', 'success');
  }

  load(): void {
    const json = localStorage.getItem(SAVE_KEY);
    if (!json) return this.say('No saved game yet.', 'warn');
    this.sim = Sim.deserialize(json);
    this.say('Game loaded.', 'success');
  }

  setTool(tool: Tool): void {
    this.tool = tool;
    this.changed();
  }

  /** Handle a click on cell (x, y) with the current tool. */
  click(x: number, y: number, right: boolean): void {
    if (right) {
      this.act({ kind: 'remove', x, y });
      return;
    }
    const t = this.tool;
    switch (t.kind) {
      case 'inspect':
        this.selected = { x, y };
        this.changed();
        break;
      case 'place':
        this.act({ kind: 'place', type: t.type, x, y, dir: this.dir, model: this.model });
        break;
      case 'remove':
        this.act({ kind: 'remove', x, y });
        break;
      case 'clearJam':
        this.act({ kind: 'clearJam', x, y });
        break;
      case 'upgrade':
        this.act({ kind: 'upgrade', x, y });
        break;
      case 'train': {
        const research = this.sim.availableResearch()[0];
        if (!research) {
          this.say('No research available yet. Reach the next milestone first.', 'warn');
        } else {
          this.act({ kind: 'startTraining', research, x, y });
        }
        this.setTool({ kind: 'inspect' });
        break;
      }
    }
  }

  rotate(): void {
    if (this.tool.kind === 'place') {
      this.dir = ((this.dir + 1) % 4) as Dir;
    } else if (this.hover) {
      this.act({ kind: 'rotate', ...this.hover });
    }
    this.changed();
  }
}
