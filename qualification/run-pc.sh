#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=$PWD/target/pc-fixture; mkdir -p "$out"
export CARGO_TARGET_DIR=$out/rust
cargo build --frozen --release --features alloc
# Reuse esp-pq's host fixture resource meter, not its schemes or RNG.
cc -O2 -ffunction-sections -DBENCH_CFLAGS='""' -Dmain=unused_bench_main -c \
   /home/devops/Projects/esp-pq/harness/platform_host.c -o "$out/meter.o"
rustc --edition 2021 qualification/fixture.rs -C opt-level=3 -C panic=abort \
    --extern "falcon_fx512=$CARGO_TARGET_DIR/release/libfalcon_fx512.rlib" \
    -C link-arg="$out/meter.o" \
    -C link-arg=-Wl,--wrap=malloc,--wrap=calloc,--wrap=realloc,--wrap=aligned_alloc,--wrap=posix_memalign,--wrap=free -o "$out/fixture"
timeout 55 "$out/fixture"
size "$out/fixture"
sha256sum "$out/fixture"
export FALCON_KAT=${FALCON_KAT:-$PWD/target/corrected/full.kat}
cargo build --target-dir "$out/consumer" --frozen --release --no-default-features --features alloc
rustc --edition 2021 qualification/injected.rs -C opt-level=3 -C panic=abort \
   --extern "standalone=$CARGO_TARGET_DIR/release/libfalcon_fx512.rlib" \
   --extern "consumer=$out/consumer/release/libfalcon_fx512.rlib" -o "$out/injected"
timeout 55 "$out/injected"
