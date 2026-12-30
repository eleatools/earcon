#!/bin/sh
# Builds earcon.wasm next to index.html.
# Needs: rustup target add wasm32-unknown-unknown
set -eu
cd "$(dirname "$0")"
cargo build --release --locked --target wasm32-unknown-unknown
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/earcon_site.wasm" earcon.wasm
echo "Built. To view it: python3 -m http.server --directory $(pwd) 8017"
