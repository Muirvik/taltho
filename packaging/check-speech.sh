#!/bin/sh
# Reject a stale or incomplete web payload before creating an installer.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
source_dir="$root/ios/Smidvi/TinyASR"
set -- "${1:-$root/web/dist}"/assets/*/TinyASR
[ "$#" -eq 1 ] && [ -f "$1/SHA256SUMS" ] && cmp -s "$source_dir/SHA256SUMS" "$1/SHA256SUMS" || {
  echo "Missing or stale TinyASR files. Run web/build.sh." >&2
  exit 1
}
cd "$1"
if command -v sha256sum >/dev/null; then
  sha256sum -c SHA256SUMS >/dev/null
else
  shasum -a 256 -c SHA256SUMS >/dev/null
fi
