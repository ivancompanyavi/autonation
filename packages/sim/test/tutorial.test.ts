/** Onboarding (Design doc: onboarding research, Ivan's decisions of Dec 18): steps, the locked toolbar, skip, tips, narrator. */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  MILESTONES,
  NARRATOR_VOICES,
  Sim,
  TUTORIAL,
  activeTip,
  basicLine,
  basicLineActions,
  tutorialView,
  type MachineEntity,
  type SimEvent,
} from '../src/index';
import { newTutorial } from '../src/tutorial';

const run = (sim: Sim, ticks: number): SimEvent[] => sim.run(ticks);
const narrations = (events: SimEvent[]) => events.filter((e) => e.speaker);

describe('tutorial', () => {
  it('a tutorial game starts at step 1 with only the first step\'s buildings unlocked', () => {
    const sim = Sim.create(1, { tutorial: true });
    expect(sim.buildableTypes().sort()).toEqual([...TUTORIAL[0]!.unlocks].sort());
    const view = tutorialView(sim)!;
    expect(view.step).toBe(1);
    expect(view.total).toBe(TUTORIAL.length);
    expect(view.speaker).toBe(NARRATOR_VOICES[0]);
    expect(view.objective).toMatch(/coal mine/i);
  });

  it('placing a locked building is refused, and the ghost says why', () => {
    const sim = Sim.create(1, { tutorial: true });
    expect(sim.canPlace('coder', 5, 5)).toEqual({ ok: false, reason: expect.stringMatching(/Locked/) });
    sim.queue({ kind: 'place', type: 'coder', x: 5, y: 5 });
    const events = sim.applyPending();
    expect(sim.entityAt(5, 5)).toBeUndefined();
    expect(events.some((e) => e.level === 'warn' && /Locked/.test(e.text))).toBe(true);
  });

  it('a game without the tutorial (tests, scenarios) has everything unlocked', () => {
    const sim = Sim.create(1);
    expect(tutorialView(sim)).toBeNull();
    expect(sim.canPlace('coder', 5, 5).ok).toBe(true);
  });

  it('coal reaching a generator finishes step 1: the next buildings unlock and the narrator speaks', () => {
    const sim = Sim.create(42, { tutorial: true });
    for (const a of basicLineActions()) sim.queue(a); // only coal mine, belts and generators are allowed
    sim.applyPending();
    expect(sim.entityAt(BASIC_LINE.server.x, BASIC_LINE.server.y)).toBeUndefined();
    const events = run(sim, 200);
    expect(tutorialView(sim)!.step).toBe(2);
    expect(sim.buildableTypes()).toEqual(expect.arrayContaining(['powerLine', 'server']));
    const said = narrations(events);
    expect(said).toHaveLength(1);
    expect(said[0]!.text).toBe(TUTORIAL[1]!.narration.text);
    expect(said[0]!.speaker).toBe(NARRATOR_VOICES[TUTORIAL[1]!.narration.voice]);
  });

  it('building as each step unlocks, without a reviewer, gets a player to the reviewer step', () => {
    const sim = Sim.create(42, { tutorial: true });
    for (let round = 0; round < 20 && sim.state.tutorial.step < 4; round++) {
      for (const a of basicLineActions({ reviewer: false })) sim.queue(a); // locked ones are refused
      sim.run(400);
    }
    expect(TUTORIAL[sim.state.tutorial.step]!.goal).toBe('review');
    expect(sim.state.stats.shipped).toBeGreaterThan(0);
    expect(sim.buildableTypes()).toEqual(expect.arrayContaining(['reviewer', 'trash']));
  });

  it('a working line passes every step in order, then onboarding ends with the Seed round', () => {
    const sim = basicLine({ seed: 42 });
    sim.state.tutorial = newTutorial();
    const seen: number[] = [];
    let events: SimEvent[] = [];
    for (let t = 0; t < 6000 && !sim.state.tutorial.done; t++) {
      events = events.concat(sim.step());
      const step = sim.state.tutorial.step;
      if (seen[seen.length - 1] !== step) seen.push(step);
    }
    expect(sim.state.tutorial.done).toBe(true);
    expect(sim.state.milestonesReached).toContain(1);
    // Steps only ever move forward.
    expect([...seen].sort((a, b) => a - b)).toEqual(seen);
    expect(events.some((e) => /Onboarding complete/.test(e.text))).toBe(true);
    expect(tutorialView(sim)).toBeNull();
    expect(sim.canPlace('trash', 40, 40).ok).toBe(true);
  });

  it('the narrator grows more sophisticated as the company progresses', () => {
    const voices = TUTORIAL.map((s) => s.narration.voice);
    expect([...voices].sort((a, b) => a - b)).toEqual(voices);
    const later = MILESTONES.map((m) => m.narration!.voice);
    expect(Math.min(...later)).toBeGreaterThanOrEqual(voices[voices.length - 1]!);
    expect(later[later.length - 1]).toBe(NARRATOR_VOICES.length - 1);
  });

  it('closing a funding round makes the narrator speak, in that round\'s voice', () => {
    const sim = basicLine({ seed: 42 });
    let events: SimEvent[] = [];
    for (let t = 0; t < 6000 && !sim.state.milestonesReached.includes(1); t++) events = events.concat(sim.step());
    const said = narrations(events);
    expect(said.map((e) => e.text)).toContain(MILESTONES[0]!.narration!.text);
    expect(said.find((e) => e.text === MILESTONES[0]!.narration!.text)!.speaker).toBe(
      NARRATOR_VOICES[MILESTONES[0]!.narration!.voice],
    );
  });

  it('skipping unlocks everything and ends onboarding', () => {
    const sim = Sim.create(1, { tutorial: true });
    sim.queue({ kind: 'skipTutorial' });
    const events = sim.applyPending();
    expect(sim.state.tutorial.done).toBe(true);
    expect(tutorialView(sim)).toBeNull();
    expect(sim.canPlace('reviewer', 5, 5).ok).toBe(true);
    expect(narrations(events)).toHaveLength(1);
  });

  it('saves from before the tutorial load with everything unlocked', () => {
    const sim = Sim.create(1, { tutorial: true });
    const old = JSON.parse(sim.serialize());
    delete old.tutorial;
    const loaded = Sim.deserialize(JSON.stringify(old));
    expect(loaded.state.tutorial.done).toBe(true);
    expect(loaded.canPlace('coder', 5, 5).ok).toBe(true);
  });

  it('tutorial progress survives save and load', () => {
    const sim = Sim.create(1, { tutorial: true });
    sim.state.tutorial.step = 3;
    const loaded = Sim.deserialize(sim.serialize());
    expect(tutorialView(loaded)!.step).toBe(4);
  });
});

