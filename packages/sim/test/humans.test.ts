/**
 * People (Design doc: "A new first phase built from people", Ivan 2026-12-19, and "From humans to
 * AI"): universities, offices, bugs, developer levels, crews for human jobs, and the job ladder.
 */
import { describe, expect, it } from 'vitest';
import {
  BASIC_LINE,
  BUGS,
  DEVELOPERS,
  GARAGE_LINE,
  HUMANS,
  Sim,
  basicLine,
  describeMachine,
  garageLine,
  ladderView,
  machineStatus,
  workforce,
  type BeltEntity,
  type ItemKind,
  type MachineEntity,
} from '../src/index';

const G = GARAGE_LINE;
const at = (sim: Sim, p: { x: number; y: number }) => sim.entityAt(p.x, p.y) as MachineEntity;
const item = (sim: Sim, kind: ItemKind) => ({ id: sim.state.nextId++, kind });

/** An office on its own, with nothing belted in or out: items are put in its buffer by hand. */
function loneOffice(seed = 1): { sim: Sim; office: MachineEntity } {
  const sim = Sim.create(seed);
  sim.queue({ kind: 'place', type: 'office', x: 5, y: 5, dir: 1 });
  sim.applyPending();
  return { sim, office: at(sim, { x: 5, y: 5 }) };
}

/** Dismantle what stands at `p`, place `type` there facing the same way and automate it `times` times. */
function putInstead(sim: Sim, p: { x: number; y: number }, type: 'office' | 'seniorDesk', times = 0, model?: string): void {
  const { dir } = at(sim, p);
  sim.queue({ kind: 'remove', x: p.x, y: p.y });
  sim.queue({ kind: 'place', type, x: p.x, y: p.y, dir });
  for (let i = 0; i < times; i++) sim.queue({ kind: 'automate', x: p.x, y: p.y });
  if (model) sim.queue({ kind: 'setModel', x: p.x, y: p.y, model });
  sim.applyPending();
}

describe('the Garage: people only', () => {
  it('ships features with people only: no power, no compute, no AI', () => {
    const sim = garageLine();
    const types = Object.values(sim.state.entities).map((e) => e.type);
    expect(types).not.toContain('generator');
    expect(types).not.toContain('coder');
    sim.run(6000);
    expect(sim.state.stats.shipped).toBeGreaterThanOrEqual(5);
    expect(sim.state.stats.produced.intermediate ?? 0).toBeGreaterThan(0);
    expect(sim.state.stats.fakeGreenProduced).toBe(0);
    expect(sim.state.stats.humanWork).toBe(1);
  });

  it('an office spends one developer and one user story; the level sets blocks, time and bugs', () => {
    for (const level of ['junior', 'intermediate', 'senior'] as const) {
      const { sim, office } = loneOffice();
      office.input.push(item(sim, level), item(sim, 'story'));
      sim.step();
      expect(office.running).toBe(true);
      expect(office.input).toEqual([]);
      sim.run(DEVELOPERS[level].cycleTicks - 2);
      expect(office.output).toEqual([]);
      sim.run(1);
      expect(office.output.length).toBe(DEVELOPERS[level].blocks);
      expect(office.output.every((b) => b.kind === 'code' && !b.defective)).toBe(true);
    }
    // Bug rates fall with the level: count over many developers.
    const bugsPerBlock = (level: 'junior' | 'senior') => {
      const { sim, office } = loneOffice(3);
      let blocks = 0;
      for (let i = 0; i < 200; i++) {
        office.input.push(item(sim, level), item(sim, 'story'));
        sim.run(DEVELOPERS[level].cycleTicks + 1);
        blocks += office.output.length;
        office.output = [];
        office.bugs = [];
      }
      return (sim.state.stats.produced.bug ?? 0) / blocks;
    };
    expect(bugsPerBlock('junior')).toBeCloseTo(DEVELOPERS.junior.bugRate, 1);
    expect(bugsPerBlock('senior')).toBeCloseTo(DEVELOPERS.senior.bugRate, 1);
  });

  it('an office waits for both a developer and a user story', () => {
    const { sim, office } = loneOffice();
    office.input.push(item(sim, 'junior'), item(sim, 'junior'));
    sim.run(5);
    expect(office.running).toBe(false);
    expect(machineStatus(sim, office.id)!.message).toMatch(/user stories/);
  });

  it('bugs nobody takes fill the office storage and the office stops', () => {
    const sim = garageLine({ bugBash: false });
    sim.run(8000);
    const office = at(sim, G.office);
    expect(office.bugs!.length).toBe(BUGS.storage);
    const status = machineStatus(sim, office.id)!;
    expect(status.state).toBe('blocked');
    expect(status.message).toMatch(/Bug storage full/);
    const made = sim.state.stats.produced.code;
    sim.run(1000);
    expect(sim.state.stats.produced.code).toBe(made);
    expect(describeMachine(sim, office.id)!.office).toMatchObject({ bugs: BUGS.storage, bugStorage: BUGS.storage });
  });

  it('a bug bash turns a junior and 2 bugs into an intermediate', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'bugBash', x: 5, y: 5, dir: 1 });
    sim.applyPending();
    const bash = at(sim, { x: 5, y: 5 });
    bash.input.push(item(sim, 'bug'), item(sim, 'junior'));
    sim.run(5);
    expect(bash.running).toBe(false);
    bash.input.push(item(sim, 'bug'));
    sim.run(201);
    expect(bash.output.map((i) => i.kind)).toEqual(['intermediate']);
  });

  it('a hackathon turns an intermediate and 2 coffees into a senior', () => {
    const sim = Sim.create(1);
    sim.queue({ kind: 'place', type: 'hackathon', x: 5, y: 5, dir: 1 });
    sim.applyPending();
    const hack = at(sim, { x: 5, y: 5 });
    hack.input.push(item(sim, 'intermediate'), item(sim, 'coffee'), item(sim, 'coffee'));
    sim.run(301);
    expect(hack.output.map((i) => i.kind)).toEqual(['senior']);
  });

  it("in a campaign a trash refuses bugs until the Won't fix policy is bought", () => {
    const sim = Sim.create(1, { campaign: true });
    sim.state.milestonesReached = [1];
    sim.queue({ kind: 'place', type: 'belt', x: 4, y: 5, dir: 1 });
    sim.queue({ kind: 'place', type: 'trash', x: 5, y: 5, dir: 1 });
    sim.applyPending();
    const belt = sim.entityAt(4, 5) as BeltEntity;
    belt.item = item(sim, 'bug');
    sim.run(10);
    expect(belt.item?.kind).toBe('bug');
    sim.queue({ kind: 'buy', upgrade: 'wont-fix' });
    sim.run(10);
    expect(belt.item).toBeNull();
    expect(sim.state.stats.trashed).toBe(1);
  });
});

