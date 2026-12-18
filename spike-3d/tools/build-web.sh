#!/usr/bin/env bash
# Builds the 3D spike for the browser into spike-3d/dist/.
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p spike-client --target wasm32-unknown-unknown --profile web
rm -rf dist && mkdir -p dist
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir dist \
  target/wasm32-unknown-unknown/web/spike-client.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    dist/spike-client_bg.wasm -o dist/spike-client_bg.wasm
fi
cp web/index.html dist/
ls -l dist
