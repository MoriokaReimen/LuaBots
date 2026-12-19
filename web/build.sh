#!/usr/bin/env bash
# Writes the web version to target/web (specs/web-version/requirement.md, FR-1).
#
# usage: WASI_SDK_PATH=<directory of WASI SDK 34> web/build.sh
# Needs node and the Rust target wasm32-unknown-unknown.
set -euo pipefail

: "${WASI_SDK_PATH:?set it to the directory of a WASI SDK 34}"
cd "$(dirname "${BASH_SOURCE[0]}")/.."

target=wasm32-unknown-unknown
site=target/web
lib="$WASI_SDK_PATH/share/wasi-sysroot/lib/wasm32-wasip1"

# Lua is C code: it is compiled with the WASI SDK and linked with its libc.
export CC_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/clang"
export AR_wasm32_unknown_unknown="$WASI_SDK_PATH/bin/llvm-ar"
export CFLAGS_wasm32_unknown_unknown="--target=wasm32-wasip1"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Lnative=$lib -lstatic=wasi-emulated-process-clocks -lstatic=c"
cargo build --release --locked --target "$target" --bin luabots

# gl.js must be the one of the miniquad version that the game is built with.
miniquad=$(cargo metadata --format-version 1 --locked --filter-platform "$target" | node -e '
  const { packages } = JSON.parse(require("fs").readFileSync(0));
  console.log(require("path").dirname(packages.find(({ name }) => name === "miniquad").manifest_path));
')

rm -rf "$site"
mkdir -p "$site"
cp web/index.html web/wasi.js web/game.js "$miniquad/js/gl.js" \
  "${CARGO_TARGET_DIR:-target}/$target/release/luabots.wasm" "$site"
echo "wrote $site"
