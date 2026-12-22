#!/usr/bin/env bash
# Takes screenshots with the native build, the one that sets the visual bar.
#   crates/game3d/tools/shots.sh <out dir> [viewpoint ...]     (viewpoints: crates/client/src/capture.rs)
# Without a screen it needs xvfb; without a graphics card, Mesa's software Vulkan (mesa-vulkan-drivers).
# BIN=<path> uses a built game, SIZE=1920x1080 sets the size, ARGS passes more options:
# ARGS=--settle=12 draws fewer frames first, for a quick look; ARGS=--film=48 saves 48 frames of the world moving, 24 a second (join them with ffmpeg).
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$(mkdir -p "$1" && cd "$1" && pwd)
shift
[ $# -gt 0 ] || set -- garage-start garage garage-gate garage-sign
if [ -z "${BIN:-}" ]; then
  cargo build -p autonation-3d
  BIN=target/debug/autonation-3d
fi
run=()
[ -n "${DISPLAY:-}" ] || run=(xvfb-run -a -s "-screen 0 2560x1440x24")
for view in "$@"; do
  BEVY_ASSET_ROOT=crates/game3d "${run[@]}" "$BIN" --capture="$view" --shot="$out/$view.png" --size="${SIZE:-1600x900}" ${ARGS:-} \
    > "$out/$view.log" 2>&1 || { tail -20 "$out/$view.log"; exit 1; }
  echo "$view: ok"
done
