# Seeded fixed-point Falcon-512 in Rust

**Status: end-to-end implementation and both differential milestones pass;
checked sampler, range and per-key precision bounds are in
[NUMERICS.md](NUMERICS.md); independent all-key and composed bounds in
[ASSURANCE.md](ASSURANCE.md); not qualified for deployment.** This is an experimental, standalone
`no_std` library for the standard (dynamic-tree) 512 signer of
[c-fn-dsa-fx32.64](https://github.com/pornin/c-fn-dsa-fx32.64/tree/10e9c031bce4705965305bb7e5923f8cd8e286e5).
No FFI, system RNG, floating-point signer, SIMD dispatch or Cargo dependencies.
Heap allocation is optional. Only `src/wipe.rs` uses unsafe Rust, for volatile
erasure and direct scratch allocation.
Not a claim of FIPS 206 conformance.

This implementation and its qualification tests were prepared with AI assistance (OpenAI GPT-6.2 Astra), independently of the AI-assisted [C research fork](https://github.com/offline-ant/falcon-fixed-point-c). No human security review is implied.

## Interface and deterministic contract

```rust,ignore
keygen(seed: &[u8], sk: &mut [u8; 1345], pk: &mut [u8; 897]);
sign(sk: &[u8; 1345], ctx: &[u8], msg: &[u8], draw: &[u8], out: &mut [u8; 666]) -> bool;
verify(pk: &[u8; 897], ctx: &[u8], msg: &[u8], sig: &[u8; 666]) -> bool;
```

The default `standalone` feature provides these calls and `try_sign`, which
returns `SignError::{Context, Key, Range, Rejected}` on refusal. To share a
SHAKE256 implementation, disable default features and implement [`Shake256`](src/shake.rs):
`new()` starts an independent empty stream, `absorb` appends bytes, and
`squeeze` finalizes on first use and then reads successive bytes. The backend
wipes its state on drop. The reference permutation is compiled only for
`standalone` (as `ReferenceShake256`) or unit tests. Both paths use one signer.

For backend `H`, call `keygen_with::<H>(&mut scratch, seed, sk, pk)`,
`try_sign_with::<H>(&mut scratch, sk, ctx, msg, draw, out)` and
`verify_with::<H>(pk, ctx, msg, sig)`. `KeygenScratch` and `SignScratch`
have `const fn new()` for caller-owned storage. With `features = ["alloc"]`
each also has `try_boxed() -> Option<Box<Self>>`: one zeroed allocation at
its final address, no scratch-sized stack temporary; `None` means allocation
failed. Verification does not allocate.

Only raw messages, contexts of 0–255 **bytes** and canonical degree-512
encodings. SHAKE256 absorbs seed/draw bytes as supplied; there is no ambient
randomness, hardcoded draw, fallback signer or external-mu interface. Use
only public test keys here. In any proposed deployment the caller would
need high-entropy private keygen seeds and fresh private draws or a reviewed
private, domain-separated draw derivation. Do not share real keys and draws
between implementations on the strength of these tests.

The normative research profile is the C worker's
[`C512-Q8-v1`](https://github.com/offline-ant/falcon-fixed-point-c/blob/research/CONTRACT.md). The pre-filter milestone has its own Git
tag `upstream-exact`, **not** a selectable signing mode. At HEAD, keygen
runs the integer certificate after the ordinary NTRU solve. It consumes no
randomness. Failure resumes at `f` on the same SHAKE stream. The signer
reconstructs the small `G`, checks the NTRU equation and embedded `H(pk)`,
and recomputes the certificate before using a supplied key. It is stricter
on imported keys than C, which expects trusted keys. Passing those checks
is not proof of how a key was generated. Verification does **not** enforce
any key certificate. Old valid signatures remain verifiable.

Signing retains the `20261006` domain, 40-byte hedged seed, one-byte retry
counter, nonce and continuation of that same attempt's XOF for sampling;
challenge expansion uses a separate XOF. On invalid context/key, on a key-only range
guard, or after 27 rejected attempts, `sign` returns false and leaves the
output untouched. **Deviation under review:** the signer fails closed on
range guards where the pinned C would continue on wrapped or out-of-domain
values (a leaf center beyond the 16-bit sample range rejects that attempt;
a key-only guard ends the call). No guard trips on any differential input,
so all vectors are unchanged; see [NUMERICS.md](NUMERICS.md) section 3.5. The
outer cap is **not** a time bound for the inner Gaussian sampler. Keygen is
also a rejection loop with no deterministic worst-case iteration bound.

## What was compared

| Local Rust checkpoint | Separate C oracle | Result |
|---|---|---|
| `upstream-exact` (`9a69e41`) | Unmodified `10e9c031…` | Prior qualification transcript reproduced, SHA-256 `f039ab7e87ea3301f280a6168da796fb8aed96c7f402d8f35f2e7606fcbbbcc9` |
| `afc1b01` | Corrected degree-512 C (`4455f97`) | New transcript SHA-256 `ab5cb3824381ce63eded3c9ddc43ccf6995578bab3907ac16ac3266a95eb92ce`, identical to `../c/vectors/bounded.bin` |

Each gate compared **every encoded private/public key and signature byte**
for 24 masters × 3 messages × 2 draws on native x86-64, import-free
`wasm32-unknown-unknown` under Node and static aarch64 Linux under QEMU.
An independent cached fn-dsa 0.4.0 verifier accepted each set of 144 Rust
signatures and rejected wrong contexts/messages. The three masters whose
key mapping changes are 2, 17 and 21. Extra cases cover a real signing
retry, empty and maximum contexts, and malformed/noncanonical inputs.
On a separate 512-master native test, every complete corrected keypair
matched C, including with Rust overflow checks enabled.

Intermediate tests cover tie rounding, limb edges, reciprocal/division,
square root, FFT, LDL, split/merge, dynamic trees, Gaussian threshold
boundaries and lazy Bernoulli byte consumption. On the C workstream's 24
same-history reference fixtures, all 24,576 fixed-point centers, inverse
sigmas and sampled integers match (all 96 bits of each fixed-point value).
The probe exists only in an isolated test build. [Evidence](evidence/) and
[test format, tools and checksums](tests/README.md).

From this directory, using only existing tools/cache:

```sh
timeout 55 cargo test --frozen --release
timeout 55 cargo test --frozen --release --features alloc   # allocation refusal and full scrub
timeout 55 cargo test --frozen --release --features audit   # Q32.64 range audit
proofs/run.sh                                               # checked bounds
env RUSTFLAGS='-C overflow-checks=yes' timeout 55 cargo test --frozen --release
scripts/oracle.sh ../c target/corrected
scripts/matrix.sh target/corrected
RUSTFLAGS='-C overflow-checks=yes' scripts/keys512.sh target/corrected
scripts/history.sh ../c
```

The oracle, old verifier and public fixtures are test-only. For the unmodified
C milestone use the code **and scripts** at tag `upstream-exact` (see
[tests/README.md](tests/README.md)). No dependency resolution against the
network, board access or Lace changes are needed.

## Implementation and provenance

- [`src/keygen/`](src/keygen/PROVENANCE.md): scalar NTRU solver, its 32.32
  fixed-point transform, and mod-q ring code from Thomas Pornin's cached
  `fn-dsa-kgen`/`fn-dsa-comm` 0.4.0, adapted to local modules. `src/wire.rs`
  and the standalone Keccak permutation in `src/shake/reference.rs` derive from that same
  `fn-dsa-comm` revision. No historical signing crate is used in the
  implementation. Our outer keygen and last-coefficient parity retry follow
  pinned `kgen.c`/`kgen_gauss.c`.
- [`src/certificate.rs`](src/certificate.rs): native integer implementation
  of C512-Q8-v1, with Q24 quarter-wave constants generated from the C
  workstream's interval construction (`../c/qual/roots.py`). No floating
  point or host tool is used to decide acceptance at runtime.
- `src/{rx,xpoly,sampler,core_sign}.rs` and `src/xpoly/tables.rs`: Rust ports
  of `sign_inner.h`, `sign_rx.c`, `sign_xpoly.c`, `sign_sampler.c` and the
  standard branch of `sign_core.c`/`sign.c` in the pinned Pornin C. Only
  table entries needed for degree 512 and its subtrees are included. `Rx`
  stores three explicit `u32` limbs, not an aligned cast of a byte array.
  Widening and defined truncation implement the actual rounding (e.g.
  nearest, ties up, in `rx_mul`; floor in the FACCT high product). Division
  and square root keep the fixed Newton iterations, not exact real division
  or a library `sqrt`.
- Separate typed arrays replace C's overlapped byte scratch. The three
  fixed-point multiplications in the complex product, the order of the
  projected division and product, FFT split/merge and right-then-left
  sampler are significant. For exact **integer** operations only, the Rust
  signer uses bounded negacyclic convolution instead of a second NTT/CRT.
  The Gram coefficients have magnitude ≤ 16822 by Cauchy–Schwarz. The
  mixed terms fit the unique centered CRT lift (`2*512*31*127 < q*q'/2`).
  In the final product the two centered q' factors have magnitude ≤ 9216,
  giving an accumulator bound `512*(31+127)*9216 < 2^30`. Hence the integer
  replacement has no extra rounding. See `src/core_sign.rs`. This trades
  cycles and RAM for safe typed storage; it is not the C memory budget.

Pinned C, Rust 0.4.0 and this standalone port use the
[Unlicense](LICENSE). Legacy source revision and archive digests are in the
[keygen provenance](src/keygen/PROVENANCE.md). The C fork separately owns
the contract and records its changes. Public test vectors only; no external
publication or product integration.

## Qualification boundary

**Numerical.** [ASSURANCE.md](ASSURANCE.md) reviews the exact graph and the
five gates of [NUMERICS.md](NUMERICS.md). For every Q8-admitted key with
valid modular inputs, every challenge and finite-proposal history, the model's
center error l2 is <2^-26, RMS <2^-31; maximum relative inverse-sigma error
is <2^-43 (including the analytic parameter). The weighted residual argument
keeps the fixed center floor within ±25,780. These are hand proofs with
exact/interval inequality checks, **not** worst cases inferred from vectors
or mechanically verified Rust. The conditional probability transfer compares
adaptive transcripts including rejects with a specified exact oracle; it is
not a security level or permission to serve a number of signing queries.
Key distribution, deterministic-XOF assumptions and code refinement matter.
The Q8 rule is sufficient but conservative, not the paper's exact key law.

**Timing.** [TIMING.md](TIMING.md) documents the source hardening, reference
licenses, byte-equivalence gates and scoped review of emitted code. The
[signing follow-up](SIGNING-TIMING.md) gives the byte-cursor proof, updated
stack observation and the separate finite-schedule prototype decision.
[ISOCHRONOUS.md](ISOCHRONOUS.md) bounds the scaled acceptance mass and
gives a conditional joint work/output comparison for the compatible scheduled
reader, including deterministic replay. It does not bound machine latency. The
end-to-end signer remains variable-time. Addresses in the twiddle table and convolution loops depend on
public indices. The certificate uses fixed-iteration integer long division
instead of a hardware divide with a secret divisor. These facts do not
make the implementation constant-time. Keygen rejection, NTRU failures,
import validation, Gaussian rejection, logically lazy stream advancement and signature
encoding/retry are data-dependent. Fixed-width Rust arithmetic also does
not promise operand-independent instruction timing; check compiler lowering
of widened multiplies, shifts and helper calls on each target. Repeated
measurements of deterministic operations on the same secret are especially
relevant. The [PC and physical ESP32-S3 fixture gate](qualification/README.md)
checks bytes and resources, not leakage. The [division follow-up](qualification/division.md)
removes operand-dependent jumps found in that Xtensa link's Newton arithmetic,
as checked on a newly linked (not flashed) image. No timing-security, EM/power
or fault qualification.

**Memory and failure.** Both scratch types contain integer arrays. Before
return (including signing refusal), on unwind and on drop, volatile stores clear the
entire scratch, padding included. Streams live outside scratch; each attempt
creates a fresh stream and drops it on every exit. The caller owns its seeds,
draw, keys and output. Volatile erasure does not reach compiler copies, ABI
spills, registers or dead frames; an abort or trap can bypass cleanup.

No OS entropy, heap or host imports are required. Stack exhaustion may abort
rather than return false. See [ASSURANCE §5](ASSURANCE.md#5-implementation-evidence-and-remaining-decisions)
for the measured standalone stack at the assurance checkpoint, not a budget
for a new integration or toolchain. Native ARM hardware, worst-case board stack,
compiler-level leakage and independent security review remain open.
**Do not provision or freeze this signer on the basis of these results.**
