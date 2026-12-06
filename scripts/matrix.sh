#!/usr/bin/env bash
# Invoke from repository root; the input directory is made by oracle.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(realpath "${1:-target/corrected}")
export FALCON_KAT=$out/full.kat FALCON_EDGE_KAT=$out/edges.kat
# Keep qualification artifacts separate from library development builds.
export CARGO_TARGET_DIR=$out/rust
cc=(rustc --edition=2021 tests/tools/matrix.rs -C opt-level=3 -C panic=abort)
build() {
    local t=$1; shift
    cargo build --offline --release --lib --target "$t"
    "${cc[@]}" --target "$t" --extern "falcon_fx512=$CARGO_TARGET_DIR/$t/release/libfalcon_fx512.rlib" "$@"
}
case ${2:-all} in native|wasm|arm64|all) ;; *) echo 'expected native|wasm|arm64|all' >&2; exit 2;; esac
if [[ ${2:-all} == all || ${2:-all} == native ]]; then
    build "$(rustc -vV | sed -n 's/^host: //p')" -o "$out/native"
    timeout 55 "$out/native" > "$out/rust-public.bin"
    cmp "$out/public.bin" "$out/rust-public.bin"
    sha256sum "$out/rust-public.bin"
    # Locked, already cached test-only verifier. Never linked into our crate.
    old=/home/devops/Projects/esp-pq/qualification/rust/Cargo.toml
    cargo build --manifest-path "$old" --frozen --release --target-dir "$out/old"
    timeout 55 "$out/old/release/falcon-qualification-vrfy" "$out/rust-public.bin"
fi
if [[ ${2:-all} == all || ${2:-all} == wasm ]]; then
    build wasm32-unknown-unknown --crate-type cdylib \
        -C link-arg=-zstack-size=1048576 -o "$out/kat.wasm"
    timeout 55 node tests/tools/run.mjs "$out/kat.wasm"
fi
if [[ ${2:-all} == all || ${2:-all} == arm64 ]]; then
    build aarch64-unknown-linux-musl -C linker=aarch64-linux-musl-gcc -o "$out/arm64"
    timeout 55 qemu-aarch64 "$out/arm64" > "$out/arm64-public.bin"
    cmp "$out/public.bin" "$out/arm64-public.bin"
    sha256sum "$out/arm64-public.bin"
fi
