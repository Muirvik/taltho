#!/bin/sh
# Checks the Docker socket group, builds missing images and starts one compose setup.
# Usage: deploy/install.sh [shielded|full] [up|down|config ...]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
mode=${1:-shielded}
action=${2:-up}
[ $# -gt 0 ] && shift
[ $# -gt 0 ] && shift
case "$mode" in
  shielded|full) ;;
  *) echo "usage: deploy/install.sh [shielded|full] [up|down|config ...]" >&2; exit 2 ;;
esac
socket=${DOCKER_SOCKET:-/var/run/docker.sock}
if [ ! -S "$socket" ]; then
  echo "No Docker socket at $socket. Start Docker or set DOCKER_SOCKET." >&2
  exit 1
fi
actual=$(stat -c %g "$socket" 2>/dev/null || stat -f %g "$socket" 2>/dev/null || true)
if [ -z "$actual" ]; then
  echo "Could not read the group of $socket. Use a computer with GNU or BSD stat." >&2
  exit 1
fi
if [ -n "${DOCKER_GID:-}" ] && [ "$DOCKER_GID" != "$actual" ]; then
  echo "DOCKER_GID=$DOCKER_GID does not match group $actual of $socket." >&2
  exit 1
fi
# A numeric group id is enough for group_add, also when the group has no name.
export DOCKER_GID="$actual"
export SMIDVI_TAG="${SMIDVI_TAG:-0.11.1}"
export SMIDVI_PROJECT="${SMIDVI_PROJECT:-smidvi-$mode}"
export SMIDVI_PORT="${SMIDVI_PORT:-8790}"
# SMIDVI_EXTRA adds compose files from this folder, such as "net https".
[ "$action" != up ] || set -- -d "$@"
set -- -p "$SMIDVI_PROJECT" "$action" "$@"
for extra in ${SMIDVI_EXTRA:-}; do
  set -- -f "$here/compose.$extra.yml" "$@"
done
set -- -f "$here/compose.$mode.yml" "$@"
if [ "$action" = "up" ]; then
  if ! docker image inspect "smidvi:$SMIDVI_TAG" >/dev/null 2>&1; then
    echo "Image smidvi:$SMIDVI_TAG is missing; run deploy/build.sh first." >&2
    exit 1
  fi
  if [ "$mode" = "shielded" ]; then
    for image in "smidvi-box:$SMIDVI_TAG" "smidvi-boxes:$SMIDVI_TAG"; do
      if ! docker image inspect "$image" >/dev/null 2>&1; then
        echo "Image $image is missing; run deploy/build.sh first." >&2
        exit 1
      fi
    done
  fi
fi
exec docker compose "$@"
