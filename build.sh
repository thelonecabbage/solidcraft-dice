#!/usr/bin/env bash
# Build the plugin into dist/solidcraft-dice/ (plugin.wasm + plugin.json).
# Needs: Rust with the wasm32-unknown-unknown target, and wasm-tools
# (cargo install --locked wasm-tools).
#
#   ./build.sh            build dist/solidcraft-dice and dist/solidcraft-dice-<version>.zip
#   ./build.sh --test     also run the unit tests and the plugin test cases in tests/
#   ./build.sh --install  also copy it into SolidCraft's plugins folder
set -euo pipefail
cd "$(dirname "$0")"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

cargo build --release --lib --target wasm32-unknown-unknown
out=dist/solidcraft-dice
rm -rf "$out"; mkdir -p "$out"
wasm-tools component new "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/solidcraft_dice.wasm" -o "$out/plugin.wasm"
cp plugin.json README.md LICENSE "$out/"

version=$(python3 -c 'import json; print(json.load(open("plugin.json"))["version"])')
(cd dist && rm -f "solidcraft-dice-$version.zip" && python3 -m zipfile -c "solidcraft-dice-$version.zip" solidcraft-dice)
echo "built $out and dist/solidcraft-dice-$version.zip"

if [ "${1:-}" = "--test" ]; then
  cargo test --quiet
  # plugin test needs the folder named after the plugin id, with the cases in tests/
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  cp -r "$out" "$scratch/solidcraft-dice"
  cp -r tests "$scratch/solidcraft-dice/tests"
  "${SOLIDCRAFT_CLI:-solidcraft-cli}" plugin check "$scratch/solidcraft-dice"
  "${SOLIDCRAFT_CLI:-solidcraft-cli}" plugin test "$scratch/solidcraft-dice" --require-cases
fi

if [ "${1:-}" = "--install" ]; then
  case "$(uname -s)" in
    Darwin) plugins="$HOME/Library/Application Support/SolidCraft/plugins" ;;
    *) plugins="${XDG_DATA_HOME:-$HOME/.local/share}/solidcraft/plugins" ;;
  esac
  mkdir -p "$plugins"
  rm -rf "$plugins/solidcraft-dice"
  cp -r "$out" "$plugins/solidcraft-dice"
  echo "installed to $plugins/solidcraft-dice"
fi
