#!/usr/bin/env bash
# Builds the Rust sim (crates/sim) to WebAssembly for the 2D game and the TypeScript tests:
# writes packages/sim/src/wasm/ (generated, not committed).
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.130
# (the version must match wasm-bindgen in Cargo.lock).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p autonation-sim-wasm --target wasm32-unknown-unknown --profile web
out=packages/sim/src/wasm
rm -rf "$out" && mkdir -p "$out"
wasm-bindgen --target web --weak-refs --remove-name-section --remove-producers-section --out-dir "$out" \
  target/wasm32-unknown-unknown/web/autonation_sim_wasm.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    "$out/autonation_sim_wasm_bg.wasm" -o "$out/autonation_sim_wasm_bg.wasm"
fi
