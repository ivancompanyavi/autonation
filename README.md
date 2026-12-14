# Autonation

A satirical automation game: a Factorio-style factory where the machines are unreliable AI agents.
This repository holds the MVP prototype, the "first hour" from the design doc.

Design, technical spec and glossary: the project's design doc (Claude Doc). Decisions are recorded there, not in this repo.

## Run it

```bash
npm install
npm run dev        # game at http://localhost:5173
npm test           # simulation tests (acceptance criteria from the spec)
npm run build      # production build in packages/game/dist
```

Requires Node 20.19+ (22 recommended).

## Layout

| Package | What | Rule |
|---|---|---|
| `packages/sim` | Pure TypeScript simulation: fixed 20 ticks/s, deterministic, seeded RNG, JSON state | Never imports rendering; runs in Node |
| `packages/game` | Phaser 3 renderer and DOM UI | Reads sim state and queues actions; never mutates state |

All tunable numbers live in `packages/sim/src/config.ts`. Models (defect rate, quirks, speeds) are data in the `MODELS` table.

Keeping logic out of the graphics:
- Every game rule, and every number the player sees, comes from `packages/sim`. The game only draws it.
  Inspector numbers come from `describeMachine`, `networkUsage` and `lineCapacity` (`inspect.ts`); throughput from `FlowRates` and `maxRates` (`rates.ts`); moves and auto-reconnect from the `move` action and `previewMove`.
- The game changes the world only by queueing actions (`sim.queue`), never by editing state.
- `test/architecture.test.ts` fails if the simulation imports anything outside itself, touches the browser or uses `Math.random`.

## Controls

| Input | Action |
|---|---|
| Left click | Use the selected tool |
| Right click | Remove |
| Drag | Paint belts (they follow the drag) and lines |
| `1`–`0`, `Z`, `C` | Building tools; `Q` inspect, `X` remove, `J` clear jam, `U` upgrade agent |
| `R` | Rotate the building to place (or the one under the cursor) |
| `P` | Pause |
| WASD / arrows / middle drag, wheel | Pan, zoom |

"Sample line" loads the basic line from the design doc so you can skip straight to the twist.
