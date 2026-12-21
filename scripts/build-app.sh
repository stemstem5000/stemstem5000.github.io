#!/bin/sh
# Builds one app into a site folder, at the path it is published under: the hub
# at its root, every other app in <site folder>/<its folder name>/.
# Usage: build-app.sh <app> <site folder> [arguments for `trunk build`, default --release]
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
app=$1
mkdir -p "$2"
site=$(cd "$2" && pwd)
shift 2
args=${*:---release}
[ "$app" = hub ] && target=$site || target=$site/$app
cd "$root/apps/$app"
trunk build $args --dist "$target"
