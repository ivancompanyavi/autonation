# AGENTS.md

Rules for anyone (human or agent) changing this repository.

## Source of truth

- Design, technical spec and glossary live in the project's design doc (Claude Doc):
  https://claude.ai/artifact/K37YB4q1GWdNfsqBDCcCnq (tabs: Design, Technical spec, Glossary).
- Record decisions in that doc (Technical spec → "Implementation decisions"), not in repo files such as DECISIONS.md.
- Use the Glossary terms in code and UI text (e.g. "code block", "fake-green block", "Ship it", "compute line"), not their listed aliases.

## Simulation vs graphics (the main rule)

The graphics will be replaced over time, so no behaviour may live in them.

- The Rust crate `crates/sim` owns every game rule and every number the player sees. It is pure Rust with no engine dependency, and runs headless.
- `packages/sim` (`@autonation/sim`) is a thin typed TypeScript facade over that crate, compiled to WebAssembly by `crates/sim-wasm` (JSON in and out). It holds no rules: only types, config lookups (`config.ts` reads `src/generated/config.json`, exported from Rust) and calls into the sim. `test/architecture.test.ts` keeps it that way.
- The 2D game is frozen (Ivan, 2026-12-21): no new interface or features there, new work goes to the 3D game. Its tests stay and must stay green, because they check the rules through the TypeScript facade. New sim views only need the wasm facade if the 2D game uses them.
- `packages/game` (the 2D Phaser game) only draws what the sim reports and turns input into actions. It must not:
  - edit game state directly: change the world only with `sim.queue(action)` (`sim.state` is a read-only copy of the Rust state; edits to it are lost outside tests);
  - re-derive rules or hardcode game numbers (capacities, rates, buffer sizes, costs). If the UI needs a number, add or extend a read-only view in `crates/sim/src/inspect.rs` (or `rates.rs`), expose it in `crates/sim-wasm/src/dispatch.rs` and wrap it in `packages/sim/src/views.ts`.
- `crates/sim` must not depend on Bevy, wasm-bindgen or any renderer.
- A new mechanic is done when it works and is tested in `crates/sim` without a renderer. Wire the UI after that.

## Simulation conventions

- All tunable numbers live in `crates/sim/src/config.rs`. No magic constants elsewhere. After changing it, run `cargo run -q -p autonation-sim --bin export-config > packages/sim/src/generated/config.json` (a test fails if they differ).
- Models, buildings, quirks, research, funding rounds and blueprint pieces are data tables (`MODELS`, `BUILDINGS`, `RESEARCH`, `MILESTONES`, `PIECES`): adding model 3.0 or a new building means adding an entry, not new `if type == ...` branches. A building that does something new gets a producer in `stages/machines.rs`, keyed by type.
- Where things live in `crates/sim/src`: `sim.rs` is the public facade only; `world.rs` is the shared context (state, layout cache, networks, events); `layout.rs` indexes the grid and finds networks; `actions.rs`, `moves.rs` and `undo.rs` handle player actions; `stages/` holds one file per tick stage; `blueprint.rs` holds the model blueprint rules (inside the agent); `company.rs` holds the company around the factory (valuation, growth history, round benchmarks, narrator remarks), run at the end of stage 5; `inspect.rs` and `rates.rs` are the read-only views for UIs; `scenarios.rs` builds the sample lines. Put new code in the module it belongs to, not in `sim.rs`.
- Deterministic: fixed 20 ticks/s, no system randomness (use the seeded RNG in state), no clock. Same seed + same actions = same result.
- `GameState` stays plain JSON (save = serialize; the field names and shapes are the save format the 2D game already uses). Derived data (layouts, networks, rates) is rebuilt, never saved.
- The per-tick stage order in `Sim::step()` is part of the contract; don't reorder it.
- `crates/sim/tests/golden/*.json` replay scripted games and compare every state, event and view. They were written by the retired TypeScript sim. After a deliberate rule or balance change, rewrite them with `UPDATE_GOLDEN=1 cargo test -p autonation-sim --test golden` and review the diff.
- Out of MVP scope unless the design doc says otherwise: solar, wind, nuclear, batteries, water, higher tiers, startups, lawsuits. (Extra quirks and new products are in scope from phase 2 of the plan, Ivan, 2026-12-21. Humans are in: the game starts all-human and hands jobs to AI round by round.)

