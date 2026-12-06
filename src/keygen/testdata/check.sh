#!/bin/sh
# Research-only keygen differential. Uses test seeds only. Requires existing
# C oracle object files from `make test_fndsa` in pinned upstream checkout.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
PIN=${PIN:-/home/devops/Projects/esp-pq/build/falcon-qualification/c-fn-dsa-fx32.64-10e9c031bce4705965305bb7e5923f8cd8e286e5}
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
cp -r "$ROOT"/src/keygen "$ROOT"/src/keygen.rs "$ROOT"/src/shake.rs "$ROOT"/src/wire.rs "$D/"
cd "$D"
cat >oracle.c <<'END'
#include "fndsa.h"
#include <stdio.h>
int main(void) {
 unsigned char sk[1345], pk[897], s[32];
 while (fread(s,1,32,stdin)==32) {
  fndsa_keygen_seeded(9,s,32,sk,pk);
  if(fwrite(sk,1,1345,stdout)!=1345 || fwrite(pk,1,897,stdout)!=897) return 1;
 }
 return ferror(stdin)!=0;
}
END
cc -O2 -I"$PIN" -o oracle oracle.c "$PIN"/kgen*.o "$PIN"/mq.o "$PIN"/sha3.o "$PIN"/util.o "$PIN"/codec.o "$PIN"/sysrng.o
python3 - <<'PY'
import hashlib
p='lace-🖧/key/Q/falcon'.encode()
open('seeds','wb').write(b''.join(hashlib.shake_256(bytes([len(p)])+p+bytes([i])*32).digest(32) for i in range(24)))
PY
timeout 55 ./oracle <seeds >keys
echo '02ccc2605a60d439d5373469bcae2353cc51c9c2dea5e893071b6bb6dad580ea  keys' | sha256sum -c -
cat >check.rs <<'END'
#![allow(dead_code)]
#![cfg_attr(target_arch="wasm32", no_std)]
mod keygen; mod shake; mod wire;
#[cfg(target_arch="wasm32")]
#[panic_handler] fn panic(_: &core::panic::PanicInfo<'_>) -> ! { core::arch::wasm32::unreachable() }
#[no_mangle] pub extern "C" fn check() -> u32 {
 let seeds = include_bytes!("seeds"); let keys = include_bytes!("keys");
 for (i,s) in seeds.chunks_exact(32).enumerate() {
  let mut sk=[0;1345]; let mut pk=[0;897]; keygen::keygen(s,&mut sk,&mut pk);
  assert!(sk[..]==keys[i*2242..i*2242+1345], "sk {i}");
  assert!(pk[..]==keys[i*2242+1345..(i+1)*2242], "pk {i}");
 } 24
}
#[cfg(not(target_arch="wasm32"))] fn main() { assert_eq!(check(),24); }
END
r() { rustc -C opt-level=2 -C overflow-checks=yes --edition=2021 check.rs "$@"; }
r -o native
timeout 55 ./native
r -o arm --target aarch64-unknown-linux-gnu -C linker=aarch64-linux-gnu-gcc
timeout 55 qemu-aarch64 -L /usr/aarch64-linux-gnu ./arm
r -o check.wasm --crate-type cdylib --target wasm32-unknown-unknown
timeout 55 node -e 'const fs=require("fs"); WebAssembly.instantiate(fs.readFileSync("check.wasm"),{}).then(({instance:i})=>{ if(i.exports.check()!==24)process.exit(1) })'
echo 'Exact 24 public qualification sk||pk pairs: native, arm64/QEMU, wasm32/Node'
