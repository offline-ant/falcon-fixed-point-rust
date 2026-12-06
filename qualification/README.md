# PC and physical ESP32-S3 fixture, Rust `79a3485`

**This is the hardware run of 2026-12-06, not a run of the latest division code.** Library
`79a3485c90e2c44b79e3cb6cad0027ecd120368d` merged the scheduled sampler with injected SHAKE and
in-place scratch. One physical 240 MHz XIAO ESP32-S3 matched corrected C `98087010` on 24 keypairs,
144 signatures and separate context/retry cases. The [serial record](../evidence/merged-s3.txt)
contains `FALCON_FULL_MATCH`, `I|exit|ok` and return from `app_main` at boot time 131.020 s. The
[later S3 link](division.md) was inspected but **not flashed**. Neither fixture tests a Lace adapter,
composite or deployed service.

Host release suites at this **merged checkpoint** passed: default 33, alloc 35, no-default 27,
alloc-only 28, audit 29 and overflow-check 33. For later host results use the
[division-revision matrix](../tests/README.md#milestones).

## What the measurements include

[The fixture](fixture.rs) checks two passes of master00 and corrected-master02 against C. Times divide
aggregate wall time by calls (4 keygens, 24 signs, 24 verifies). They include fixture checks and, for
keygen/sign, allocation at the final address and both wipes. Stack and heap are **bytes**. These means
and watermarks are neither latency distributions nor worst-case budgets.

| Operation | Ryzen mean ms | S3 mean ms | Ryzen stack / heap | S3 stack / internal heap / PSRAM |
|---|---:|---:|---:|---:|
| Keygen | 5.979 | 1,027.58 | 8,944 / 24,584 | 4,504 / 0 / 24,580 |
| Sign | 1.283 | 594.87 | 8,416 / 33,016 | 4,584 / 0 / 33,796 |
| Verify | 0.034 | 4.24 | 9,616 / 0 | 6,040 / 0 / 0 |

**PC.** Ryzen 9 5950X, Linux 6.18.66_1, x86_64-unknown-linux-gnu, rustc 1.100.0 `0ef1bc386`, LLVM
23.1.5. Timed threads request 32 KiB. Resource runs use esp-pq's painted 8 MiB pthread stack (empty:
6,376 B; not subtracted) and wrapped allocator usable sizes. Separate reuse-scratch throughput:
180.73–181.07 ms per 144 checked signatures, five warm passes, frequency unlocked. The alloc-only
injected-backend matrix tested split squeezes via the **same reference permutation**, not an
independent hash oracle.

**Board.** Rev v0.2, 8 MiB DIO flash at 80 MHz, 32 KiB I-cache, 8 MiB octal PSRAM at 40 MHz. ESP rustc
1.100.0-nightly `860c29730`, opt-level 3, ESP-IDF 5.5.2 `30aaf645`, Xtensa GCC `esp-14.2.0_20251107`,
little endian, pinned SDK's unstable `-s32c1i` feature. Fresh 32 KiB internal threads; stack is
requested size minus remaining FreeRTOS fill watermark. Heap is free space at monitor start minus sum
of region minima, not necessarily simultaneous use. Allocations above 1 KiB prefer PSRAM; both
platforms' boxed layouts are 24,576 / 33,004 B. A separate 80 KiB internal thread ran the full
standalone stack-wrapper matrix, outside the table. Watchpoint enabled; no network, radio or SD
exercise.

## Identify the measured links

| Artifact | SHA-256 | Size context |
|---|---|---|
| PC fixture ELF | `e43d1f1c319d794c51ba279f0fa0e2cc93c1e48f4afb851a1f4014e0bc0e8017` | 4,771,744 B; text/data/bss 565,481/23,376/3,096 |
| S3 fixture ELF | `18c7175dd8ef9e183fa188b46653b9574d2f0e58ec8652014e3a25b384c82bfc` | Boot log identifies prefix |
| S3 app.bin | `11bf80bde382d6d62f89678c8251105f256ce761bece810adcc6b79d94bb4eb6` | 798,960 B including corpus, harness, std and IDF; not marginal library flash |

In **this S3 link** division branched on arithmetic carries. In-place Keccak still had a 544-byte
frame; both scratch guard drops emitted `memw`/byte-zero loops. The PC division retained BSR, variable
shifts and wide products; the PC signing guard drop stored four zero bytes per iteration. The
corresponding WASM division still called `__multi3`; the matrix observed 37,632 B of explicit
stack-pointer decrement, including harness.

## Reproduce

For the measured library, use `0f0667d`: it adds the fixture scripts without changing `79a3485`
library code. For the later link, use `48049f6`. First [generate the C fixture](../tests/README.md#run-the-corrected-matrix). These scripts expect
the qualification environment (esp-pq host meter/SDK configuration, offline Cargo cache and Xtensa
toolchain); none is a library dependency.

```sh
export FALCON_KAT=$PWD/target/corrected/full.kat
qualification/run-pc.sh
rustc --edition 2021 tests/tools/sign_cost.rs -C opt-level=3 -C panic=abort \
  --extern falcon_fx512=target/pc-fixture/rust/release/libfalcon_fx512.rlib -o target/corrected/cost
timeout 55 target/corrected/cost
D=$(mktemp -d /tmp/falcon-board.XXXXXX)
qualification/build-s3.sh "$D"                # offline build only, empty directory
```

The [division record](../evidence/division.txt) gives the SDK environment and disassembly commands.
The
[historical run procedure](https://github.com/offline-ant/falcon-fixed-point-rust/blob/0f0667d35d6ad16cda175b7d0079808cad500f31/qualification/README.md)
includes the physical runner and success marker. Flashing is destructive, runs once per reset and does
not restore an unrelated image. It requires separate owner authorization and a fresh check of the
board's stable serial identity, ownership and availability. Building a fixture is not authorization to
run it.
