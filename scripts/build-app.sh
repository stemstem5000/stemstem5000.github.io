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
# The version shown in the settings: how many commits led to this build, and the day of the
# last one. Goes up by itself. A shallow clone does not know the number, so there is none then.
if [ "$(git rev-parse --is-shallow-repository 2>/dev/null)" = false ]; then
    APP_VERSION="$(git rev-list --count HEAD) vom $(TZ=Europe/Zurich git log -1 --format=%cd --date=format-local:%d.%m.%Y)"
    export APP_VERSION
fi
trunk build $args --dist "$target"
# The licences of all libraries, linked in «Über die Apps».
[ "$app" != hub ] || python3 "$root/scripts/licenses.py" "$target/licenses.txt"
