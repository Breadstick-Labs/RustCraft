#!/usr/bin/env bash
# Match the wasm-bindgen CLI to native/Cargo.toml / Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}
export PATH="$target/tools/bin:$PATH"
CARGO_PROFILE_RELEASE_STRIP=debuginfo cargo build --locked --release -p rustcraft-native --bin rustcraft-native --target wasm32-unknown-unknown
# Generate into a fresh directory so obsolete JS snippets cannot ship.
output=$(mktemp -d "$target/web-build.XXXXXXXX")
trap 'rm -rf -- "$output"' EXIT
# Omit debug names from both release downloads. The terrain Worker clones
# the player's compiled module and needs no separate Wasm package.
wasm-bindgen "$target/wasm32-unknown-unknown/release/rustcraft-native.wasm" \
  --target web --out-dir "$output" --out-name rustcraft --no-typescript --remove-name-section
# Keep item-studio out of the player and publish both modules atomically.
CARGO_PROFILE_RELEASE_STRIP=debuginfo cargo build --locked --release -p rustcraft-native \
  --bin rustcraft-studio --features item-studio --target wasm32-unknown-unknown
wasm-bindgen "$target/wasm32-unknown-unknown/release/rustcraft-studio.wasm" \
  --target web --out-dir "$output/studio" --out-name studio --no-typescript --remove-name-section
rm -rf -- "$target/web"
mv "$output" "$target/web"
