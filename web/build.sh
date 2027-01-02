#!/bin/sh
# Builds the web app into dist/. Needs Rust with wasm32-unknown-unknown, wasm-bindgen-cli 0.2.131 and wasm-opt.
# With "quick" it is ready in seconds, but large and slower to use.
# SMIDVI_PACK can name a finished smidvi program that packs the files; else it is built here.
set -eu
cd "$(dirname "$0")"
profile=${1:-web}
repo_root=$(cd .. && pwd)
cargo_home=${CARGO_HOME:-${HOME:-/root}/.cargo}
RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$repo_root=/src"
export RUSTFLAGS
cargo build --quiet --profile "$profile" --target wasm32-unknown-unknown -p smidvi-web
[ -n "${SMIDVI_PACK:-}" ] || [ "$profile" = quick ] || cargo build --quiet -p smidvi
target=$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')
# Set an absolute, new output directory to keep the previous build untouched.
out=${SMIDVI_WEB_OUT:-dist}
if [ -n "${SMIDVI_WEB_OUT:-}" ]; then
  case "$out" in /*) mkdir "$out" ;; *) echo "SMIDVI_WEB_OUT must be absolute" >&2; exit 1 ;; esac
else
  rm -rf dist
fi
mkdir -p "$out"/work
wasm-bindgen --target web --no-typescript --out-name smidvi --out-dir "$out"/work "$target/wasm32-unknown-unknown/$profile/smidvi-web.wasm"
if [ "$profile" = web ]; then
  wasm-opt -Oz --strip-debug --strip-producers --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue --converge "$out"/work/smidvi_bg.wasm -o "$out"/work/small.wasm
  mv "$out"/work/small.wasm "$out"/work/smidvi_bg.wasm
fi
cp -R static/settings static/fonts static/style.css static/brand.js static/locales.js static/awaken.js static/boot.js static/start.js static/theme.js static/push.js "$out"/work/
# Shared with the Apple app. Include all languages, offline, in every distribution.
(cd ../ios/Smidvi/TinyASR && sha256sum -c SHA256SUMS >/dev/null)
cp -R ../ios/Smidvi/TinyASR "$out"/work/
# A new name for every version, so that browsers may keep the files for good.
hash=$(cd "$out"/work && find . -type f | sort | xargs sha256sum | sha256sum | cut -c1-12)
mkdir "$out"/assets
mv "$out"/work "$out"/assets/$hash
cp static/icon* static/wordmark.svg static/manifest.webmanifest "$out"/
cp static/sw.js static/skill-library.json static/agent-library.json "$out"/
cp -R static/skills "$out"/skills
sed "s/HASH/$hash/" static/index.html > "$out"/index.html
[ "$profile" = quick ] || "${SMIDVI_PACK:-$target/debug/smidvi}" pack "$out"
chmod -R a+rX "$out"
