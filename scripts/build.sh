#!/bin/sh
# Builds the whole site into dist/: the hub at the root, every other app in
# apps/ into dist/<its folder name>/, the path it is published under.
# Without arguments a release build; extra arguments go to `trunk build`.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
args=${*:---release}
rm -rf "$root/dist"
(cd "$root/apps/hub" && trunk build $args --dist "$root/dist")
for dir in "$root"/apps/*/; do
    app=$(basename "$dir")
    [ "$app" = hub ] && continue
    (cd "$dir" && trunk build $args --dist "$root/dist/$app")
done
