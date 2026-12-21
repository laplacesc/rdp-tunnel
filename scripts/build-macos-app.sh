#!/usr/bin/env bash
set -euo pipefail

# Build Rust client-ffi library, regenerate Swift bindings, and bundle RdpTunnelDesktop.app
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PROFILE="${1:-release}"
CARGO_FLAG=""
if [[ "$PROFILE" == "release" ]]; then
  CARGO_FLAG="--release"
fi

echo "==> Building client-ffi ($PROFILE)"
cargo build -p client-ffi --lib $CARGO_FLAG

LIB_PATH="$ROOT/target/$PROFILE/libclient_ffi.dylib"
OUT_DIR="$ROOT/apps/macos/Sources/RdpTunnelFFI"
C_HDR_DIR="$ROOT/apps/macos/Sources/CClientFFI/include"
mkdir -p "$OUT_DIR" "$C_HDR_DIR"

echo "==> Generating UniFFI Swift bindings"
cargo run -p client-ffi --bin uniffi-bindgen -- generate \
  --library "$LIB_PATH" \
  --language swift \
  --out-dir "$OUT_DIR"

mv "$OUT_DIR/client_ffiFFI.h" "$C_HDR_DIR/client_ffiFFI.h"
mv "$OUT_DIR/client_ffiFFI.modulemap" "$C_HDR_DIR/module.modulemap"

echo "==> Building SwiftUI macOS app ($PROFILE)"
# SwiftPM's default swiftbuild stamps LC_BUILD_VERSION sdk = minos (14.0), which puts AppKit
# MenuBarExtra(.window) into legacy square-corner compatibility mode on newer macOS releases.
SDK_VER="$(xcrun --sdk macosx --show-sdk-version 2>/dev/null || true)"
SWIFT_LINK_FLAGS=()
if [[ -n "$SDK_VER" ]]; then
  SWIFT_LINK_FLAGS=(-Xlinker -platform_version -Xlinker macos -Xlinker 14.0 -Xlinker "$SDK_VER")
fi
(cd "$ROOT/apps/macos" && swift build -c "$PROFILE" "${SWIFT_LINK_FLAGS[@]}")

APP_BUNDLE="$ROOT/dist/RdpTunnelDesktop.app"
rm -rf "$APP_BUNDLE"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Frameworks" "$APP_BUNDLE/Contents/Resources"

echo "==> Generating macOS AppIcon.icns"
swift "$ROOT/scripts/generate-macos-icon.swift" "$APP_BUNDLE/Contents/Resources/AppIcon.icns"

cp "$ROOT/apps/macos/.build/$PROFILE/RdpTunnelApp" "$APP_BUNDLE/Contents/MacOS/RdpTunnelApp"
cp "$LIB_PATH" "$APP_BUNDLE/Contents/MacOS/libclient_ffi.dylib"
install_name_tool -id "@executable_path/libclient_ffi.dylib" "$APP_BUNDLE/Contents/MacOS/libclient_ffi.dylib"
OLD_FFI_PATH="$(otool -L "$APP_BUNDLE/Contents/MacOS/RdpTunnelApp" | awk '/libclient_ffi\.dylib/{print $1; exit}')"
if [[ -n "$OLD_FFI_PATH" && "$OLD_FFI_PATH" != "@executable_path/libclient_ffi.dylib" ]]; then
  install_name_tool -change "$OLD_FFI_PATH" "@executable_path/libclient_ffi.dylib" "$APP_BUNDLE/Contents/MacOS/RdpTunnelApp"
fi

# Same source as the release tag check in CI and client-core's update check.
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -1)"
cat > "$APP_BUNDLE/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>RdpTunnelApp</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>com.rdptunnel.desktop</string>
  <key>CFBundleName</key>
  <string>RDP Tunnel Desktop</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$VERSION</string>
  <key>CFBundleVersion</key>
  <string>$VERSION</string>
  <key>LSMinimumSystemVersion</key>
  <string>14.0</string>
  <key>LSUIElement</key>
  <true/>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$APP_BUNDLE"
echo "==> Bundled $APP_BUNDLE"
