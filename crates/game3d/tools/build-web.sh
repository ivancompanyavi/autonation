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
# Runway Row is native only (crates/client/src/row.rs), so its models and the textures only they use stay behind.
python3 - "$out/assets/models" <<'PY'
import json, pathlib, sys
models = pathlib.Path(sys.argv[1])
# Photographed people are for the desktop too: the web has the lighter ones (people::who).
photographed = [p.stem for p in models.glob("person_photo_*.gltf")]
for name in [*json.load(open("crates/client/src/library.json")), *photographed]:
    for end in ("gltf", "bin"):
        (models / f"{name}.{end}").unlink()
library = " ".join(p.read_text() for p in pathlib.Path("crates/game3d/assets/models").glob("*.gltf") if not (models / p.name).exists())
kept = " ".join(p.read_text() for p in models.glob("*.gltf"))
for picture in (models / "textures").iterdir():
    if f"textures/{picture.name}" in library and f"textures/{picture.name}" not in kept:
        picture.unlink()
PY
ls -l "$out"
