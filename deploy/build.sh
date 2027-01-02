#!/bin/sh
# Builds the three images for one version tag: smidvi, smidvi-box and smidvi-boxes.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tag=${SMIDVI_TAG:-0.11.1}
"$here/image.sh" "smidvi:$tag"
docker build -f "$here/box.Dockerfile" --build-arg "BASE=smidvi:$tag" -t "smidvi-box:$tag" "$here"
docker build -f "$here/boxes.Dockerfile" --build-arg "BASE=smidvi:$tag" -t "smidvi-boxes:$tag" "$here"
