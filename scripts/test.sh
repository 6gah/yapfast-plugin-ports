#!/usr/bin/env bash
# Tests every port, or the ones named:
#   1. each crate's own unit tests, natively;
#   2. the behaviour tests in harness/tests, which run each built plugin.wasm in
#      Yapfast's real plugin helper (YAPFAST_PLUGINS, the `yapfast-plugins`
#      binary of a Yapfast build), with harness/src as the parent;
#   3. registry/: every entry verified by the helper's own `verify-entry`, as a
#      registry's CI does, against this repository on disk.
#
#   YAPFAST_PLUGINS=…/yapfast-plugins scripts/test.sh [--keep-going] [name ...]
#
# It stops at the first step that fails, unless --keep-going is given: then
# every suite runs, and the failures are listed at the end. A folder under
# plugins/ without a port.json (a port still being made) is left out, and said.
# (A helper from before plugins-next3 250a8cda4 also needs PORTS_OLD_HELPER=1.)
set -uo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
: "${YAPFAST_PLUGINS:?set YAPFAST_PLUGINS to a yapfast-plugins helper built from Yapfast}"

keep_going=0
names=()
for arg in "$@"; do
  case "$arg" in
    --keep-going|-k) keep_going=1 ;;
    *) names+=("$arg") ;;
  esac
done
if [ ${#names[@]} -eq 0 ]; then
  for dir in plugins/*/; do names+=("$(basename "$dir")"); done
fi

ready=()
for name in "${names[@]}"; do
  if [ ! -f "plugins/$name/Cargo.toml" ]; then
    echo "no plugin called $name" >&2
    exit 2
  fi
  if [ ! -f "plugins/$name/port.json" ] || [ ! -f "plugins/$name/yapfast-plugin.json" ]; then
    echo "skip $name: no port.json or manifest yet"
    continue
  fi
  ready+=("$name")
done
names=("${ready[@]}")
[ ${#names[@]} -gt 0 ] || { echo "nothing to test"; exit 0; }

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
failures=()
fail_fast=(--no-fail-fast)
[ $keep_going -eq 1 ] || fail_fast=()

# Runs one cargo test step, printing its result lines; adds what failed to
# `failures` (each failing test by its suite, or the step when it didn't build).
run_step() {
  local label=$1; shift
  local log="$scratch/$label.log"
  # The flag goes to cargo, before the test binary's own `--`.
  "$1" "$2" "${fail_fast[@]}" "${@:3}" >"$log" 2>&1
  local status=$?
  grep -E "^test result|^     Running|panicked" "$log" | sed -E 's/^ +Running/  running/'
  if [ $status -ne 0 ]; then
    local found=0 suite=""
    while IFS= read -r line; do
      case "$line" in
        *"Running "*) suite=$(sed -E 's/.*Running (unittests )?([^ ]+).*/\2/' <<<"$line") ;;
        "test "*" ... FAILED") failures+=("$label: $suite: $(sed -E 's/^test (.*) \.\.\. FAILED$/\1/' <<<"$line")"); found=1 ;;
      esac
    done <"$log"
    if [ $found -eq 0 ]; then
      failures+=("$label: didn't build or run (see below)")
      grep -E "^error" -A8 "$log" | head -40
    fi
    if [ $keep_going -eq 0 ]; then
      grep -E "^---- |panicked|^error" -A12 "$log" | head -80
      return 1
    fi
  fi
  return 0
}

packages=(-p yapfast-ports-kit)
tests=()
for name in "${names[@]}"; do
  packages+=(-p "$name")
  [ -f "harness/tests/${name//-/_}.rs" ] && tests+=(--test "${name//-/_}")
done

echo "== unit tests"
run_step unit cargo test "${packages[@]}" || exit 1

echo "== behaviour tests in the helper"
if [ ${#tests[@]} -gt 0 ]; then
  # Without -q, so each failing test names itself on a line of its own.
  run_step behaviour cargo test -p ports-harness "${tests[@]}" -- --test-threads 4 || exit 1
fi

echo "== registry entries"
verified=0
if python3 -I scripts/catalog.py --repo "file://$ROOT" --out "$scratch" >/dev/null; then
  for name in "${names[@]}"; do
    id=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "plugins/$name/yapfast-plugin.json")
    answer=$(cd "$scratch/registry" && "$YAPFAST_PLUGINS" verify-entry "plugins/$id.json" || true)
    case "$answer" in
      *'"kind":"verified"'*) echo "ok   $name"; verified=$((verified + 1)) ;;
      *) echo "FAIL $name: $answer"; failures+=("registry: $name") ;;
    esac
  done
else
  failures+=("registry: catalog.py failed")
fi

passed=$(cat "$scratch"/*.log 2>/dev/null | grep -oE "^test result: [A-Za-z]+\. [0-9]+ passed" | grep -oE "[0-9]+ passed" | awk '{s+=$1} END {print s+0}')
failed=$(cat "$scratch"/*.log 2>/dev/null | grep -oE "[0-9]+ failed" | awk '{s+=$1} END {print s+0}')
suites=$(cat "$scratch"/*.log 2>/dev/null | grep -cE "^test result")
echo "== $suites suites, $passed tests passed, $failed failed; $verified of ${#names[@]} entries verified"
if [ ${#failures[@]} -gt 0 ]; then
  echo "== failures"
  printf '  %s\n' "${failures[@]}"
  exit 1
fi
