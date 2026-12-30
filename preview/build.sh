#!/bin/sh
# Builds the shareable preview page. Needs: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/preview.wasm ../client/src/game.wasm
cd ../client && npm run build:preview
