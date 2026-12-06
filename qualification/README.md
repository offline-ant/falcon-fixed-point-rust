# Merged Falcon on the PC and physical XIAO ESP32-S3 (2026-12-06)

**Functional and resource gate passed; timing-security gate remains open.**
Library `79a3485c90e2c44b79e3cb6cad0027ecd120368d` merges `fd4ecab` and
`7c7247f`. No change to the latter's Cargo features, dependencies, public
interface or scratch layout. One logical sampler reader over the caller's
`H` spans both walks; it does not resume the physical XOF at its lookahead
cursor. The reader clears its own window, each backend its state, and the
scratch guard its entire allocation. The reference permutation works in place.
This tested the library, not Lace's hash adapter, Q composite or service.

[Division follow-up](division.md): new 32-bit column arithmetic and linked
S3 software review. The board measurements below still describe the merged
checkpoint, not that follow-up image.

## Byte gates

- Corrected C `98087010` and Rust: 24 complete keypairs × 3 messages × 2
  draws on x86-64, import-free WASM/Node, aarch64 Linux/musl under QEMU,
  and the physical S3. All 144 signatures, context/retry edges and verifier
  checks passed. Native public transcript SHA-256
  `ab5cb3824381ce63eded3c9ddc43ccf6995578bab3907ac16ac3266a95eb92ce`;
  historical fn-dsa 0.4.0 accepted it and rejected wrong contexts/messages.
  The PC also ran the full matrix with an external `Shake256` type, alloc-only
  consumer and split squeezes. Its hash is the separately linked reference,
  not an independent permutation oracle.
- 512 complete corrected keypairs matched natively with overflow checking.
  Fixed-point history (24,576 leaf draws) matched C, SHA-256
  `6d76c8dee6cd766db6b22ab320c85c502dc5401c98484bef7c5921369848149d`.
  Existing Python bounds, both Lean files, replay and key certificates passed.
- Native release tests: default 33; alloc 35 (including refusal, unwind and
  scrub); no defaults 27; alloc only 28; audit 29; overflow checks 33. All
  passed. The measured WASM explicit stack-pointer decrement, including the
  full matrix harness, was 37,632 B (not a VM or worst-case stack budget).

## Two-platform measurements

`fixture.rs` runs two passes of the same public master00 and corrected-master02
records. It checks generated keypairs and each signature against the C bytes.
Times below divide aggregate wall time by calls (4 keygens, 24 signs, 24
verifies); they include fixture checks and, for keygen/sign, allocation at the
final address and both wipes. These aren't cycle counts or latency percentiles.
Stack and heap are **bytes**, not KiB.

| Operation | Ryzen mean ms | S3 mean ms | Ryzen stack / heap | S3 stack / internal heap / PSRAM |
|---|---:|---:|---:|---:|
| Keygen | 5.979 | 1,027.58 | 8,944 / 24,584 | 4,504 / 0 / 24,580 |
| Sign | 1.283 | 594.87 | 8,416 / 33,016 | 4,584 / 0 / 33,796 |
| Verify | 0.034 | 4.24 | 9,616 / 0 | 6,040 / 0 / 0 |

- **PC:** Ryzen 9 5950X, Linux 6.18.66_1, x86_64-unknown-linux-gnu,
  rustc 1.100.0 `0ef1bc386`, LLVM 23.1.5. Timed threads request 32 KiB.
  Separate resource runs use esp-pq's painted 8 MiB pthread stack (empty:
  6,376 B; table not baseline-subtracted) and wrapped allocator usable sizes.
  PC ELF 4,771,744 B, `size` text/data/bss 565,481/23,376/3,096. A separate
  reuse-scratch throughput run took 180.73–181.07 ms per 144 checked public
  signatures (five warm whole-corpus passes, frequency not locked).
- **Board:** USB-JTAG D913B0, revision v0.2, 240 MHz, 8 MiB DIO flash at
  80 MHz, 32 KiB I-cache, 8 MiB octal PSRAM at 40 MHz (boot memory test OK).
  Rust `esp` 1.100.0-nightly `860c29730`, opt-level 3, ESP-IDF 5.5.2
  `30aaf645`, Xtensa GCC 14.2.0 `esp-14.2.0_20251107`, little endian,
  `-s32c1i` target feature as in the pinned SDK (rustc warns it is unstable).
  Fresh 32 KiB internal threads; stack = requested bytes minus remaining
  FreeRTOS fill watermark. Heap = free at monitor start minus sum of region
  minima, not lifetime allocation or necessarily simultaneous. The actual
  boxed layouts are 24,576/33,004 B on both platforms. Allocations >1 KiB
  prefer PSRAM. Separate 80 KiB internal thread for the full standalone
  stack-wrapper matrix, not included in the table. Watchpoint enabled.
- [Serial record](../evidence/merged-s3.txt): `FALCON_FULL_MATCH`, `I|exit|ok`,
  then return from `app_main` at boot time 131.020 s. Only the identified development board was
  flashed, using its own build's bootloader/partition table/app. No network,
  radio, SD or Lace exercise. No key material logged. App image **798,960 B**
  including the test corpus, wrappers, std and IDF; `.flash.text` 396,720 B,
  `.flash.rodata` 334,160 B, `.dram0.bss` 2,336 B. Not marginal Falcon flash.

