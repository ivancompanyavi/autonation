# AGENTS.md

Rules for anyone (human or agent) changing this repository.

## Source of truth

- Design, technical spec and glossary live in the project's design doc (Claude Doc):
  https://claude.ai/artifact/K37YB4q1GWdNfsqBDCcCnq (tabs: Design, Technical spec, Glossary).
- Record decisions in that doc (Technical spec → "Implementation decisions"), not in repo files such as DECISIONS.md.
- Use the Glossary terms in code and UI text (e.g. "code block", "fake-green block", "Ship it", "compute line"), not their listed aliases.

## Simulation vs graphics (the main rule)

The graphics will be replaced over time, so no behaviour may live in them.

- `packages/sim` owns every game rule and every number the player sees. It is pure TypeScript and runs in Node.
- `packages/game` only draws what the sim reports and turns input into actions. It must not:
  - edit game state directly: change the world only with `sim.queue(action)`;
  - re-derive rules or hardcode game numbers (capacities, rates, buffer sizes, costs). If the UI needs a number, add or extend a read-only view in `packages/sim/src/inspect.ts` (or `rates.ts`) and use it.
- `packages/sim` must not import from `packages/game`, Phaser, or browser APIs (`window`, `document`, `localStorage`). `test/architecture.test.ts` enforces this.
- A new mechanic is done when it works and is tested in `packages/sim` without a renderer. Wire the UI after that.

## Simulation conventions

- All tunable numbers live in `packages/sim/src/config.ts`. No magic constants elsewhere.
- Models, buildings, quirks, research, funding rounds and blueprint pieces are data tables (`MODELS`, `BUILDINGS`, `RESEARCH`, `MILESTONES`, `PIECES`): adding model 3.0 or a new building means adding an entry, not new `if (type === ...)` branches. A building that does something new gets a producer in `stages/machines.ts`, keyed by type.
- Where things live in `packages/sim/src`: `sim.ts` is the public facade only; `world.ts` is the shared context (state, layout cache, networks, events); `layout.ts` indexes the grid and finds networks; `actions.ts`, `move.ts` and `undo.ts` handle player actions; `stages/` holds one file per tick stage; `blueprint.ts` holds the model blueprint rules (inside the agent); `company.ts` holds the company around the factory (valuation, growth history, round benchmarks, narrator remarks), run at the end of stage 5; `inspect.ts` and `rates.ts` are the read-only views for UIs. Put new code in the module it belongs to, not in `sim.ts`.
- Deterministic: fixed 20 ticks/s, no `Math.random()` (use the seeded RNG in state), no clock. Same seed + same actions = same result.
- `GameState` stays plain JSON (save = `JSON.stringify`). Derived data (layouts, networks, rates) is rebuilt, never saved.
- The per-tick stage order in `Sim.step()` is part of the contract; don't reorder it.
- Out of MVP scope unless the design doc says otherwise: solar, wind, nuclear, batteries, water, higher tiers, startups, lawsuits, extra quirks. (Humans are in: the game starts all-human and hands jobs to AI round by round.)

## 3D spike

- `spike-3d/` is a throwaway Rust + Bevy test build for the planned move to first-person 3D (see its README). It has its own small sim and does not replace `packages/sim`. Its sim follows the same rules: rules and numbers in `spike-3d/sim`, the Bevy client only draws views and queues actions.
- `cd spike-3d && cargo test -p spike-sim`; the web build is `spike-3d/tools/build-web.sh`; screenshots are `spike-3d/tools/capture.mjs`.

## Working

- `npm test` (sim tests, including the spec's acceptance criteria), `npm run typecheck`, `npm run build`, `npm run dev`.
- `npm run bench` measures sim speed against the spec's target (10,000 ticks, 200+ entities, < 2 s). It reports in CI but never blocks it; timing is kept out of `npm test` because wall-clock limits flake on shared machines.
- Every change to `packages/sim` comes with tests. Keep all tests green; never skip or weaken one to get green.
- Don't push to GitHub unless the project owner asks.
