#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

echo "==> cargo build --release -p wb-app"
cargo build --release -p wb-app

APP="macos/ShowMeTheStock.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp target/release/wb-app "$APP/Contents/MacOS/ShowMeTheStock"
cp target/release/wb-cli "$APP/Contents/MacOS/wb-cli"
chmod +x "$APP/Contents/MacOS/ShowMeTheStock" "$APP/Contents/MacOS/wb-cli"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>ShowMeTheStock</string>
  <key>CFBundleDisplayName</key><string>ShowMeTheStock</string>
  <key>CFBundleIdentifier</key><string>com.showmethestock.desktop</string>
  <key>CFBundleVersion</key><string>0.1.0-alpha</string>
  <key>CFBundleShortVersionString</key><string>0.1.0-alpha</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleExecutable</key><string>ShowMeTheStock</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# ad-hoc 签名（未购买开发者证书；首次打开需右键 → 打开）
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

mkdir -p macos
cat > macos/Check-Pipeline.command <<'CMD'
#!/bin/bash
cd "$(dirname "$0")"
"ShowMeTheStock.app/Contents/MacOS/wb-cli" --doctor
echo
read -p "Run pipeline? (ingest/quotes/positions/reco/fallback, blank=skip): " MODE
if [ -n "$MODE" ]; then "ShowMeTheStock.app/Contents/MacOS/wb-cli" --pipeline "$MODE"; fi
read -p "Press Enter to close..."
CMD
chmod +x macos/Check-Pipeline.command
rm -f macos/ShowMeTheStock-macOS.zip
(cd macos && zip -r ShowMeTheStock-macOS.zip ShowMeTheStock.app Check-Pipeline.command)

echo "==> done: macos/ShowMeTheStock-macOS.zip"
echo "    (未签名，首次打开请右键 → 打开；或 xattr -dr com.apple.quarantine $APP)"
