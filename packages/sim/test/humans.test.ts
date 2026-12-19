/** From humans to AI (Design doc tab "Design", Ivan's decisions of Dec 18): desks, seats, coffee, the job ladder, term sheets. */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  BUILDINGS,
  GARAGE_LINE,
  HUMANS,
  MILESTONES,
  Sim,
  basicLine,
  describeMachine,
  garageLine,
  ladderView,
  machineStatus,
  workforce,
  type MachineEntity,
} from '../src/index';

const G = GARAGE_LINE;
const at = (sim: Sim, p: { x: number; y: number }) => sim.entityAt(p.x, p.y) as MachineEntity;

describe('the Garage', () => {
  it('ships features with humans only: no power, no compute, no AI', () => {
    const sim = garageLine();
    const types = Object.values(sim.state.entities).map((e) => e.type);
    expect(types).not.toContain('generator');
    expect(types).not.toContain('coder');
    let closed = -1;
    for (let t = 0; t < 6000 && closed < 0; t++) {
      sim.step();
      if (sim.state.milestonesReached.includes(1)) closed = t;
    }
    expect(closed).toBeGreaterThan(0);
    expect(sim.state.stats.fakeGreenProduced).toBe(0);
    expect(sim.state.stats.humanWork).toBe(1);
  });

  it('humans out of coffee work at the tired speed', () => {
    const awake = garageLine();
    const tired = garageLine({ coffee: false });
    awake.run(4000);
    tired.run(4000);
    const made = (s: Sim) => s.state.stats.produced.code ?? 0;
    expect(made(tired) / made(awake)).toBeGreaterThan(HUMANS.tiredSpeed - 0.1);
    expect(made(tired) / made(awake)).toBeLessThan(HUMANS.tiredSpeed + 0.1);
    const desk = at(tired, G.deskA);
    expect(tired.machineSpeed(desk.id)).toBe(HUMANS.tiredSpeed);
    expect(machineStatus(tired, desk.id)!.message).toMatch(/out of coffee/);
  });

  it('every human needs a seat from a consultancy; the oldest desks get them first', () => {
    const sim = garageLine();
    sim.queue({ kind: 'remove', ...G.consultancy });
    sim.run(5);
    expect(sim.headcount()).toEqual({ supply: 0, demand: 3, seated: 0 });
    expect(sim.machineSpeed(at(sim, G.deskA).id)).toBe(0);
    expect(machineStatus(sim, at(sim, G.deskA).id)!.state).toBe('no-staff');
    // One consultancy seats four.
    sim.queue({ kind: 'place', type: 'consultancy', x: 30, y: 30 });
    for (let i = 0; i < 3; i++) sim.queue({ kind: 'place', type: 'devDesk', x: 30 + i * 2, y: 35 });
    sim.run(1);
    expect(sim.headcount()).toEqual({ supply: BUILDINGS.consultancy.staffSupply, demand: 6, seated: 4 });
    expect(sim.isSeated(at(sim, G.deskA).id)).toBe(true);
    expect(sim.isSeated(at(sim, { x: 34, y: 35 }).id)).toBe(false);
  });
});

