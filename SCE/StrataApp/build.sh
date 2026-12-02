#!/bin/bash
set -euo pipefail

# Run from project root
cd "$(dirname "$0")/.."

APP_NAME="Strata"
SWIFT_BUILD_DIR="StrataApp/.build/debug"
RUST_BUILD_DIR="target/debug"
APP_BUNDLE="StrataApp/$APP_NAME.app"

echo "Building Rust bridge server..."
cargo build 2>&1 | tail -3

echo "Building SwiftUI app..."
(cd StrataApp && swift build) 2>&1 | tail -3

echo "Creating $APP_BUNDLE..."
rm -rf "$APP_BUNDLE"
mkdir -p "$APP_BUNDLE/Contents/MacOS"

cp "$RUST_BUILD_DIR/strata" "$APP_BUNDLE/Contents/MacOS/bridge"
cp "$SWIFT_BUILD_DIR/$APP_NAME" "$APP_BUNDLE/Contents/MacOS/$APP_NAME"
cp StrataApp/Info.plist "$APP_BUNDLE/Contents/"

echo "Done: $APP_BUNDLE"
echo ""
echo "To launch: open \"$APP_BUNDLE\""
echo "To add to Dock: drag $APP_BUNDLE to your Dock"
