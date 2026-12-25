#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p artifacts
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="src-tauri/target/release/bundle/macos/Lark Bridge.app"
# Display the product name in process lists as well as Finder and the Dock.
if [[ -f "$app/Contents/MacOS/lark-bridge" ]]; then
  mv "$app/Contents/MacOS/lark-bridge" "$app/Contents/MacOS/Lark Bridge"
  /usr/libexec/PlistBuddy -c 'Set :CFBundleExecutable Lark Bridge' "$app/Contents/Info.plist"
fi
# Local testing defaults to ad hoc. Release builders can keep the same identity across upgrades.
codesign --force --sign "${LARK_BRIDGE_SIGN_IDENTITY:--}" "$app"
codesign --verify --deep --strict "$app"
ditto "$app" "$stage/Lark Bridge.app"
cp docs/04-pilot.md "$stage/使用说明.txt"
cp docs/guide.pdf "$stage/使用说明书.pdf"
cp THIRD_PARTY.md "$stage/"
ln -s /Applications "$stage/Applications"
dmg="artifacts/Lark Bridge 0.9.6 macOS arm64.dmg"
hdiutil create -ov -volname "Lark Bridge" -srcfolder "$stage" -format UDZO "$dmg"
hdiutil verify "$dmg"
