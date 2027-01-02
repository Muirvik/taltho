#!/bin/bash
# Builds Smidvi (the files stay Smidvi.app and Smidvi-<version>-<arch>.dmg) on macOS from one command.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
out=${SMIDVI_MAC_OUT:-"$root/.test/macos-build"}
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
arch=$(uname -m)
if [ "$arch" = "arm64" ] || [ "$arch" = "aarch64" ]; then
  arch_label="arm64"
else
  arch_label="x64"
fi

if [ ! -f "$root/web/dist/index.html" ]; then
  echo "web/dist/index.html ontbreekt; bouw eerst de web-app met web/build.sh." >&2
  exit 1
fi

if find "$root/locales/lookup.rs" "$root/locales/catalog.json" "$root/web/src" "$root/web/static" "$root/ios/Smidvi/TinyASR" "$root/shared/src" -type f -newer "$root/web/dist/index.html" -print -quit | grep -q .; then
  echo "Stale web bundle. Run web/build.sh first." >&2
  exit 1
fi

sh "$root/packaging/check-speech.sh"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$HOME=/home --remap-path-prefix=$root=/src"

echo "Building Smidvi server and desktop app ($version, $arch_label)..."
(cd "$root" && cargo build --release --locked -p smidvi)
(cd "$root/desktop" && cargo build --release --locked)

rm -rf "$out/stage" "$out/Smidvi.app" "$out/Smidvi-$version-$arch_label.dmg" "$out/Smidvi.iconset"
mkdir -p "$out/Smidvi.app/Contents/MacOS" "$out/Smidvi.app/Contents/Resources" "$out/Smidvi.iconset" "$out/stage"

cp "$root/desktop/target/release/smidvi-desktop" "$out/Smidvi.app/Contents/MacOS/smidvi-desktop"
cp "$root/target/release/smidvi" "$out/Smidvi.app/Contents/MacOS/smidvi"
chmod 755 "$out/Smidvi.app/Contents/MacOS/smidvi-desktop" "$out/Smidvi.app/Contents/MacOS/smidvi"
cp -R "$root/web/dist" "$out/Smidvi.app/Contents/Resources/web"
chmod -R a+rX "$out/Smidvi.app/Contents/Resources/web"

# Build macOS .icns icon from desktop/icons/icon.png
src_icon="$root/desktop/icons/icon.png"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$src_icon" --out "$out/Smidvi.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$src_icon" --out "$out/Smidvi.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$out/Smidvi.iconset" -o "$out/Smidvi.app/Contents/Resources/Smidvi.icns"
rm -rf "$out/Smidvi.iconset"

cat > "$out/Smidvi.app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>NSMicrophoneUsageDescription</key>
  <string>Use your microphone for on-device dictation in Smidvi.</string>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Smidvi</string>
  <key>CFBundleExecutable</key>
  <string>smidvi-desktop</string>
  <key>CFBundleIconFile</key>
  <string>Smidvi</string>
  <key>CFBundleIdentifier</key>
  <string>com.smidvi.desktop</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Smidvi</string>
  <key>LSHasLocalizedDisplayName</key>
  <true/>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$version</string>
  <key>CFBundleVersion</key>
  <string>$version</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSAppTransportSecurity</key>
  <dict>
    <key>NSAllowsLocalNetworking</key>
    <true/>
  </dict>
</dict>
</plist>
EOF

for lang in en nl fr de es; do
  dir="$out/Smidvi.app/Contents/Resources/$lang.lproj"
  mkdir -p "$dir"
  grep '^"NSMicrophoneUsageDescription"' "$root/ios/Smidvi/$lang.lproj/InfoPlist.strings" > "$dir/InfoPlist.strings"
  # Finder shows this name only while CFBundleDisplayName is the same as the file name.
  echo '"CFBundleDisplayName" = "Smidvi";' >> "$dir/InfoPlist.strings"
done

# Ad-hoc sign so macOS Gatekeeper / Apple Silicon executes cleanly
codesign --force --deep --sign - "$out/Smidvi.app"
codesign --verify --deep --strict "$out/Smidvi.app"

cp -R "$out/Smidvi.app" "$out/stage/Smidvi.app"
ln -s /Applications "$out/stage/Applications"
hdiutil create -volname "Smidvi" -srcfolder "$out/stage" -ov -format UDZO "$out/Smidvi-$version-$arch_label.dmg" >/dev/null
hdiutil verify "$out/Smidvi-$version-$arch_label.dmg"
rm -rf "$out/stage"

(cd "$out" && shasum -a 256 "Smidvi-$version-$arch_label.dmg" > "Smidvi-$version-$arch_label.dmg.sha256")
ls -lh "$out/Smidvi-$version-$arch_label.dmg"
