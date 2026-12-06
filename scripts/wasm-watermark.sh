#!/usr/bin/env bash
# Instrument a COPY of the matrix module, after compilation. Observe only
# its explicit LLVM linear-memory stack, not the VM's locals or call stack.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/watermark; mkdir -p "$out"
timeout 15 wasm2wat --generate-names "${1:-target/corrected/kat.wasm}" -o "$out/input.wat"
python3 - "$out" <<'PY'
import re,sys
from pathlib import Path
p=Path(sys.argv[1]); s=(p/'input.wat').read_text()
g=re.search(r'^  \(global \$__stack_pointer \(mut i32\) \(i32.const (\d+)\)\)$',s,re.M)
assert g and int(g[1])==1048576
s=s[:g.end()]+'''\n  (global $low (export "low") (mut i32) (i32.const 1048576))'''+s[g.end():]
at='global.set $__stack_pointer'
assert s.count(at)>0
# Preserve operand stack exactly, including values below the pointer.
s=s.replace(at,at+'''
    global.get $__stack_pointer
    global.get $low
    i32.lt_u
    if
      global.get $__stack_pointer
      global.set $low
    end''')
(p/'meter.wat').write_text(s)
PY
timeout 15 wat2wasm "$out/meter.wat" -o "$out/meter.wasm"
timeout 55 node --input-type=module - "$out/meter.wasm" <<'JS'
import {readFileSync} from 'node:fs';
const m=new WebAssembly.Module(readFileSync(process.argv[2]));
if(WebAssembly.Module.imports(m).length) throw Error('unexpected imports');
const {low,check_key}=new WebAssembly.Instance(m).exports;
for(let i=0;i<24;i++) if(check_key(i)!==0) throw Error('differential mismatch');
console.log('instrumented KAT: 24/24 records; maximum observed explicit SP decrement (including harness):',1048576-low.value,'bytes');
JS
