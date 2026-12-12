#!/usr/bin/env bash
# Builds the kit's test-only demo plugin to plugin.wasm beside its manifest,
# for harness/tests/kit_demo.rs:
#   kit/demo/build.sh && cargo test -p ports-harness --test kit_demo
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/../../target}
cargo build --release --target wasm32-unknown-unknown
cp "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/kit_demo.wasm" plugin.wasm
printf 'kit-demo %d bytes\n' "$(stat -c %s plugin.wasm)"