describe('the job ladder', () => {
  it('automate climbs an office one step at a time, in place, and there it ends', () => {
    const { sim, office } = loneOffice();
    const id = office.id;
    const titles: string[] = [];
    for (let i = 0; i < 3; i++) {
      sim.queue({ kind: 'automate', x: 5, y: 5 });
      sim.applyPending();
      titles.push(ladderView(sim, id)!.steps.find((s) => s.current)!.title);
    }
    expect(titles).toEqual(['Copilot office', 'Human in the loop', 'Coder agent']);
    const agent = sim.entity(id) as MachineEntity;
    expect(agent.type).toBe('coder');
    expect(agent.approver).toBeUndefined();
    expect(describeMachine(sim, id)!.human).toBeNull();
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    expect(sim.applyPending()[0]!.level).toBe('warn');

    // People come back only in a new building.
    putInstead(sim, { x: 5, y: 5 }, 'office', 2);
    expect(at(sim, { x: 5, y: 5 }).approver).toBe(true);
    expect(describeMachine(sim, at(sim, { x: 5, y: 5 }).id)!.human!.accepts).toEqual(['junior', 'intermediate', 'senior']);
  });

  it('in a campaign, Copilot offices wait for Seed and the Copilot licences upgrade', () => {
    const sim = Sim.create(1, { campaign: true });
    sim.queue({ kind: 'place', type: 'office', x: 5, y: 5 });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    const events = sim.applyPending();
    expect(events.some((e) => e.level === 'warn' && /not available yet/.test(e.text))).toBe(true);
    expect(sim.canPlace('coalMine', 10, 10).ok).toBe(false);
    const automate = ladderView(sim, at(sim, { x: 5, y: 5 }).id)!.automate!;
    expect(automate).toMatchObject({ title: 'Copilot office', unlocked: false, price: 10_000 });
    // A Copilot office writes 20 blocks a minute with juniors, an office 6.7: 13.3 × $400 a block.
    expect(automate.paybackSeconds).toBeCloseTo(112.5);

    sim.state.milestonesReached = [1];
    expect(sim.canPlace('coalMine', 10, 10).ok).toBe(true);
    expect(sim.canPlace('powerLine', 10, 10).ok).toBe(true);
    expect(sim.canPlace('coder', 10, 10).ok).toBe(false);
    expect(sim.canPlace('copilotDesk', 10, 10).ok).toBe(false);
    sim.state.company.cash = 1_000_000;
    sim.queue({ kind: 'buy', upgrade: 'copilot-licences' });
    sim.queue({ kind: 'automate', x: 5, y: 5 });
    sim.applyPending();
    expect(at(sim, { x: 5, y: 5 }).type).toBe('copilotDesk');
  });

  it('a human approver is a developer belted in, and catches fewer defects the faster the agent', () => {
    const sim = basicLine({ unlock: ['2.0'] });
    putInstead(sim, BASIC_LINE.coder, 'office', 2, '1.0');
    const coder = at(sim, BASIC_LINE.coder);
    expect(coder.approver).toBe(true);
    sim.run(300); // the generators need their first coal
    expect(machineStatus(sim, coder.id)!.state).toBe('no-staff');
    const made = sim.state.stats.produced.code ?? 0;
    coder.crew = [item(sim, 'junior')];
    sim.run(200);
    expect(sim.state.stats.produced.code ?? 0).toBeGreaterThan(made);
    expect(describeMachine(sim, coder.id)!.human!.shiftLeft).toBeLessThan(HUMANS.approverCycles);
    const slow = describeMachine(sim, coder.id)!.human!.catchChance!;
    coder.model = '2.0';
    const fast = describeMachine(sim, coder.id)!.human!.catchChance!;
    expect(fast).toBeLessThan(slow);
    expect(fast).toBeCloseTo(20 / HUMANS.approverAttentionTicks);
  });

  it('a developer at a human job works its cycles, then is used up', () => {
    const sim = basicLine();
    putInstead(sim, BASIC_LINE.reviewer, 'seniorDesk');
    const senior = at(sim, BASIC_LINE.reviewer);
    expect(senior.type).toBe('seniorDesk');
    senior.crew = [item(sim, 'senior')];
    sim.run(3000);
    // One senior reviews 10 blocks, then the desk waits for the next one.
    expect(senior.flow!.out.code! + (senior.flow!.out.reject ?? 0)).toBe(10);
    expect(machineStatus(sim, senior.id)!.state).toBe('no-staff');
  });

  it('a senior reviewer catches the fake-green blocks a same-model reviewer agent misses', () => {
    const sim = basicLine({ coderModel: '2.0', reviewerModel: '2.0', unlock: ['2.0'] });
    putInstead(sim, BASIC_LINE.reviewer, 'seniorDesk');
    const senior = at(sim, BASIC_LINE.reviewer);
    expect(senior.type).toBe('seniorDesk');
    const assembler = at(sim, BASIC_LINE.assembler);
    for (let t = 0; t < 8000; t++) {
      // Keep a senior waiting at the desk (a hackathon line would belt them in).
      if (!senior.crew?.length) senior.crew = [item(sim, 'senior')];
      sim.step();
      expect(assembler.jammed).toBe(false);
    }
    expect(sim.state.stats.fakeGreenProduced).toBeGreaterThan(0);
    expect(sim.state.stats.shipped).toBeGreaterThan(0);
  });
});

