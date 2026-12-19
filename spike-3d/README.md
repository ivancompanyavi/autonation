# Autonation 3D spike

A throwaway test build for the move to a first-person 3D game (plan:
[Autonation in 3D](https://claude.ai/artifact/TWRDzHxsUVAXQ3X6XzaYzy)). It answers one
question: is Rust + Bevy a good way to build this game? It is not the real game: it has
its own tiny simulation (one production line), not a port of `packages/sim`.

- Play (desktop browser): https://ivancompanyavi.github.io/autonation/3d/
- Screenshots: the "3D spike" workflow attaches them to each pull request as the `screenshots` artifact (deploys to Pages no longer take them).

## What is in it

| Folder | What |
| --- | --- |
| `sim/` | Pure Rust simulation: buildings table in `config.rs`, actions, the tick, read-only views in `inspect.rs`, scenarios. No engine, no clock, seeded RNG, plain-data state. |
| `client/` | Bevy 0.20 client: first-person walking with collision, the build tool, the HUD, the map overview and capture mode. It only draws sim views and queues actions. |
| `web/` | The page that loads the WebAssembly build. |
| `tools/` | `build-web.sh` (WASM build) `capture.mjs` (Playwright screenshots + gallery) and `record-demo.mjs` (demo video). |

The same rule as the rest of the repo holds: every game rule and number lives in `sim/`;
`client/` must not re-derive rules.

## Controls

Overhead (the default): WASD or arrows pan, Q/E rotate, the wheel zooms, a middle-button
drag tilts. 1-6 or a click on the bar picks a building, 0 the empty hand (inspect), R
rotates. Left click builds (hold and sweep to lay a belt run), right click removes. F
frames the whole factory. V drops you onto the factory floor.

On foot: click to capture the mouse, WASD walk, Shift run, Space jump, the wheel cycles
the bar, V goes back overhead, Esc frees the mouse.

Touch (overhead only, `client/src/touch.rs`): tap the bar to pick, tap the map to build or
inspect, long press removes. One finger drags to pan (with the belt tool it lays belts); two
fingers pan, pinch to zoom and twist to rotate. Rotate and Frame are buttons on the bar. The
HUD shrinks on small screens. Walking needs a keyboard and mouse.

## Run it

```sh
cd spike-3d
cargo test -p spike-sim                       # sim tests
cargo run -p spike-sim --release --bin bench  # 10,000 ticks, 304 buildings
cargo run -p spike-client --release           # native window (Windows/macOS/Linux)
tools/build-web.sh                            # web build into dist/ (needs wasm-bindgen-cli 0.2.130)
node tools/capture.mjs dist captures          # screenshots (needs Playwright)
node tools/record-demo.mjs dist demo.mp4      # 30 s demo video (needs Playwright + ffmpeg)
```

URL or command-line options: `scenario=sample|stress|empty`, `seed=N`, `ticks=N`
(warm-up), `capture=overhead|overhead-close|map|entrance|coder` (freezes the world at a fixed
viewpoint and sets the page title to `ready:<view>` for the screenshot script), `demo=1` (the
scripted 30 s camera flight that builds a second line; time moves 1/30 s per frame, only when
the recorder allows it, so slow software rendering still gives a smooth video). Native
builds take them as `--scenario=stress`.

## Screenshots from CI

Every pull request touching `spike-3d/` runs the `3D spike` workflow: sim tests, the web
build and the screenshots, uploaded as the `screenshots` artifact. Every push to `main`
also publishes them to the gallery above with the Pages deploy.
