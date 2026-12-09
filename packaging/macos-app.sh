#!/usr/bin/env bash
# Assembles the macOS app and the disk image attached to a GitHub Release.
# Info.plist carries NSBluetoothAlwaysUsageDescription: without it macOS kills the process on BLE.
# The signature is ad hoc, so this Mac remembers the Bluetooth permission for this bundle id.
# It is not a Developer ID signature, and the app is not notarized.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -n "${HOME:-}" ] && [ -f "$HOME/.cargo/env" ]; then
  source "$HOME/.cargo/env"
fi

bin="${1:?path to the h3p binary}"
version=$(python3 packaging/release_meta.py version)
triple=$(rustc -vV | sed -n 's/^host: //p')
stage="dist/H3P-${version}-macos"
app="$stage/H3P.app"
notices="$(mktemp)"
trap 'rm -f "$notices"' EXIT

python3 packaging/release_meta.py notices "$triple" >"$notices"
chmod 644 "$notices"
rm -rf "$stage"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/h3p"
chmod 755 "$app/Contents/MacOS/h3p"
cp assets/icon.icns "$app/Contents/Resources/icon.icns"
cp LICENSE "$app/Contents/Resources/LICENSE"
cp "$notices" "$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"
cp LICENSE "$stage/LICENSE"
cp "$notices" "$stage/THIRD-PARTY-NOTICES.txt"

cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>H3P</string>
  <key>CFBundleDisplayName</key><string>H3P</string>
  <key>CFBundleIdentifier</key><string>app.h3p</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundleExecutable</key><string>h3p</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSBluetoothAlwaysUsageDescription</key>
  <string>The app uses Bluetooth to configure the QCY H3 Pro headphones (ANC, EQ, keys and other settings).</string>
</dict>
</plist>
PLIST

xattr -cr "$app"
codesign --force --deep --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$stage/Applications"
dmg="dist/H3P-${version}-macos-universal.dmg"
rm -f "$dmg"
hdiutil create -volname "H3P" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg"
hdiutil verify "$dmg"
echo "OK: $dmg"
