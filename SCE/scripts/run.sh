#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

echo "=== Strata Desktop ==="
echo "Building (release)..."
cargo build --release --manifest-path "$PROJECT_DIR/Cargo.toml"

echo "Launching Strata..."
"$PROJECT_DIR/target/release/strata"
