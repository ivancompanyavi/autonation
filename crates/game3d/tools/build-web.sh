#!/usr/bin/env bash
# Builds the 3D game for the browser into crates/game3d/dist/.
# Needs: rustup target add wasm32-unknown-unknown; wasm-bindgen-cli matching Cargo.lock (0.2.130).
set -euo pipefail
cd "$(dirname "$0")/../../.."
cargo build -p autonation-3d --target wasm32-unknown-unknown --profile web
out=crates/game3d/dist
rm -rf "$out" && mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" \
  target/wasm32-unknown-unknown/web/autonation-3d.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    "$out/autonation-3d_bg.wasm" -o "$out/autonation-3d_bg.wasm"
fi
cp crates/game3d/web/index.html "$out/"
cp -r crates/game3d/assets "$out/assets"
ls -l "$out"
