#!/usr/bin/env bash
# Puts the desktop game and all it needs in one folder: the program, its assets and a readme.
#   crates/game3d/tools/package.sh <out dir>       (on Windows, from Git Bash)
# The pictures of the models are packed for the graphics card on the way (crates/pack).
# It takes target/release (build it first: cargo build -p autonation-3d --release) for the system it runs on, into
# <out dir>/Autonation-<version>-<windows|linux>/, and prints that path. .github/workflows/package.yml does it for both.
set -euo pipefail
cd "$(dirname "$0")/../../.."
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*)
    system=windows built=autonation-3d.exe program=Autonation.exe graphics="DirectX 12 or Vulkan" folder='%APPDATA%\Autonation' ;;
  Linux)
    system=linux built=autonation-3d program=autonation graphics=Vulkan folder='~/.local/share/autonation' ;;
  *) echo "no package for $(uname -s)" >&2; exit 1 ;;
esac
out="$1/Autonation-$version-$system"
rm -rf "$out" && mkdir -p "$out"
cp "target/release/$built" "$out/$program"
cp -r crates/game3d/assets "$out/assets"
cargo run -q --release -p autonation-pack -- "$out/assets" >&2
cp crates/game3d/icon/autonation.png "$out/"
readme=$(cat crates/game3d/package/README.txt)
readme=${readme//@VERSION@/$version} readme=${readme//@PROGRAM@/$program} readme=${readme//@GRAPHICS@/$graphics} readme=${readme//@FOLDER@/$folder}
if [ $system = windows ]; then readme=${readme//$'\n'/$'\r\n'}; fi
printf '%s\n' "$readme" > "$out/README.txt"
echo "$out"
