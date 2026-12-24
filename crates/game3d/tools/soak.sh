#!/usr/bin/env bash
# The soak test: a restless player plays each scenario in the desktop game, and nothing may break.
#   crates/game3d/tools/soak.sh [scenario ...]      (all of them without names; crates/client/src/soak.rs)
# SECONDS_EACH (default 180) is how long each is played once it has loaded, SEED (default 1) plays it differently.
# BIN is the game to test (default: builds target/debug/autonation-3d). It fails on a panic, on an error in the log,
# on memory that keeps growing, and on a game that hangs. LOGS=<dir> keeps the logs and crash reports.
# Without a screen it needs xvfb; without a graphics card, Mesa's software Vulkan (mesa-vulkan-drivers).
set -uo pipefail
cd "$(dirname "$0")/../../.."
[ $# -gt 0 ] || set -- tutorial sandbox sample garage seed products company halls after-ipo junctions test-map agency-asks agency agency-line
if [ -z "${BIN:-}" ]; then
  cargo build -p autonation-3d || exit 1
  BIN=target/debug/autonation-3d
fi
logs=${LOGS:-$(mktemp -d)}
mkdir -p "$logs" && logs=$(cd "$logs" && pwd)
each=${SECONDS_EACH:-180}
run=()
[ -n "${DISPLAY:-}" ] || run=(xvfb-run -a -s "-screen 0 1280x720x24")
# a game taken out of its package finds its own files
[ -d "$(dirname "$BIN")/assets" ] || export BEVY_ASSET_ROOT=crates/game3d
failed=0
for scenario in "$@"; do
  # its own folder for saves, settings and crash reports
  export XDG_DATA_HOME="$logs/$scenario"
  mkdir -p "$XDG_DATA_HOME"
  timeout -k 10 $((each * 2 + 600)) "${run[@]}" "$BIN" --scenario="$scenario" --soak="$each" --seed="${SEED:-1}" --size="${SIZE:-480x270}" > "$logs/$scenario.log" 2>&1
  code=$?
  echo "$scenario: $(grep -a '^soaked' "$logs/$scenario.log" || echo "did not finish (exit code $code)")"
  if [ $code -ne 0 ]; then
    failed=1
    [ $code -ne 124 ] || echo "  it hung"
    grep -aE 'ERROR|panicked at' -A3 "$logs/$scenario.log" | head -30
  fi
done
exit $failed
