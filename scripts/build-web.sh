#!/usr/bin/env bash
# Match the wasm-bindgen CLI to native/Cargo.toml / Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}
export PATH="$target/tools/bin:$PATH"
CARGO_PROFILE_RELEASE_STRIP=debuginfo cargo build --locked --release -p rustcraft-native --target wasm32-unknown-unknown
# Generate into a fresh directory so obsolete JS snippets cannot ship.
output=$(mktemp -d "$target/web-build.XXXXXXXX")
trap 'rm -rf -- "$output"' EXIT
wasm-bindgen "$target/wasm32-unknown-unknown/release/rustcraft-native.wasm" \
  --target web --out-dir "$output" --out-name rustcraft --no-typescript
rm -rf -- "$target/web"
mv "$output" "$target/web"
