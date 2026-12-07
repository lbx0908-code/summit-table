#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
  run) shift; exec cargo run --locked --release -- "$@" ;;
  build) exec cargo build --release --locked ;;
  test) exec cargo test --release --locked ;;
  package)
    shift
    if [[ $# == 0 ]]; then set -- aarch64-unknown-linux-gnu; fi
    for target in "$@"; do
      flags=(--release --locked --target "$target")
      if [[ $target == aarch64-unknown-linux-gnu ]]; then
        : "${GIZLET_RAYLIB_LIB:?Set GIZLET_RAYLIB_LIB to the Gizlet OS Runtime 1 raylib directory}"
        flags+=(--features gizlet-os)
      fi
      cargo build "${flags[@]}"
      "${PYTHON:-python3}" scripts/pack.py "$target"
    done ;;
  *) echo "Usage: ./scripts/dev.sh run|build|test|package [TARGET ...]" >&2; exit 2 ;;
esac
