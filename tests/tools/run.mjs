import { readFileSync } from 'node:fs';
const mod = new WebAssembly.Module(readFileSync(process.argv[2]));
const imports = WebAssembly.Module.imports(mod);
if (imports.length) throw Error(`imports in test module: ${JSON.stringify(imports)}`);
const { check_key } = new WebAssembly.Instance(mod, {}).exports;
for (let key = 0; key < 24; key++) {
    const stage = check_key(key);
    if (stage !== 0) throw Error(`key ${key}, failure code ${stage}`);
}
console.log('wasm32-unknown-unknown: zero imports, all 24 full keypairs and 144 signatures match');
