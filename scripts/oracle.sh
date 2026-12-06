#!/usr/bin/env bash
# Never writes in the reference implementation. In particular do not `make`
# a changed object file over the C workstream's own qualification builds.
set -euo pipefail
cd "$(dirname "$0")/.."
D=/home/devops/Projects/esp-pq/build/falcon-qualification
PIN=$D/c-fn-dsa-fx32.64-10e9c031bce4705965305bb7e5923f8cd8e286e5
src=$(realpath "${1:-../c}")
out=${2:-target/corrected}
mkdir -p "$out"
sources=("$src"/{codec,codec_mrm,mq,sha3,sysrng,util,util_mrm}.c
         "$src"/kgen*.c "$src"/sign*.c "$src"/vrfy*.c)
"${CC:-clang}" -O2 -fno-strict-aliasing -I"$src" -DFNDSA_RNG_GETENTROPY=0 -DFNDSA_RNG_URANDOM=0 \
   -DFNDSA_RNG_WIN32=0 "${sources[@]}" tests/tools/oracle.c -o "$out/oracle"
timeout 55 "$out/oracle" > "$out/full.tmp"
[[ $(wc -c < "$out/full.tmp") -eq $((24*6702)) ]]
mv "$out/full.tmp" "$out/full.kat"
timeout 55 "$out/oracle" --edges > "$out/edges.kat"
python3 - "$out" <<'PY'
import hashlib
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

# Independent nonce check for the max-context retry KAT, using stdlib SHAKE.
H = lambda x, n: hashlib.shake_256(x).digest(n)
sk, pk = f[32:1377], f[1377:2274]
edges = (p/'edges.kat').read_bytes()
assert len(edges) == 2*666
ctx = bytes(range(255)); msg = bytes((3*i+1)%256 for i in range(137))
draw = (654).to_bytes(4, 'little') + bytes((17*i+1)%256 for i in range(4,40))
mu = H(H(pk,64) + b'\0\xff' + ctx + msg,64)
h = H(b'20261006' + H(sk[1:769],40) + mu + draw,40)
# Only assert this master-specific retry when the reference is the checked
# fixture (alternative future C keygens might select a different master00).
if sk == Path('tests/vectors/master00.kat').read_bytes()[32:1377]:
    assert edges[667:707] == H(h+b'\1',40) != H(h+b'\0',40)

PY
(cd "$out" && sha256sum full.kat public.bin)
if [[ "$src" == "$PIN" ]]; then
   (cd "$out" && sha256sum -c - <<'SUM'
f039ab7e87ea3301f280a6168da796fb8aed96c7f402d8f35f2e7606fcbbbcc9  public.bin
SUM
   )
fi

if [[ -f "$src/qual/roots.py" && -f "$src/vectors/bounded.bin" ]]; then
   # Check the Rust constants really are the certified quarter wave. No
   # float or trigonometric library is involved in deriving the intervals.
   python3 "$src/qual/roots.py" | python3 -c '
import sys,re,pathlib
s = pathlib.Path("src/certificate.rs").read_text().split("const COS: [i32; 257] = [")[1].split("];")[0]
v = lambda t: list(map(int,re.findall(r"-?\d+",t)))
assert v(s) == v(sys.stdin.read()) and len(v(s)) == 257'
   (cd "$out" && sha256sum -c - <<'SUM'
ab5cb3824381ce63eded3c9ddc43ccf6995578bab3907ac16ac3266a95eb92ce  public.bin
d5857db09cec3fc8cfbb1dc3f6ede8ef69383227affdf33cb7f0d0f0430ed946  full.kat
SUM
   )
fi
