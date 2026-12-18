#!/bin/sh
# Trunk hook after the build: appends ?v=<checksum of the build> to the app's
# own files (stylesheet, start script, loader, WebAssembly). GitHub Pages lets
# browsers cache files for ten minutes; without this, a fresh index.html could
# meet a cached older stylesheet (blocked by its integrity check: the page shows
# unstyled) or an older app. The file names stay stable for assets/boot.js.
set -eu
cd "$TRUNK_STAGING_DIR"
version=$(cat ./*.wasm ./*.js ./*.css | cksum | cut -d ' ' -f 1)
for js in ./*.js; do
    name=$(basename "$js" .js)
    # boot.js is versioned from index.html below; the service worker keeps its address.
    case "$name" in boot | sw) continue ;; esac
    sed -i.bak "s|'${name}_bg.wasm'|'${name}_bg.wasm?v=${version}'|" "$js"
    sed -i.bak "s|'./${name}.js'|'./${name}.js?v=${version}'|" boot.js
done
for css in ./*.css; do
    sed -i.bak "s|href=\"./$(basename "$css")\"|href=\"./$(basename "$css")?v=${version}\"|" index.html
done
sed -i.bak "s|src=\"./boot.js\"|src=\"./boot.js?v=${version}\"|" index.html
rm -f ./*.bak
