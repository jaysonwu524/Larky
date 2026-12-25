#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p artifacts
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="src-tauri/target/release/bundle/macos/Larky.app"
# Display the product name in process lists as well as Finder and the Dock.
if [[ -f "$app/Contents/MacOS/larky" ]]; then
  mv "$app/Contents/MacOS/larky" "$app/Contents/MacOS/.rename"
  mv "$app/Contents/MacOS/.rename" "$app/Contents/MacOS/Larky"
  /usr/libexec/PlistBuddy -c 'Set :CFBundleExecutable Larky' "$app/Contents/Info.plist"
fi
# Local testing defaults to ad hoc. Release builders can keep the same identity across upgrades.
codesign --force --sign "${LARK_BRIDGE_SIGN_IDENTITY:--}" "$app"
codesign --verify --deep --strict "$app"
ditto "$app" "$stage/Larky.app"
cp docs/04-pilot.md "$stage/使用说明.txt"
cp docs/guide.pdf "$stage/使用说明书.pdf"
cp THIRD_PARTY.md "$stage/"
ln -s /Applications "$stage/Applications"
dmg="artifacts/Larky 0.9.14 macOS arm64.dmg"
hdiutil create -ov -volname "Larky" -srcfolder "$stage" -format UDZO "$dmg"
python3 packaging/dmg.py "$dmg"
