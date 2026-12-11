#!/usr/bin/env bash
# Builds the SwiftUI app: dist-mac/DataDive.app (Apple Silicon + Intel) and dist-mac/DataDive.dmg.
#   macos/build.sh            release build
#   macos/build.sh --debug    quicker, Apple Silicon only, no DMG
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
[ "$(uname)" = "Darwin" ] || { echo "macOS only – skipped."; exit 0; }
export MACOSX_DEPLOYMENT_TARGET=15.0
VERSION=$(grep -m1 '^version' core/Cargo.toml | cut -d'"' -f2)
mkdir -p target/core-mac
if [ "${1:-}" = "--debug" ]; then
  cargo build -p datadive-core --release --target aarch64-apple-darwin
  cp target/aarch64-apple-darwin/release/libdatadive_core.a target/core-mac/
  (cd macos && swift build)
  BIN="$(cd macos && swift build --show-bin-path)/DataDive"
else
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1 || true
  cargo build -p datadive-core --release --target aarch64-apple-darwin
  cargo build -p datadive-core --release --target x86_64-apple-darwin
  lipo -create target/aarch64-apple-darwin/release/libdatadive_core.a target/x86_64-apple-darwin/release/libdatadive_core.a -output target/core-mac/libdatadive_core.a
  (cd macos && swift build -c release --arch arm64 --arch x86_64)
  BIN="$(cd macos && swift build -c release --arch arm64 --arch x86_64 --show-bin-path)/DataDive"
fi
APP=dist-mac/DataDive.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/DataDive"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>DataDive</string>
  <key>CFBundleDisplayName</key><string>DataDive</string>
  <key>CFBundleIdentifier</key><string>app.datadive.mac</string>
  <key>CFBundleExecutable</key><string>DataDive</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.business</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>DataDive Report</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Owner</string>
      <key>LSItemContentTypes</key><array><string>app.datadive.report</string></array>
    </dict>
  </array>
  <key>UTExportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>app.datadive.report</string>
      <key>UTTypeDescription</key><string>DataDive Report</string>
      <key>UTTypeConformsTo</key><array><string>public.json</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>dive</string></array></dict>
    </dict>
  </array>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null
xattr -cr "$APP" 2>/dev/null || true
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || echo "note: ad-hoc signing failed"
if [ "${1:-}" != "--debug" ]; then
  hdiutil create -volname DataDive -srcfolder "$APP" -ov -format UDZO dist-mac/DataDive.dmg >/dev/null
fi
echo "macOS app ready: $APP ($(lipo -archs "$APP/Contents/MacOS/DataDive"))"
