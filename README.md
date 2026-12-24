# Autonation

A satirical automation game in first person: a factory where the machines are unreliable AI agents.

Design, technical spec and glossary: the project's design doc (Claude Doc). Decisions are recorded there, not in this repo.
How the code is organised, and the rules for changing it: [AGENTS.md](AGENTS.md).

## Run it

```bash
cargo run -p autonation-3d                        # the game
cargo test -p autonation-sim -p autonation-client # the rules and the client's logic, no window needed
```

On Linux it needs `libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libasound2-dev libudev-dev`.
The desktop download and the web version are built by `crates/game3d/tools/package.sh` and `build-web.sh`.

## Layout

| Crate | What | Rule |
|---|---|---|
| `crates/sim` | Every game rule and number: fixed 20 ticks/s, deterministic, JSON state | No engine, no clock, no system randomness |
| `crates/client` | What the game shows and what input does | No engine and no game rules |
| `crates/game3d` | The Bevy adapter that draws it | No wording, numbers or behaviour |
| `crates/pack` | Packs pictures for the desktop download | |
