#!/usr/bin/env bash
# Builds every port, or the ones named, to WebAssembly, and puts each module
# beside its manifest as plugin.wasm.
#
#   scripts/build.sh                 # all of them
#   scripts/build.sh translate quick-mention
#
# Paths are remapped, so no module carries a path from the machine that built
# it, and the build fails if one does. PORTS_LOCK names a lock file to build
# under (flock), for a machine whose builds share one.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}

names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for dir in plugins/*/; do names+=("$(basename "$dir")"); done
fi
packages=()
for name in "${names[@]}"; do
  [ -f "plugins/$name/Cargo.toml" ] || { echo "no plugin called $name" >&2; exit 1; }
  packages+=(-p "$name")
done

cargo_home=${CARGO_HOME:-$HOME/.cargo}
rustup_home=${RUSTUP_HOME:-$HOME/.rustup}
export RUSTFLAGS="--remap-path-prefix=$ROOT=/ports --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$rustup_home=/rustup --remap-path-prefix=$HOME=/home"

build=(cargo build --release --target wasm32-unknown-unknown "${packages[@]}")
if [ -n "${PORTS_LOCK:-}" ]; then
  flock "$PORTS_LOCK" "${build[@]}"
else
  "${build[@]}"
fi

for name in "${names[@]}"; do
  module="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/${name//-/_}.wasm"
  if grep -aq -e "$HOME" -e "$ROOT" "$module"; then
    echo "$name: the module still carries a local path" >&2
    exit 1
  fi
  cp "$module" "plugins/$name/plugin.wasm"
  printf '%-24s %7d bytes  %s\n' "$name" "$(stat -c %s "plugins/$name/plugin.wasm")" \
    "$(sha256sum "plugins/$name/plugin.wasm" | cut -d' ' -f1)"
done
