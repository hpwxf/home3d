#!/bin/sh
# Builds one spike for the browser into dist/<crate>/ and prints its sizes.
# Usage: ./build-web.sh egui-scene|bevy-scene
set -eu
cd "$(dirname "$0")"
name=$1
out=dist/$name
cargo build --release --target wasm32-unknown-unknown -p "$name"
rm -rf "$out" && mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" \
    "target/wasm32-unknown-unknown/release/$name.wasm"
sed "s/@NAME@/$name/g" web/index.html > "$out/index.html"
cp web/home.html dist/index.html
wasm=$out/${name}_bg.wasm
raw=$(wc -c < "$wasm")
gz=$(gzip -9 -c "$wasm" | wc -c)
echo "$name: wasm $((raw / 1024)) KiB, gzip -9 $((gz / 1024)) KiB"
