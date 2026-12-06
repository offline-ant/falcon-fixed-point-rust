# Reproducing the public byte comparisons

The [C test executable](tools/oracle.c) follows esp-pq's `qualification/falcon_transcript.c` input
schedule. It runs separately; Rust does not load it. Never use these seeds, keys or draw derivations
for real signatures.

## Run the corrected matrix

From the Rust root, set `C` to the absolute path of the
[corrected C tree](https://github.com/offline-ant/falcon-fixed-point-c/tree/945fa08dc67e7d153abb52adb6b902de62193cf4)
(same tree as qualification revision `98087010`). Use existing tools and Cargo cache:

```sh
out=target/corrected
scripts/oracle.sh "$C" "$out"
export FALCON_KAT=$PWD/$out/full.kat
cargo test --frozen --release
cargo test --frozen --release --features alloc
cargo test --frozen --release --no-default-features
cargo test --frozen --release --no-default-features --features alloc
cargo test --frozen --release --features audit
RUSTFLAGS='-C overflow-checks=yes' cargo test --frozen --release
scripts/matrix.sh "$out"                     # or add native, wasm or arm64
RUSTFLAGS='-C overflow-checks=yes' scripts/keys512.sh "$out"
scripts/history.sh "$C"
proofs/run.sh                                # check log for skipped steps
```

`oracle.sh` writes under `target/`, not in C. The matrix needs clang, Python 3, Rust targets, Node,
aarch64-linux-musl-gcc and qemu-aarch64; its native lane expects the separate cached esp-pq
historical-verifier harness at the path in [the script](../scripts/matrix.sh). The WASM cdylib has no
host imports. `audit` enables panicking range checks for tests; it is not a signing configuration. See
the [proof guide](../proofs/README.md) and
[platform fixture instructions](../qualification/README.md#reproduce).

## Milestones

Each matrix compares all encoded bytes of 24 keypairs and 144 signatures (three messages, two draws
each). The fn-dsa 0.4.0 verifier reads the Rust-generated public transcript, accepts all signatures
and rejects wrong contexts/messages. All three matrix targets passed at the checkpoints below.

| Rust / C checkpoint | 165,096-byte public transcript SHA-256 | Full fixture SHA-256 |
|---|---|---|
| [`upstream-exact` (`9a69e41`) / pristine `10e9c031`](../evidence/upstream-matrix.txt) | `f039ab7e87ea3301f280a6168da796fb8aed96c7f402d8f35f2e7606fcbbbcc9` | `0e2584a4126510556b56fb3add7386a83976f0ac56ea1e0ade142992051714e4` |
| [Q8 (`afc1b01`) / `4455f97`](../evidence/final-matrix.txt) | `ab5cb3824381ce63eded3c9ddc43ccf6995578bab3907ac16ac3266a95eb92ce` | `d5857db09cec3fc8cfbb1dc3f6ede8ef69383227affdf33cb7f0d0f0430ed946` |

Use both code **and scripts** at `upstream-exact` for the pristine run: `scripts/oracle.sh` then
`scripts/matrix.sh target/oracle`. At that tag `src/keygen/testdata/check.sh` checks the 53,808
concatenated sk||pk bytes (SHA-256
`02ccc2605a60d439d5373469bcae2353cc51c9c2dea5e893071b6bb6dad580ea`). Filtered C `189b11fc` already
produced the second row: masters 2, 17 and 21 changed keys. The old master02 signature still verifies;
the old secret key fails import.

At [`48049f6` / corrected C `98087010`](../evidence/division.txt) the corrected digests still match.
Host rustc `0ef1bc386` / LLVM 23.1.5 passed 34 default, 36 alloc, 28 no-default, 29 alloc-only, 30
audit and 34 overflow-check tests. Optional all-feature Clippy with `-D warnings` was **not clean**:
161 diagnostics on base and patch, none in `rx.rs`. The matrix and verifier check bytes on these
inputs, not timing or the sampling law.

## What the fixtures contain

- **`full.kat`:** one 6702-byte row per repeated-byte master `[i;32]`, `i=0..23`. A row is
  `kg[32] || sk[1345] || pk[897]`, then three groups of
  `msg[64] || draw[40] || sig[666] || alt_draw[40] || alt_sig[666]`. [Committed vectors](vectors/)
  include the common master00 row and both versions of master02.
- **Edges:** two master00 signatures cover empty context/message and a 255-byte context with a
  137-byte message. Draw 654 yields the nonce for counter 1; `oracle.sh` checks it independently with
  `hashlib`. The tests reject a 256-byte context and check scratch reuse after the retry. This is one
  actual retry, not all retry histories.
- **`keys512.kat`:** all complete keypairs for LE256 masters 0..511 match natively with overflow
  checking. This is not the repeated-byte master schedule.
- **`target/history/{c,rust}.bin`:** 24 final-attempt records on a little-endian host (seed
  `i||00^31`, ctx `ref`, msg `stats`, draw=seed). Each contains sk, 512 LE16 challenges, 1024 centers
  and 1024 inverse widths (signed LE Q32.64, 12 bytes each), then 1024 signed LE32 samples.
  `history.sh` instruments only a temporary Rust source copy. All 24,576 leaf observations matched,
  SHA-256 `6d76c8dee6cd766db6b22ab320c85c502dc5401c98484bef7c5921369848149d`. The separate interval
  replay **takes the sampled integers as inputs** and recomputes centers and widths.
