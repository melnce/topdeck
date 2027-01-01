#!/bin/sh
# Builds dist/engine.js. Needs Rust with: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")"
cargo build --release --lib --target wasm32-unknown-unknown
mkdir -p dist
python3 - <<'PY'
import base64
w = open("target/wasm32-unknown-unknown/release/mtg_engine.wasm", "rb").read()
t = open("web/engine.template.js").read()
open("dist/engine.js", "w").write(t.replace("@@WASM@@", base64.b64encode(w).decode()))
print("dist/engine.js:", len(w) // 1024, "KB of wasm")
PY
