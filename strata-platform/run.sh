#!/usr/bin/env bash
set -euo pipefail

# Strata Platform — unified entry point.
# Usage: ./run.sh [command] [args...]
#
# If called with arguments, dispatches to the single-command CLI.
# If called without arguments, starts the interactive REPL.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

case "${1:-}" in
    build)
        cargo build --release "$@"
        ;;
    test)
        cargo test "$@"
        ;;
    *)
        cargo run -- "$@"
        ;;
esac
