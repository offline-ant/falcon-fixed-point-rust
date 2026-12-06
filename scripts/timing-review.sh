#!/usr/bin/env bash
# Inspect the final, uninstrumented matrix links. Keep full listings for review.
# The checks below detect particular codegen regressions, NOT constant time.
set -euo pipefail
cd "$(dirname "$0")/.."
cd "${1:-target/corrected}"
mkdir -p listings
sha256sum native arm64 kat.wasm
objdump -dC native > listings/x86.txt
aarch64-linux-gnu-objdump -dC arm64 > listings/arm64.txt
wasm-objdump -d kat.wasm > listings/wasm.txt
python3 - <<'PY'
from pathlib import Path
import re
funcs = re.split(r"\n(?=[0-9a-f]+ func\[)", Path("listings/wasm.txt").read_text())
def body(name):
    hits = [f for f in funcs if name in f.partition("\n")[0]]
    if len(hits) != 1:
        raise SystemExit(f"reinspect: cannot locate unique {name}")
    return hits[0]

challenge = body("9core_sign9challenge")
if "i32.rem_u" in challenge or "i64.const 349497" not in challenge:
    raise SystemExit("reinspect: challenge reduction changed or moved")
print("WASM: challenge uses reciprocal 349497 instead of i32.rem_u")
div = body("Rx8div_spec")
sign = body("9core_sign13try_sign_with")
if re.search(r"call [^\n]*<__(ashl|ashr|lshr)ti3>", div):
    raise SystemExit("reinspect: wide shift helper in division")
if "i32.rem_s" in sign or sign.count("i64.const 3817541593") != 3:
    raise SystemExit("reinspect: centered q' reduction changed or moved")
print("WASM: three reciprocal reduction sites; no i32.rem_s in try_sign_with")
print("WASM: no wide shift helper call in div_spec; __multi3 calls:", div.count("<__multi3>"))
print("WASM: Keccak process references __stack_pointer:", "__stack_pointer" in body("KeccakState7process"))
print("WASM: memory.fill instructions in SignScratch::wipe:", body("SignScratch4wipe").count("memory.fill"))
print("Review branches, loop operands, addresses and stores in listings/. See TIMING.md.")
PY
