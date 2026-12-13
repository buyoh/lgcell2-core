#!/bin/bash

set -eu
cd "$(dirname "$0")"

# wasm-pack は内部で cargo build（--lib --target wasm32-unknown-unknown）を実行するため、
# 事前の cargo build は不要。

# release: サイズ優先の [profile.wasm-release]（[profile.release] は CLI 向けの速度優先）
wasm-pack build --profile wasm-release --target bundler --no-default-features --features wasm

# debug (optional)
if [ "${NO_DEBUG:-false}" != "true" ]; then
  wasm-pack build --dev --out-dir pkg-dev --target bundler --no-default-features --features wasm
fi
