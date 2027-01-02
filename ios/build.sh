#!/bin/bash
# Generates the Xcode project, builds the Smidvi iOS app for Simulator and runs unit tests.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
ios="$root/ios"
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
case "${1:-}" in
  ""|--verify) ;;
  *) echo "Usage: bash ios/build.sh [--verify]" >&2; exit 2 ;;
esac

(cd "$ios/Smidvi/TinyASR" && shasum -a 256 -c SHA256SUMS >/dev/null)

# Generate Assets.xcassets (AppIcon + LaunchBackground) from ios/icon-1024.png
assets="$ios/Smidvi/Assets.xcassets"
mkdir -p "$assets/AppIcon.appiconset" "$assets/LaunchBackground.colorset"
cat > "$assets/Contents.json" <<'JSON'
{ "info": { "author": "xcode", "version": 1 } }
JSON

cat > "$assets/LaunchBackground.colorset/Contents.json" <<'JSON'
{
  "colors": [
    {
      "idiom": "universal",
      "color": {
        "color-space": "srgb",
        "components": { "red": "0.957", "green": "0.969", "blue": "0.965", "alpha": "1.000" }
      }
    },
    {
      "idiom": "universal",
      "appearances": [{ "appearance": "luminosity", "value": "dark" }],
      "color": {
        "color-space": "srgb",
        "components": { "red": "0.063", "green": "0.102", "blue": "0.114", "alpha": "1.000" }
      }
    }
  ],
  "info": { "author": "xcode", "version": 1 }
}
JSON

# iOS rounds the corners itself, so this icon fills the whole square.
cp "$ios/icon-1024.png" "$assets/AppIcon.appiconset/AppIcon-1024.png"
cat > "$assets/AppIcon.appiconset/Contents.json" <<'JSON'
{
  "images": [
    {
      "filename": "AppIcon-1024.png",
      "idiom": "universal",
      "platform": "ios",
      "size": "1024x1024"
    }
  ],
  "info": { "author": "xcode", "version": 1 }
}
JSON

cd "$ios"
xcodegen generate

# Pick a device by type, even if its display name was changed in Simulator.
# Xcode can list old runtimes first. Prefer the most recent usable runtime.
devices=$(xcrun simctl list devices available -j)
test_family() {
  local family=$1 sim_id
  sim_id=$(python3 -c '
import json, re, sys
family = sys.argv[1]
candidates = []
for runtime, devs in json.load(sys.stdin)["devices"].items():
    match = re.search(r"(?:^|\.)iOS-([0-9-]+)$", runtime)
    if not match:
        continue
    version = tuple(map(int, match[1].split("-")))
    if version < (17,):
        continue
    for d in devs:
        kind = d.get("deviceTypeIdentifier", "").split(".")[-1] or d.get("name", "")
        if d.get("isAvailable") and kind.startswith(family) and d.get("udid"):
            candidates.append((version, d["udid"]))
if not candidates:
    sys.exit(f"No available {family} simulator with iOS 17 or newer")
print(max(candidates, key=lambda e: e[0])[1])
' "$family" <<< "$devices") || return 1
  echo "Testing on $family"
  xcodebuild test -project Smidvi.xcodeproj -scheme Smidvi \
    -destination "platform=iOS Simulator,id=$sim_id" \
    -derivedDataPath "$ios/.build" CODE_SIGNING_ALLOWED=NO
}

test_family iPhone
if [[ ${1:-} == --verify ]]; then
  test_family iPad
  xcodebuild build -project Smidvi.xcodeproj -scheme Smidvi \
    -configuration Release -destination "generic/platform=iOS" -sdk iphoneos \
    -derivedDataPath "$ios/.build-device" CODE_SIGNING_ALLOWED=NO
  app="$ios/.build-device/Build/Products/Release-iphoneos/Smidvi.app"
  test -s "$app/Smidvi"
  xcrun lipo -verify_arch arm64 "$app/Smidvi"
  echo "Verified unsigned iOS build: $app"
fi
