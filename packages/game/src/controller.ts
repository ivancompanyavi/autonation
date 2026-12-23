import {
  FlowRates,
  Sim,
  TICKS_PER_SECOND,
  garageLineActions,
  seriesALineActions,
  sizeOf,
  type Action,
  type Dir,
  type EntityType,
  type LineType,
  type ModelId,
  type SimEvent,
  isAgent,
  isLine,
  connectionTiers,
  modelDesignerUnlocked,
} from '@autonation/sim';

export type Tool =
  | { kind: 'inspect' }
  | { kind: 'place'; type: EntityType }
  | { kind: 'remove' }
  | { kind: 'clearJam' }
  | { kind: 'upgrade' }
  | { kind: 'automate' }
  | { kind: 'train' }
  | { kind: 'move' };

export interface Rect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

const SAVE_KEY = 'autonation-save';

/**
 * Owns the Sim and the clock. The renderer and the UI read from it and only change the game
 * by queueing actions, so the simulation stays the single source of truth.
 */
export type Layer = 'building' | LineType;
export interface Cell {
  x: number;
  y: number;
  layer?: Layer;
}

export class Controller {
  sim: Sim;
  tool: Tool = { kind: 'inspect' };
  dir: Dir = 1;
  model: ModelId = '1.0';
  speed = 1;
  hover: Cell | null = null;
  selected: Cell | null = null;
  /** Move tool: the selected area, a box being dragged out, and a selection being dragged. */
  selection: Rect | null = null;
  box: { x: number; y: number } | null = null;
  grab: { x: number; y: number; dx: number; dy: number } | null = null;
  log: SimEvent[] = [];
  /** Which window is open over the map, if any. */
  overlay: { kind: 'rounds' } | { kind: 'growth' } | { kind: 'research' } | { kind: 'designer'; model: ModelId } | null = null;
  /** model designer: the piece the next tap places (null: tap removes) */
  designerPiece: string | null = 'cable';
  private lastTap: { x: number; y: number; at: number } | null = null;
  /** rolling per-minute input/output averages, sampled from the sim */
  readonly rates = new FlowRates();
  private acc = 0;
  private listeners: Array<() => void> = [];

