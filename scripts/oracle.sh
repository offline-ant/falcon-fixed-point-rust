#!/usr/bin/env bash
# Never writes in the reference implementation. In particular do not `make`
# a changed object file over the C workstream's own qualification builds.
set -euo pipefail
cd "$(dirname "$0")/.."
D=/home/devops/Projects/esp-pq/build/falcon-qualification
PIN=$D/c-fn-dsa-fx32.64-10e9c031bce4705965305bb7e5923f8cd8e286e5
src=$(realpath "${1:-$PIN}")
out=${2:-target/oracle}
mkdir -p "$out"
sources=("$src"/{codec,codec_mrm,mq,sha3,sysrng,util,util_mrm}.c
         "$src"/kgen*.c "$src"/sign*.c "$src"/vrfy*.c)
"${CC:-clang}" -O2 -I"$src" -DFNDSA_RNG_GETENTROPY=0 -DFNDSA_RNG_URANDOM=0 \
   -DFNDSA_RNG_WIN32=0 "${sources[@]}" tests/tools/oracle.c -o "$out/oracle"
timeout 55 "$out/oracle" > "$out/full.tmp"
[[ $(wc -c < "$out/full.tmp") -eq $((24*6702)) ]]
mv "$out/full.tmp" "$out/full.kat"
python3 - "$out" <<'PY'
import sys
from pathlib import Path
p = Path(sys.argv[1]); f = (p/'full.kat').read_bytes(); t = bytearray()
for row in range(24):
    start = row*6702
    pk = f[start+1377:start+2274]
    j = start+2274
    for _ in range(3):
        t += pk + f[j:j+64]; j += 64
        for _ in range(2):
            t += f[j+40:j+706]; j += 706
    assert j == start+6702
(p/'public.bin').write_bytes(t)
PY
(cd "$out" && sha256sum full.kat public.bin)
if [[ "$src" == "$PIN" ]]; then
   (cd "$out" && sha256sum -c - <<'SUM'
f039ab7e87ea3301f280a6168da796fb8aed96c7f402d8f35f2e7606fcbbbcc9  public.bin
SUM
   )
fi
