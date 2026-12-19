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
  garageLine,
  garageLineActions,
  GARAGE_LINE,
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
    expect(view.objective).toMatch(/university/i);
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

  it('the first hand-written code block finishes step 1: the assembler unlocks and the narrator speaks', () => {
    const sim = Sim.create(42, { tutorial: true });
    for (const a of garageLineActions()) sim.queue(a); // only the university, product owner, office and belts are allowed
    sim.applyPending();
    expect(sim.entityAt(GARAGE_LINE.assembler.x, GARAGE_LINE.assembler.y)).toBeUndefined();
    const events = run(sim, 600);
    expect(tutorialView(sim)!.step).toBe(2);
    expect(sim.buildableTypes()).toContain('assembler');
    const said = narrations(events);
    expect(said).toHaveLength(1);
    expect(said[0]!.text).toBe(TUTORIAL[1]!.narration.text);
    expect(said[0]!.speaker).toBe(NARRATOR_VOICES[TUTORIAL[1]!.narration.voice]);
  });

  it('a campaign player who builds as each step unlocks can afford every step up to the Seed pitch', () => {
    const sim = Sim.create(42, { tutorial: true });
    const goal = () => TUTORIAL[sim.state.tutorial.step]?.goal;
    for (let round = 0; round < 40 && goal() !== 'seed'; round++) {
      if (goal() === 'bugs' && !sim.state.upgrades!.includes('mentoring')) sim.queue({ kind: 'buy', upgrade: 'mentoring' });
      for (const a of garageLineActions()) sim.queue(a); // locked or unaffordable ones are refused
      sim.run(400);
    }
    expect(goal()).toBe('seed');
    expect(sim.state.stats.shipped).toBeGreaterThan(0);
    expect(sim.state.upgrades).toContain('mentoring');
    expect(sim.state.company.cash).toBeGreaterThanOrEqual(0);
    expect(sim.buildableTypes()).toEqual(expect.arrayContaining(['bugBash', 'trash', 'coffeeMachine']));
    // No AI and no power in the Garage.
    expect(sim.buildableTypes()).not.toContain('coder');
    expect(sim.buildableTypes()).not.toContain('generator');
    // Shipping keeps paying: the Seed pitch is a matter of time (and more offices).
    const cash = sim.state.company.cash;
    sim.run(2400);
    expect(sim.state.company.cash).toBeGreaterThan(cash);
  });

  it('a working Garage passes every step in order, then onboarding ends with the Seed round', () => {
    const sim = garageLine({ seed: 42 });
    sim.state.tutorial = newTutorial();
    const seen: number[] = [];
    let events: SimEvent[] = [];
    for (let t = 0; t < 8000 && !sim.state.tutorial.done; t++) {
      if (TUTORIAL[sim.state.tutorial.step]?.goal === 'seed') sim.queue({ kind: 'pitch' });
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
    sim.queue({ kind: 'pitch' });
    const events = sim.run(1);
    const said = narrations(events);
    expect(said.map((e) => e.text)).toContain(MILESTONES[0]!.narration!.text);
    expect(said.find((e) => e.text === MILESTONES[0]!.narration!.text)!.speaker).toBe(
      NARRATOR_VOICES[MILESTONES[0]!.narration!.voice],
    );
  });

  it('skipping unlocks every Garage building and ends onboarding; AI still waits for the funding rounds', () => {
    const sim = Sim.create(1, { tutorial: true });
    sim.queue({ kind: 'skipTutorial' });
    const events = sim.applyPending();
    expect(sim.state.tutorial.done).toBe(true);
    expect(tutorialView(sim)).toBeNull();
    expect(sim.canPlace('office', 5, 5).ok).toBe(true);
    expect(sim.canPlace('coffeeMachine', 5, 5).ok).toBe(true);
    // The bug bash waits for its upgrade, AI for the funding rounds.
    expect(sim.canPlace('bugBash', 5, 5).ok).toBe(false);
    expect(sim.canPlace('reviewer', 5, 5).ok).toBe(false);
    expect(narrations(events)).toHaveLength(1);
  });

  it('saves from before the tutorial load with everything unlocked', () => {
    const sim = Sim.create(1, { tutorial: true });
    const old = JSON.parse(sim.serialize());
    delete old.tutorial;
    delete old.campaign;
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
    sim.queue({ kind: 'upgrade', ...BASIC_LINE.coder });
    sim.queue({ kind: 'upgrade', ...BASIC_LINE.reviewer });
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