  constructor() {
    this.sim = Sim.create(Date.now() >>> 0, { tutorial: true });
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

  /** Belts and lines are laid at the fastest tier the sim says is open. */
  layTier(type: EntityType): { tier?: number } {
    return type === 'belt' || isLine(type) ? { tier: connectionTiers(this.sim, type).lay } : {};
  }

  act(action: Action): void {
    this.sim.queue(this.gesture === null || action.kind === 'undo' ? action : { ...action, group: this.gesture });
  }

  /** Build actions between pointer down and up (one drag) share a group, so one undo reverts them all. */
  private gesture: number | null = null;
  private gestures = 0;
  beginGesture(): void {
    this.gesture = ++this.gestures;
  }
  endGesture(): void {
    this.gesture = null;
  }

  undo(): void {
    this.act({ kind: 'undo' });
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
    this.sim = Sim.create(Date.now() >>> 0, { tutorial: true });
    this.log = [];
    this.overlay = null;
    this.say('New game. A garage and a dream. Build a university and a product department, then an office to turn them into code.');
  }

  /** The Series A line (people and AI together) in a sandbox. */
  loadSampleLine(): void {
    this.sim = Sim.create(42);
    for (const a of seriesALineActions()) this.sim.queue(a);
    this.sim.applyPending();
    this.log = [];
    this.overlay = null;
    this.say('Loaded the Series A sample line: juniors and user stories feed a Copilot office (coal → generator → server powers it); bugs make intermediates, a hackathon hall makes seniors, and seniors review every code block before the assembler and the shipping dock.');
  }

  /** The people-run garage chain (university, product owner, office, bug bash, the shipping dock) in a sandbox. */
  loadGarageLine(): void {
    this.sim = Sim.create(42);
    for (const a of garageLineActions()) this.sim.queue(a);
    this.sim.applyPending();
    this.log = [];
    this.overlay = null;
    this.say('Loaded the garage line: university and product department feed an office; its bugs go to a bug bash room that trains intermediates.');
  }

  skipTutorial(): void {
    this.act({ kind: 'skipTutorial' });
  }

  save(): void {
    localStorage.setItem(SAVE_KEY, this.sim.serialize());
    this.say('Game saved.', 'success');
  }

  load(): void {
    const json = localStorage.getItem(SAVE_KEY);
    if (!json) return this.say('No saved game yet.', 'warn');
    this.sim = Sim.deserialize(json);
    this.overlay = null;
    this.say('Game loaded.', 'success');
  }

  /** Shift is held: keep the building tool after placing one (set in ui/keyboard.ts). */
  keepTool = false;

  setTool(tool: Tool): void {
    this.tool = tool;
    if (tool.kind !== 'move') this.clearSelection();
    this.changed();
  }

  // ------------------------------------------------------------------ move tool

  clearSelection(): void {
    this.selection = null;
    this.box = null;
    this.grab = null;
  }

  selectedIds(): number[] {
    const s = this.selection;
    return s ? this.sim.entitiesInRect(s.x0, s.y0, s.x1, s.y1) : [];
  }

  private inSelection(x: number, y: number): boolean {
    const s = this.selection;
    return !!s && x >= s.x0 && x <= s.x1 && y >= s.y0 && y <= s.y1;
  }

  /** Press: grab the selection if the press is inside it, otherwise start a new box. */
  movePress(x: number, y: number): void {
    if (this.inSelection(x, y)) {
      this.grab = { x, y, dx: 0, dy: 0 };
    } else {
      this.selection = null;
      this.box = { x, y };
      this.selection = { x0: x, y0: y, x1: x, y1: y };
    }
  }

  moveDragTo(x: number, y: number): void {
    if (this.grab) {
      this.grab.dx = x - this.grab.x;
      this.grab.dy = y - this.grab.y;
    } else if (this.box) {
      this.selection = {
        x0: Math.min(this.box.x, x),
        y0: Math.min(this.box.y, y),
        x1: Math.max(this.box.x, x),
        y1: Math.max(this.box.y, y),
      };
    }
  }

  /** Release: drop a dragged selection, or finish a box (a single click selects the building under it). */
  moveRelease(): void {
    const s = this.selection;
    if (this.grab && s) {
      const { dx, dy } = this.grab;
      this.grab = null;
      if (dx === 0 && dy === 0) return;
      if (!this.sim.canMove(s.x0, s.y0, s.x1, s.y1, dx, dy)) {
        this.say("Can't move there: it's blocked or off the map.", 'warn');
        return;
      }
      this.act({ kind: 'move', ...s, dx, dy });
      this.selection = { x0: s.x0 + dx, y0: s.y0 + dy, x1: s.x1 + dx, y1: s.y1 + dy };
      return;
    }
    if (this.box && s) {
      this.box = null;
      if (s.x0 === s.x1 && s.y0 === s.y1) {
        const e = this.sim.entityAt(s.x0, s.y0);
        if (e && e.type !== 'belt') {
          const size = sizeOf(e.type);
          this.selection = { x0: e.x, y0: e.y, x1: e.x + size - 1, y1: e.y + size - 1 };
        }
      }
      if (this.selectedIds().length === 0) this.selection = null;
    }
  }

  /** Nudge the selection one cell with the arrow keys. */
  nudge(dx: number, dy: number): void {
    const s = this.selection;
    if (!s) return;
    this.grab = { x: 0, y: 0, dx, dy };
    this.moveRelease();
  }

  /** Handle a click on cell (x, y) with the current tool. */
  /** `layer` is what the pointer is on when a cell holds several things (e.g. a power and a compute line). */
  click(x: number, y: number, right: boolean, layer?: Layer): void {
    if (right) {
      this.act({ kind: 'remove', x, y, ...(layer ? { layer } : {}) });
      return;
    }
    const t = this.tool;
    switch (t.kind) {
      case 'inspect': {
        this.selected = { x, y, ...(layer ? { layer } : {}) };
        // Double-click (or double-tap) an agent: open its model's blueprint.
        const now = performance.now();
        const again = this.lastTap && this.lastTap.x === x && this.lastTap.y === y && now - this.lastTap.at < 400;
        this.lastTap = again ? null : { x, y, at: now };
        const e = this.sim.entityAt(x, y);
        if (again && e && isAgent(e.type) && 'model' in e && e.model) this.openDesigner(e.model);
        this.changed();
        break;
      }
      case 'place': {
        // A building is placed once: back to Inspect, so the next tap doesn't build another
        // (hold Shift to keep placing). Belts and lines stay selected, since they are painted.
        const once = t.type !== 'belt' && !isLine(t.type) && !this.keepTool && this.sim.canPlace(t.type, x, y).ok;
        this.act({ kind: 'place', type: t.type, x, y, dir: this.dir, model: this.model, ...this.layTier(t.type) });
        if (once) this.setTool({ kind: 'inspect' });
        break;
      }
      case 'remove':
        this.act({ kind: 'remove', x, y, ...(layer ? { layer } : {}) });
        break;
      case 'clearJam':
        this.act({ kind: 'clearJam', x, y });
        break;
      case 'upgrade':
        this.act({ kind: 'upgrade', x, y });
        break;
      case 'automate':
        this.act({ kind: 'automate', x, y });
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

  /** Open the model designer for `model`, or explain when it unlocks. */
  openDesigner(model: ModelId): void {
    if (!modelDesignerUnlocked(this.sim.state)) {
      this.say('The model designer opens when you close the Series A round. Until then, models are black boxes.', 'warn');
      return;
    }
    this.overlay = { kind: 'designer', model };
    this.changed();
  }

  closeOverlay(): void {
    this.overlay = null;
    this.changed();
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
