# Fixed-point Falcon-512 in Rust

`falcon-fx512` is a portable, low-memory implementation of Falcon-512 based on
[Thomas Pornin's fixed-point dynamic-tree signer](https://github.com/pornin/c-fn-dsa-fx32.64/tree/10e9c031bce4705965305bb7e5923f8cd8e286e5).
It provides key generation, signing and verification with integer arithmetic, including on
machines without hardware floating point.

- `no_std`, no Cargo dependencies or FFI; heap allocation is optional.
- Reproducible keys and signatures from caller-supplied seeds and draws.
- Caller-owned scratch: 24 KiB for key generation, about 32 KiB for signing.
- Padded Falcon-512 format: 897-byte public keys and 666-byte signatures.
- A conservative integer key-admission test and [numerical error bounds](ASSURANCE.md) for the admitted-key arithmetic model.

The implementation targets native, embedded and WebAssembly environments. It has been checked
against the C signer and exercised on an ESP32-S3. See the [qualification results](qualification/README.md)
and [test matrix](tests/README.md).

It implements the [C512-Q8-v1 research profile](https://github.com/offline-ant/falcon-fixed-point-c/blob/945fa08dc67e7d153abb52adb6b902de62193cf4/CONTRACT.md).
**Research implementation:** functional and numerical assurance work is available for review;
production timing-security qualification and FIPS 206 conformance are not established.

## Interface and deterministic contract

```rust,ignore
keygen(seed: &[u8], sk: &mut [u8; 1345], pk: &mut [u8; 897]);
sign(sk: &[u8; 1345], ctx: &[u8], msg: &[u8], draw: &[u8], out: &mut [u8; 666]) -> bool;
verify(pk: &[u8; 897], ctx: &[u8], msg: &[u8], sig: &[u8; 666]) -> bool;
```

- **Keygen** takes the seed as supplied. After the ordinary NTRU solve it checks the integer Q8
  certificate. The test consumes no randomness. On rejection keygen resumes at `f` on the same stream. The pre-filter milestone `upstream-exact` is a Git tag, not a signing mode.
- **Sign** accepts canonical keys and contexts of at most 255 bytes. It reconstructs `G`, checks the
  NTRU relation and embedded public-key digest, and requires the certificate before sampling. C
  assumes a trusted generated key. Signing keeps the `20261006` domain, 40-byte hedged seed and
  counters 0–26. Each attempt takes a 40-byte nonce and then samples from that same stream; the
  challenge has a separate XOF. The first accepted candidate wins.
- **Refusal.** `sign` returns false and leaves `out` untouched (it can still contain an old signature).
  `try_sign` distinguishes
  `SignError::{Context, Key, Range, Rejected}`. A key-only range fault ends the call; a leaf-center
  fault rejects the attempt. These [off-domain guards](NUMERICS.md#guard-transitions) are not C
  policy. Neither the challenge nor the inner Gaussian loop has a deterministic work bound; keygen is
  also unbounded.
- **Verify** checks the wire signature, not key provenance. Old valid signatures remain verifiable.
  There is no external-mu interface, fallback signer or default draw. Use public test inputs only;
  this API does not enforce seed entropy or private draw derivation. Do not share live keys and draws
  across implementations.

## Backends and storage

Default `standalone` supplies the stack wrappers above and `ReferenceShake256`. With or without it,
`keygen_with::<H>` and `try_sign_with::<H>` take caller-owned `&mut KeygenScratch` and
`&mut SignScratch` first. `verify_with::<H>` needs no scratch argument or Falcon heap.
[`Shake256`](src/shake.rs) requires independent streams, unframed absorb, finalization on first
squeeze, contiguous subsequent squeezes and backend cleanup on drop. Disable default features to omit
the reference permutation from a library build.

Both scratch types have `const fn new()`; `alloc` adds `try_boxed()` for one fallible zeroed
allocation at the final address. The [wipe guard](src/wipe.rs) volatile-zeros the whole scratch
including padding on return, refusal and unwind; `Drop` wipes it again. Unsafe library code is
confined to this erasure and scratch allocation module. Wiping does not cover caller buffers, compiler
copies, registers or spills. Stack exhaustion, abort or trap can bypass cleanup.

## Where to start

Run `cargo test --frozen --release` for the local public tests. For a particular question:

| Question | Read |
|---|---|
| What came from C and what came from Rust? | [Source provenance](src/keygen/PROVENANCE.md) and [contribution note for maintainers](UPSTREAM-CONTRIBUTION.md) |
| Which bytes matched, and how do I reproduce it? | [Public fixtures, matrix and commands](tests/README.md) |
| How accurate is the rounded sampler? | [Single-leaf law and per-key analysis](NUMERICS.md); [all-key energy bound and output comparison](ASSURANCE.md); [proof tools](proofs/README.md) |
| What does the work model count? | [Joint work/output comparison and replay assumptions](ISOCHRONOUS.md); [why a finite schedule would change the profile](SIGNING-TIMING.md) |
| What did the machines actually do? | [Source and linked-code review](TIMING.md), [physical fixture measurements](qualification/README.md) and [fixed-point arithmetic portability](qualification/division.md) |

[Unlicense](LICENSE). AI agents prepared the implementation, tests and analyses; see
[attribution](UPSTREAM-CONTRIBUTION.md#attribution). No independent human security review is implied.