## The 3D game (first person)

- Three layers, so Bevy's API churn stays in one thin crate (Ivan, 2026-12-21):
  - `crates/sim`: the rules (shared with the 2D game);
  - `crates/client` (`autonation-client`): the client's logic with no engine: player movement and collision, aiming, the build tool, the Research window's buttons, what to draw (`scene.rs`, including the build hologram), how things look as simple shapes (`models.rs`), and every HUD text (`hud.rs`, `build_menu.rs`, `machine_panel.rs`). Tested headless in `crates/client/tests`;
  - `crates/game3d` (`autonation-3d`): the Bevy adapter. It turns keys and the mouse into an `Input`, calls `Game::frame` and draws `scene`, `models` and `hud`. No wording, game number or behaviour lives here. Bevy is pinned (`=0.20.1`); upgrade it on purpose, in its own change.
- Only `crates/game3d` may depend on Bevy; the `3D game` workflow fails if `autonation-sim` or `autonation-client` does.
- Models (Ivan, 2026-12-21: the "clean industrial" look, realistic, inspired by Satisfactory but original): buildings and belts are made in Blender by Python scripts in `crates/game3d/models/` (`build.py` builds and exports every model as glTF into `crates/game3d/assets/models/`; `textures.py` makes the shared texture sets from CC0 scans on Poly Haven). Change a model by changing its script and re-running it, never by hand-editing the `.gltf`; commit the exported files. `crates/client/src/models.rs` names each model file with its height and status-lamp position (a test checks them against the files); buildings without a model yet still use shapes. Run the scripts with Blender as a Python module: `pip install bpy==5.3.1 pillow numpy` (Python 3.13).
- The interface: `hud.rs`, `build_menu.rs` and `machine_panel.rs` in `crates/client` decide what is on screen as data (every word, which icon, how good or bad: `Tone`, and the keys that matter now), and `crates/game3d` lays it out in `hud.rs` and `panels.rs`. Colours, the Barlow typeface and the shared pieces (cards, key caps, bars) are in `theme.rs`: use them instead of new colours. Sizes are for a 1440 x 810 window and `hud::ui_scale` grows them with the screen. Icons are pictures of the models plus one-colour signs, all made by `python crates/game3d/tools/icons.py [name ...]` (needs `bpy`, as above): run it for a new or changed model, and name it in `crates/client/src/icons.rs`. For a picture of the interface use a viewpoint with `ui=play|keys|hand|build|machine|research`, such as `ARGS="--ui=build --scenario=tutorial" tools/shots.sh out garage-sign`.
- Movement: `crates/client/src/motion.rs` decides how everything moves, from the sim's own views (`machine_speed`, `cycle_progress`, stalls, deliveries), in sim time, so a pause stops it and a shortfall slows it. `crates/game3d/src/motion.rs` only applies the poses. A moving part is made in the Blender scripts inside `with part("move_...", pivot):` and gets one line in `rig` (or `rider_rig` for items); a test fails if the two disagree. Lights blink by being shown or hidden, screens show lines as the cycle advances, and people leave their chair when a job has no staff. Belt surfaces scroll the `belt` texture, one chevron per cell: don't add finer repeating marks, at belt speed they seem to run backwards.
- Building keys follow Satisfactory: Q build menu, 1-0 hotbar, F dismantle mode, E machine panel, H every key, right click puts the tool away (it never removes). A new building needs a category in `build_menu.rs`. The texts behind them come from sim views (`placement_view`, `unlock_hint`, `dismantle_view`, `cycle_progress`, `stock_view`).
- The native desktop build sets the visual bar (Ivan, 2026-12-21): atmosphere, ambient occlusion, light shafts, shadows from the lamps, baked bounced light. The web build is a demo: WebGL 2 has none of those, so `look::WEB` gives it plain replacements. Judge a change to the look on native pictures, and check that the web still draws. Phones reload the page in a loop when the game takes too much memory, so the web keeps images on the graphics card only, starts at the page's size, and a phone gets half-size images and no edge smoothing (`on_a_phone` in `main.rs`): keep new images and buffers small there.
- Sound: `crates/client/src/sound.rs` decides all of it, with no engine: `Cue`s (heard once, from what the sim did between two ticks, so undo and held runs sound too), one loop per machine at work (`mix`), the room's and the yard's air, volume and mute (saved apart from the game). `crates/game3d/src/audio.rs` only plays it. A new building needs a line in `machine_loop`. The files are synthesised by `crates/game3d/sounds/build.py` (`pip install numpy scipy soundfile`; no recordings, no licences): change a sound there and re-run it, never by hand, and commit the `.ogg` files. Keys: N mute, `[` softer, `]` louder.
- The Garage is a closed room laid out as data in `crates/client/src/room.rs`: its size, walls, gates, props, lamps, sun, and what blocks walking, aiming and building. `crates/game3d/src/room.rs` only draws it. Its models are in `crates/game3d/models/room.py`. After changing the layout, the lamps or the sun, bake its bounced light again: `cargo run -q -p autonation-client --example room-layout > layout.json`, then `python crates/game3d/models/bake.py layout.json` (writes `crates/game3d/assets/light/`; commit the files).
- Native pictures: `crates/game3d/tools/shots.sh <out dir> [viewpoint ...]`. It also works in a Linux container without a screen or graphics card, after `apt install libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libasound2-dev libudev-dev xvfb mesa-vulkan-drivers`. CI attaches a set as `native-screenshots`.
- `cargo test -p autonation-client`; the web build is `crates/game3d/tools/build-web.sh` (into `crates/game3d/dist/`); screenshots are `crates/game3d/tools/capture.mjs` (named viewpoints in `crates/client/src/capture.rs`, `?capture=<name>` freezes the world there); `tools/playtest.cjs` plays it in a headless browser. Touch controls (phones and tablets) are laid out and decided in `crates/client/src/touch.rs`; `tools/touchtest.cjs` plays the web build by touch on an emulated phone. Native `cargo check` of `autonation-3d` needs the packages above on Linux; without them, check it with `--target wasm32-unknown-unknown --profile web`.
- Pages serves it at `/3d/`. Page options: `scenario=tutorial|sandbox|sample|garage`, `seed=N`, `ticks=N` (warm-up), `capture=<viewpoint>`, `ui=<part>` (with `capture`).

## Working

- Setup: Rust (stable) with `rustup target add wasm32-unknown-unknown`, and `cargo install wasm-bindgen-cli --version 0.2.130` (must match `wasm-bindgen` in Cargo.lock).
- `cargo test -p autonation-sim -p autonation-sim-wasm` (Rust sim tests and golden trace).
- `npm run build:wasm` builds the Rust sim to WebAssembly into `packages/sim/src/wasm/` (generated, not committed). Run it before the npm commands below, and again after changing Rust code.
- `npm test` (the TypeScript tests, including the spec's acceptance criteria, run against the Rust sim), `npm run typecheck`, `npm run build`, `npm run dev`.
- `npm run bench` and `cargo run --release -p autonation-sim --bin bench` measure sim speed against the spec's target (10,000 ticks, 200+ entities, < 2 s). They report in CI but never block it; timing is kept out of the tests because wall-clock limits flake on shared machines.
- Every change to the sim comes with tests (Rust tests in `crates/sim`, or TypeScript tests in `packages/sim/test` through the facade). Keep all tests green; never skip or weaken one to get green.
- Don't push to GitHub unless the project owner asks.