describe('tips', () => {
  it('a stalled machine gets one tip, which stays hidden once dismissed', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'coder', x: 5, y: 5, model: '1.0' });
    sim.applyPending();
    sim.run(1);
    const tip = activeTip(sim)!;
    expect(tip.tip).toBe('no-power');
    expect(tip.text).toMatch(/power line/);
    expect([tip.x, tip.y]).toEqual([5, 5]);
    sim.queue({ kind: 'dismissTip', tip: tip.tip });
    sim.run(1);
    expect(activeTip(sim)).toBeNull();
  });

  it('a healthy line shows no tip', () => {
    const sim = basicLine();
    sim.run(1600);
    expect(activeTip(sim)).toBeNull();
  });

  it('a fake-green jam gets its own tip, and the narrator explains it once', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    sim.queue({ kind: 'upgradeAll' });
    let events: SimEvent[] = [];
    const assembler = () => sim.entityAt(BASIC_LINE.assembler.x, BASIC_LINE.assembler.y) as MachineEntity;
    for (let t = 0; t < 3000 && !assembler().jammed; t++) events = events.concat(sim.step());
    expect(assembler().jammed).toBe(true);
    expect(activeTip(sim)!.tip).toBe('fake-green');
    expect(narrations(events).filter((e) => /fake-green/.test(e.text))).toHaveLength(1);
    // Clearing the jam and jamming again does not repeat the line.
    sim.queue({ kind: 'clearJam', ...BASIC_LINE.assembler });
    events = sim.run(3000);
    expect(narrations(events).filter((e) => /fake-green/.test(e.text))).toHaveLength(0);
  });
});
