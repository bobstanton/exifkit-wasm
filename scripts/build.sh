#!/usr/bin/env bash
set -euo pipefail
mkdir -p dist
version=$(python3 scripts/version.py)
echo "Building exifkit $version"
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/exifkit_wasm.wasm dist/exifkit.wasm
node --test tests/wasm.test.mjs
(cd dist && sha256sum exifkit.wasm > exifkit.wasm.sha256)
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "version=$version" >> "$GITHUB_OUTPUT"
fi
