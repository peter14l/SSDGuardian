#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT/src/engine"
echo "==> Building Rust engine (staticlib)"
cargo build --release -p guardian-ffi
mkdir -p "$ROOT/src/macos/SSDGuardianMac/lib"
cp "$ROOT/src/engine/target/release/libguardian_ffi.a" "$ROOT/src/macos/SSDGuardianMac/lib/"
# also copy dylib for local debug runs
cp "$ROOT/src/engine/target/release/libguardian_ffi.dylib" "$ROOT/src/macos/SSDGuardianMac/lib/" 2>/dev/null || true

echo "==> Building SwiftUI app"
cd "$ROOT/src/macos/SSDGuardianMac"
swift build -c release

BIN="$(swift build -c release --show-bin-path)/SSDGuardianMac"
APP="$ROOT/dist/SSDGuardian.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
cp "$BIN" "$APP/Contents/MacOS/SSDGuardianMac"
if [ -f "$ROOT/src/macos/SSDGuardianMac/lib/libguardian_ffi.dylib" ]; then
  cp "$ROOT/src/macos/SSDGuardianMac/lib/libguardian_ffi.dylib" "$APP/Contents/Frameworks/"
  install_name_tool -add_rpath "@executable_path/../Frameworks" "$APP/Contents/MacOS/SSDGuardianMac" 2>/dev/null || true
fi
cat > "$APP/Contents/Info.plist" << 'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>SSD Guardian</string>
  <key>CFBundleDisplayName</key><string>SSD Guardian</string>
  <key>CFBundleIdentifier</key><string>com.ssdguardian.app</string>
  <key>CFBundleVersion</key><string>0.1.0</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleExecutable</key><string>SSDGuardianMac</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Copyright © 2026 SSD Guardian Contributors</string>
</dict>
</plist>
PLIST
echo "==> App bundle: $APP"
