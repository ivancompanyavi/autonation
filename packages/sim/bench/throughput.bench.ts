/**
 * Speed benchmark for the spec's performance target: 10,000 ticks with 200+ entities in under 2 seconds.
 * It reports the time but never fails on it: wall-clock limits flake on shared CI machines.
 * Run with `npm run bench`. In GitHub Actions the result also goes to the job summary.
 */
import { appendFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { bigFactory } from '../src/index';

const TICKS = 10_000;
const TARGET_MS = 2000;
const RUNS = 3;

it(`${TICKS} ticks with 200+ entities (target < ${TARGET_MS} ms)`, () => {
  const times: number[] = [];
  let entities = 0;
  for (let r = 0; r < RUNS; r++) {
    const sim = bigFactory(3);
    entities = Object.keys(sim.state.entities).length;
    const start = performance.now();
    sim.run(TICKS);
    times.push(performance.now() - start);
    expect(sim.state.stats.shipped).toBeGreaterThan(0);
  }
  const best = Math.min(...times);
  const ok = best < TARGET_MS;
  const line = `${ok ? '✅' : '⚠️'} Sim benchmark: ${TICKS} ticks, ${entities} entities, best of ${RUNS}: ${best.toFixed(0)} ms (target < ${TARGET_MS} ms; runs ${times.map((t) => t.toFixed(0)).join(', ')} ms)`;
  console.log(line);
  if (!ok) console.warn('::warning::' + line);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, line + '\n');
});
