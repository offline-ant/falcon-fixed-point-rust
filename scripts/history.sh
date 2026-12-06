#!/usr/bin/env bash
# Research-only. Native LE host; deliberately no instrumentation in library.
set -euo pipefail
cd "$(dirname "$0")/.."
src=$(realpath "${1:-../c}"); out=$PWD/target/history; mkdir -p "$out/build"
cp -r src "$out/"; cp tests/tools/history.rs "$out/src/main.rs"
cd "$out"
# Inject exactly two recording calls in the isolated copy. If the code moves,
# require review rather than silently testing a different observation point.
python3 - <<'PY'
from pathlib import Path
for f,at,record in [('core_sign.rs','    mq::mqpoly_ext_to_int(L, c);','    crate::challenge(&c[..]);'),
                    ('sampler.rs','            self.dz[k] = z as i16;','            crate::observe(t,isigma,z);')]:
    p=Path('src')/f; s=p.read_text(); assert s.count(at)==1; p.write_text(s.replace(at,record+'\n'+at))
PY
files=("$src"/{codec,codec_mrm,mq,sha3,sysrng,util,util_mrm}.c
       "$src"/kgen*.c "$src"/sign*.c "$src"/vrfy*.c)
clang -O2 -fno-strict-aliasing -I"$src" -DFNDSA_STATS=1 -DFNDSA_RNG_GETENTROPY=0 \
      -DFNDSA_RNG_URANDOM=0 -DFNDSA_RNG_WIN32=0 "${files[@]}" "$src/qual/trace.c" \
      -Wl,--wrap=fndsa_rx_div_spec,--wrap=fndsa_rx_sqrt_spec -o coracle
# The probe also enables the Q32.64 range audit (panics on any overflow).
rustc -A dead_code -A unexpected_cfgs --edition 2021 -O -C overflow-checks=yes \
      --cfg 'feature="standalone"' --cfg 'feature="audit"' src/main.rs -o rtrace
timeout 55 ./coracle > c.bin
timeout 55 ./rtrace > rust.bin
cmp c.bin rust.bin
sha256sum c.bin rust.bin
printf '%s\n' '24 public sk/challenge/center/inverse-sigma/sample histories match (1024 samples/signature)'
