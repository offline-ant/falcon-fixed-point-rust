#!/usr/bin/env bash
# Function stack frames and scrub stores in the import-free wasm32 module
# built by scripts/matrix.sh (public test harness). Observation of one
# build, not a stack high-water bound or an erasure guarantee.
set -euo pipefail
cd "$(dirname "$0")/.."
wasm=${1:-target/corrected/kat.wasm}
wasm-objdump -d "$wasm" | python3 -c '
import re, sys
funcs = re.split(r"\n(?=[0-9a-f]+ func\[)", sys.stdin.read())
rows = []
for f in funcs:
    m = re.match(r"[0-9a-f]+ func\[\d+\] <([^>]*)>:", f)
    if not m:
        continue
    fm = re.search(r"global\.get 0 <__stack_pointer>\n[^\n]*i32\.const (\d+)\n[^\n]*i32\.sub", f)
    name = re.sub(r"\.llvm\.\d+$", "", m.group(1))
    name = re.sub(r"^_RN\w*?12falcon_fx512", "", name)
    calls = re.findall(r"call \d+ <([^>]*)>", f)
    rows.append((int(fm.group(1)) if fm else 0, name, len(re.findall("memory.fill", f)),
                 sum("wipe" in c for c in calls), sum("panick" in c for c in calls)))
print("frame bytes | memory.fill | calls to wipe | panic call sites | function (mangled tail)")
for fr, name, fills, wipes, panics in sorted(rows, reverse=True):
    if fr >= 200 or "wipe" in name or wipes:
        print("%11d | %11d | %13d | %16d | %s" % (fr, fills, wipes, panics, name))
print("functions:", len(rows), " total panic call sites:", sum(r[4] for r in rows))
'
echo "imports: $(wasm-objdump -x "$wasm" | grep -c '^ - func\[.*<- ' || true)"
