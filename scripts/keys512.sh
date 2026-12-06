#!/usr/bin/env bash
# Research-only enlarged keygen corpus, after scripts/oracle.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(realpath "${1:-target/corrected}"); export PUBLIC_KEY_KAT=$out/keys512.kat
timeout 55 "$out/oracle" --keys512 > "$PUBLIC_KEY_KAT"
sha256sum "$PUBLIC_KEY_KAT"
export CARGO_TARGET_DIR=$out/rust
host=$(rustc -vV | sed -n 's/^host: //p')
cargo build --frozen --release --lib --target "$host"
rustc --edition 2021 tests/tools/keys512.rs -C opt-level=3 -C overflow-checks=yes \
  --extern "falcon_fx512=$CARGO_TARGET_DIR/$host/release/libfalcon_fx512.rlib" -o "$out/keycheck"
timeout 55 "$out/keycheck"
