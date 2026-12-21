#!/bin/sh
# Builds the whole site into dist/: the hub at the root, every other app in
# apps/ into dist/<its folder name>/, the path it is published under.
# Without arguments a release build; extra arguments go to `trunk build`.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
rm -rf "$root/dist"
# The hub first: Trunk empties its target folder.
sh "$root/scripts/build-app.sh" hub "$root/dist" "$@"
for dir in "$root"/apps/*/; do
    app=$(basename "$dir")
    [ "$app" = hub ] || sh "$root/scripts/build-app.sh" "$app" "$root/dist" "$@"
done