describe('the job ladder', () => {
  it('automate climbs a desk one step at a time, in place, keeping its person; rehire steps back', () => {
    const sim = garageLine();
    const id = at(sim, G.deskA).id;
    const name = describeMachine(sim, id)!.human!.name;
    const titles: string[] = [];
    for (let i = 0; i < 3; i++) {
      sim.queue({ kind: 'automate', ...G.deskA });
      const events = sim.applyPending();
      expect(events.some((e) => e.text.includes(name))).toBe(true);
      titles.push(ladderView(sim, id)!.steps.find((s) => s.current)!.title);
    }
    expect(titles).toEqual(['Developer with Copilot', 'Human in the loop', 'Coder agent']);
    const agent = sim.entity(id) as MachineEntity;
    expect(agent.type).toBe('coder');
    expect(agent.approver).toBeUndefined();
    expect(describeMachine(sim, id)!.human).toBeNull();
    sim.queue({ kind: 'automate', ...G.deskA });
    expect(sim.applyPending()[0]!.level).toBe('warn');

    sim.queue({ kind: 'rehire', ...G.deskA });
    sim.applyPending();
    expect((sim.entity(id) as MachineEntity).approver).toBe(true);
    expect(describeMachine(sim, id)!.human!.name).toBe(name);
  });

  it('in a campaign, each step waits for its funding round', () => {
    const sim = Sim.create(1, { campaign: true });
    sim.queue({ kind: 'place', type: 'devDesk', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    const events = sim.applyPending();
    expect(events.some((e) => e.level === 'warn' && /not available yet/.test(e.text))).toBe(true);
    expect(sim.canPlace('coalMine', 10, 10).ok).toBe(false);
    expect(ladderView(sim, at(sim, { x: 5, y: 5 }).id)!.automate).toEqual({
      title: 'Developer with Copilot',
      unlocked: false,
      price: 10_000,
      paybackSeconds: 150,
    });

    sim.state.milestonesReached = [1];
    expect(sim.canPlace('coalMine', 10, 10).ok).toBe(true);
    expect(sim.canPlace('powerLine', 10, 10).ok).toBe(true);
    expect(sim.canPlace('coder', 10, 10).ok).toBe(false);
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    sim.applyPending();
    expect(at(sim, { x: 5, y: 5 }).type).toBe('copilotDesk');
  });

  it('a human approver needs a seat, and catches fewer defects the faster the agent', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    sim.queue({ kind: 'rehire', ...BASIC_LINE.coder });
    sim.applyPending();
    const coder = at(sim, BASIC_LINE.coder);
    expect(coder.approver).toBe(true);
    sim.run(5);
    expect(machineStatus(sim, coder.id)!.state).toBe('no-staff');
    sim.queue({ kind: 'place', type: 'consultancy', x: 30, y: 30 });
    sim.run(300); // the generators need their first coal
    expect(sim.machineSpeed(coder.id)).toBe(1);
    const slow = describeMachine(sim, coder.id)!.human!.catchChance!;
    coder.model = '2.0';
    const fast = describeMachine(sim, coder.id)!.human!.catchChance!;
    expect(fast).toBeLessThan(slow);
    expect(fast).toBeCloseTo(20 / HUMANS.approverAttentionTicks);
  });

  it('a senior reviewer catches the fake-green blocks a same-model reviewer agent misses', () => {
    const sim = basicLine({ coderModel: '2.0', reviewerModel: '2.0', unlock: ['2.0'] });
    sim.queue({ kind: 'rehire', ...BASIC_LINE.reviewer });
    sim.queue({ kind: 'rehire', ...BASIC_LINE.reviewer });
    sim.queue({ kind: 'place', type: 'consultancy', x: 30, y: 30 });
    sim.applyPending();
    expect(at(sim, BASIC_LINE.reviewer).type).toBe('seniorDesk');
    const assembler = at(sim, BASIC_LINE.assembler);
    for (let t = 0; t < 8000; t++) {
      sim.step();
      expect(assembler.jammed).toBe(false);
    }
    expect(sim.state.stats.fakeGreenProduced).toBeGreaterThan(0);
    expect(sim.state.stats.shipped).toBeGreaterThan(0);
  });
});

describe('term sheets and the human work meter', () => {
  it("a round with a headcount limit closes only once few enough humans work", () => {
    const sim = garageLine();
    const seriesC = MILESTONES.find((m) => m.round === 'Series C')!;
    sim.state.milestonesReached = MILESTONES.filter((m) => m.index < seriesC.index).map((m) => m.index);
    sim.state.stats.shipped = seriesC.features;
    sim.run(2);
    expect(sim.state.milestonesReached).not.toContain(seriesC.index);
    expect(workforce(sim)).toMatchObject({ humans: 3, maxHumans: seriesC.maxHumans });
    sim.queue({ kind: 'remove', ...G.deskB });
    sim.run(2);
    expect(sim.state.milestonesReached).toContain(seriesC.index);
  });

  it('the share of work done by humans falls as agents take over', () => {
    const humans = garageLine();
    const agents = basicLine();
    humans.run(3000);
    agents.run(3000);
    expect(workforce(humans).humanWork).toBe(1);
    expect(workforce(agents).humanWork).toBeLessThan(0.5);
  });
});

describe('Series C: the preference farm', () => {
  it('labelling desks speed up a training run, and wait when nothing trains', () => {
    const train = (labellers: boolean) => {
      const sim = basicLine({ unlock: ['2.0'] });
      sim.state.milestonesReached = [1, 2, 3, 4];
      sim.state.completedResearch = ['train-2.0'];
      sim.queue({ kind: 'place', type: 'consultancy', x: 30, y: 30 });
      if (labellers) {
        // A developer of its own feeds the labeller code blocks to compare.
        sim.queue({ kind: 'place', type: 'labelDesk', x: 40, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'ticketBoard', x: 34, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'belt', x: 36, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'devDesk', x: 37, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'belt', x: 38, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'belt', x: 39, y: 10, dir: 1 });
      }
      sim.applyPending();
      sim.run(600);
      if (labellers) {
        const desk = sim.entityAt(40, 10) as MachineEntity;
        expect(machineStatus(sim, desk.id)!.message).toMatch(/training run/);
        expect(sim.state.stats.labelled ?? 0).toBe(0);
      }
      sim.queue({ kind: 'startTraining', research: 'train-3.0', ...BASIC_LINE.computeCell });
      sim.step();
      expect(sim.state.training).not.toBeNull();
      let ticks = 0;
      while (sim.state.training && ticks < 20_000) {
        sim.step();
        ticks++;
      }
      expect(sim.state.unlockedModels).toContain('3.0');
      return { ticks, labelled: sim.state.stats.labelled ?? 0 };
    };
    const plain = train(false);
    const farmed = train(true);
    expect(farmed.labelled).toBeGreaterThan(0);
    expect(farmed.ticks).toBeLessThan(plain.ticks);
  });
});