describe('the human work meter', () => {
  it('the share of work done by humans falls as agents take over', () => {
    const humans = garageLine();
    const agents = basicLine();
    humans.run(3000);
    agents.run(3000);
    expect(workforce(humans).humanWork).toBe(1);
    expect(workforce(humans).developers).toBeGreaterThan(0);
    expect(workforce(agents).humanWork).toBeLessThan(0.5);
  });
});

describe('Series C: the preference farm', () => {
  it('labelling desks speed up a training run, and wait when nothing trains', () => {
    const train = (labellers: boolean) => {
      const sim = basicLine({ unlock: ['2.0'] });
      sim.state.milestonesReached = [1, 2, 3, 4];
      sim.state.completedResearch = ['train-2.0'];
      if (labellers) {
        // An office of its own feeds the labeller code blocks to compare; a second university sends it developers.
        sim.queue({ kind: 'place', type: 'labelDesk', x: 40, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'university', x: 32, y: 9, dir: 1 });
        for (const x of [34, 35, 36]) sim.queue({ kind: 'place', type: 'belt', x, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'office', x: 37, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'productOwner', x: 36, y: 13, dir: 0 });
        sim.queue({ kind: 'place', type: 'belt', x: 37, y: 12, dir: 0 });
        sim.queue({ kind: 'place', type: 'belt', x: 37, y: 11, dir: 0 });
        sim.queue({ kind: 'place', type: 'belt', x: 37, y: 9, dir: 0 });
        sim.queue({ kind: 'place', type: 'trash', x: 37, y: 8, dir: 0 });
        sim.queue({ kind: 'place', type: 'belt', x: 38, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'belt', x: 39, y: 10, dir: 1 });
        sim.queue({ kind: 'place', type: 'university', x: 40, y: 12, dir: 0 });
        sim.queue({ kind: 'place', type: 'belt', x: 40, y: 11, dir: 0 });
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
