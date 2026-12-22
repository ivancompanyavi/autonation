#!/bin/sh
# What a frame costs, natively: how long it takes, and how much there is to draw, at named viewpoints.
#
#   crates/game3d/tools/measure.sh [viewpoint ...]
#
# BIN is the build to measure (default: target/debug/autonation-3d), so two builds can be compared; SIZE
# (default 1280x720) and FRAMES (default 5) are up to you. Without a screen it starts a virtual one.
# frame_ms is a whole frame, drawn; processor_ms what the processor needs for it (the game, and preparing the
# drawing) when nothing is drawn, so it says how fast the game can go with the best graphics card. On a machine
# without one the picture is drawn by the processor: then frame_ms is only good for comparing two builds, one at
# a time on an idle machine.
set -eu
cd "$(dirname "$0")/../../.."
export BEVY_ASSET_ROOT=crates/game3d
bin=${BIN:-target/debug/autonation-3d}
[ $# -gt 0 ] || set -- garage campus-floor campus-data campus-yard campus-window

game() {
  if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then "$bin" "$@"; else xvfb-run -a -s "-screen 0 2560x1440x24" "$bin" "$@"; fi
}

for view in "$@"; do
  echo "$view"
  game --capture="$view" --measure="${FRAMES:-5}" --settle="${SETTLE:-8}" --size="${SIZE:-1280x720}" 2>/dev/null | grep -A"${PASSES:-0}" '^measured' || echo "  failed"
done