## Linked-artifact review

PC fixture ELF SHA-256 `e43d1f1c319d794c51ba279f0fa0e2cc93c1e48f4afb851a1f4014e0bc0e8017`.
S3 fixture ELF `18c7175dd8ef9e183fa188b46653b9574d2f0e58ec8652014e3a25b384c82bfc`
(boot printed its prefix); app.bin `11bf80bde382d6d62f89678c8251105f256ce761bece810adcc6b79d94bb4eb6`.
IDs describe these links; paths, build times, flags and toolchains can change them.

- On Xtensa, `Rx::div_spec` (`420057f0`) includes limb products, shifts and
  **branches on arithmetic carries**. For example `420059f8` branches on an
  unsigned comparison of a sum to one addend. These are not just public
  loop indices. The fixed Newton iteration count does not make the machine
  path fixed. In-place Keccak still has a 544-byte frame (`420160e8`);
  source layout is not a spill guarantee. Both scratch guard drops
  (`4200aa98`, `4200aab8`) have a `memw`/byte-zero-store loop up to the
  respective size. `nm` found no `esp_wifi_init`, `esp_bt_controller_init`,
  `esp_netif_init`, `tcpip_init`, `lwip_init` or `sdmmc_card_init` symbol.
- In the PC fixture `Rx::div_spec` (`42470`) uses BSR, variable shifts and
  widened multiply/carry operations. The signing guard drop (`3ad70`) stores
  four zero bytes per iteration to the 33,004-byte limit. In the separate
  WASM matrix link the reciprocal reductions remain; `div_spec` has no
  wide-shift helper but still calls `__multi3`. These are spot checks, not
  evidence of erasure of compiler copies or operand-independent latency.

**Do not deploy.** [ISOCHRONOUS](../ISOCHRONOUS.md) models work and replay on
ideal streams, not these branches, cache-line crossings at the private window
cursor, compiler helpers, memory placement, interrupts or previous machine
state. Keygen and inner rejection have no hard deadline. Neither aggregate
throughput nor byte matches validate a concrete timing simulator. The
numerical/refinement argument, filtered key law and deterministic SHAKE
assumptions still need independent review. There is no physical arm64,
worst-case stack, power/EM, fault or production integration qualification.

## Reproduce (existing tools on this PC)

From the worktree root; public fixtures only. The C checkout is read-only.

```sh
C=/home/devops/Projects/falcon/c; out=target/corrected
export FALCON_KAT=$PWD/$out/full.kat
timeout 60 scripts/oracle.sh "$C" "$out"
scripts/matrix.sh "$out"                     # 55 s per runner
RUSTFLAGS='-C overflow-checks=yes' scripts/keys512.sh "$out"
timeout 60 scripts/history.sh "$C"
proofs/run.sh
scripts/timing-review.sh "$out"; scripts/wasm-watermark.sh "$out/kat.wasm"
qualification/run-pc.sh
rustc --edition 2021 tests/tools/sign_cost.rs \
  -C opt-level=3 -C panic=abort --extern falcon_fx512=target/pc-fixture/rust/release/libfalcon_fx512.rlib -o "$out/cost"
timeout 55 "$out/cost"
```

In addition to the Cargo suites in the main README, use `timeout 55 cargo test
--frozen --release --no-default-features` with and without `--features alloc`.
The following builds only in a standalone directory, offline. It reuses the
pinned Rust SDK configuration/lock and esp-pq's board defaults. No crate is
added to the Falcon library.

```sh
D=$(mktemp -d /tmp/falcon-board.XXXXXX)
timeout 600 qualification/build-s3.sh "$D"
TC=/home/devops/Projects/sn-hardware/prework/emulator
source "$TC/env.sh"
elf=$D/target/xtensa-esp32s3-espidf/release/falcon-fixture
xtensa-esp32s3-elf-objdump -dC "$elf" > "$D/linked.S"
xtensa-esp32s3-elf-size -A "$elf"
objdump -dC target/pc-fixture/fixture > target/pc-fixture/linked.S
```

**Physical, destructive, long run; only with owner authorization.** Check
`hc ls`, `/dev/serial/by-id/` and `fuser -v "$port"` immediately before
flashing. Stop if missing, busy or claimed. Do not select by ACM number.
The existing esp-pq runner accepts an absolute image directory. It flashes
only offsets 0, 0x8000, 0x10000 and waits for the success marker. Firmware
runs once per reset; the test does not restore an unrelated image.

```sh
port=/dev/serial/by-id/usb-Espressif_USB_JTAG_serial_debug_unit_B8:1F:3F:D9:13:B0-if00
# Only after checking ownership by hc and fuser:
test -c "$port" && ! fuser "$port" && \
  timeout 360 python /home/devops/Projects/esp-pq/esp/run.py "$D" "$port" "$D/board.log" 300
grep -Fx 'FALCON_FULL_MATCH keys=24 signatures=144' "$D/board.log"
```
