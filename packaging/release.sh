#!/bin/sh
# Collects the files of one release in a folder, with their checksums.
# First: cargo build --release -p smidvi, web/build.sh and, for the desktop app,
# packaging/windows/build.sh and makepkg.
#   packaging/release.sh OUT [SmidviSetup-0.11.1.exe] [smidvi-desktop-0.11.1-1-x86_64.pkg.tar.zst]
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
[ $# -ge 1 ] || { sed -n 2,5p "$0"; exit 2; }
python3 "$root/locales/check.py"
out=$1
shift
mkdir -p "$out"
[ -z "$(ls -A "$out")" ] || { echo "$out is not empty." >&2; exit 1; }
test -s "$root/web/dist/index.html" && test -x "$root/target/release/smidvi" || { echo "Missing web or server build" >&2; exit 1; }
if [ -n "$(find "$root/locales/lookup.rs" "$root/locales/catalog.json" "$root/web/src" "$root/web/static" "$root/ios/Smidvi/TinyASR" "$root/shared/src" -newer "$root/web/dist/index.html" -print -quit)" ] ||
  [ -n "$(find "$root/server/src" "$root/shared/src" -newer "$root/target/release/smidvi" -print -quit)" ]; then
  echo "The build is older than the source. Build the server and the web app first." >&2
  exit 1
fi
sh "$root/packaging/check-speech.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/smidvi/target/release" "$work/smidvi/web"
cp "$root/install.sh" "$root/smidvi.toml" "$root/LICENSE" "$root/README.md" "$work/smidvi/"
mkdir "$work/smidvi/deploy"
for f in Dockerfile box.Dockerfile boxes.Dockerfile build.sh image.sh install.sh qwen-token-plan.json \
  boxes.toml smidvi-shielded.toml smidvi-full.toml compose.shielded.yml compose.full.yml \
  compose.net.yml compose.https.yml compose.outside.yml; do
  cp "$root/deploy/$f" "$work/smidvi/deploy/"
done
cp "$root/target/release/smidvi" "$work/smidvi/target/release/"
cp -R "$root/web/dist" "$work/smidvi/web/"
# install.sh sees by this file that nothing has to be built.
version=$(awk -F '"' '
  /^\[/ { package_section = ($0 == "[workspace.package]") }
  package_section && /^version[[:space:]]*=/ { print $2; exit }
' "$root/Cargo.toml")
[ -n "$version" ] || { echo "Missing workspace version in Cargo.toml" >&2; exit 1; }
printf '%s\n' "$version" >"$work/smidvi/RELEASE"
chmod -R a+rX "$work/smidvi"
tar -C "$work" --owner=0 --group=0 --sort=name -czf "$out/smidvi-linux-x64.tar.gz" smidvi
cp "$root/install.sh" "$out/"
for f in "$@"; do cp "$f" "$out/"; done
(cd "$out" && sha256sum -- * >"$work/sums" && mv "$work/sums" SHA256SUMS)
ls -lh "$out"
