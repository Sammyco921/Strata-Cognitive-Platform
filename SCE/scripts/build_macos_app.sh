#!/usr/bin/env bash
#
# build_macos_app.sh
#
# Builds Strata as a native macOS .app bundle.
#
# Steps:
#   1. Build release binary
#   2. Create .app bundle structure
#   3. Copy binary
#   4. Generate Info.plist
#
# Deterministic: same source → identical output.
# No runtime configuration — purely a build-time packaging step.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
APP_NAME="Strata"
APP_BUNDLE="$PROJECT_DIR/$APP_NAME.app"
BINARY_SRC="$PROJECT_DIR/target/release/strata"
BINARY_DST_NAME="strata"

echo "=== Strata macOS App Bundle Builder ==="
echo "Project dir: $PROJECT_DIR"
echo "Output:      $APP_BUNDLE"

# Step 1: Build release binary
echo ""
echo "[1/4] Building release binary..."
cargo build --release --manifest-path "$PROJECT_DIR/Cargo.toml"

# Step 2: Create app bundle structure
echo "[2/4] Creating .app bundle structure..."
mkdir -p "$APP_BUNDLE/Contents/MacOS"
mkdir -p "$APP_BUNDLE/Contents/Resources"

# Step 3: Copy binary
echo "[3/4] Copying binary..."
cp "$BINARY_SRC" "$APP_BUNDLE/Contents/MacOS/$BINARY_DST_NAME"
chmod +x "$APP_BUNDLE/Contents/MacOS/$BINARY_DST_NAME"

# Step 4: Generate Info.plist
echo "[4/4] Generating Info.plist..."
cat > "$APP_BUNDLE/Contents/Info.plist" <<- PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>$APP_NAME</string>
    <key>CFBundleExecutable</key>
    <string>$BINARY_DST_NAME</string>
    <key>CFBundleIdentifier</key>
    <string>com.strata.platform</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$APP_NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.23</string>
    <key>CFBundleVersion</key>
    <string>0.23</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>Copyright © 2026 Strata Platform. All rights reserved.</string>
</dict>
</plist>
PLIST

echo ""
echo "=== Build complete ==="
echo "App bundle: $APP_BUNDLE"
echo "Binary:     $APP_BUNDLE/Contents/MacOS/$BINARY_DST_NAME"
echo ""

# Install to /Applications (requires sudo for write access)
if [ -d "/Applications" ]; then
    echo "Installing to /Applications..."
    # Remove existing installation if present
    rm -rf "/Applications/$APP_NAME.app" 2>/dev/null || true
    cp -R "$APP_BUNDLE" "/Applications/$APP_NAME.app"
    echo "Installed: /Applications/$APP_NAME.app"
    echo "To launch: open /Applications/$APP_NAME.app"
else
    echo "To launch: open $APP_BUNDLE"
fi
