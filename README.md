# Seeded fixed-point Falcon-512 in Rust

**Status: end-to-end implementation and both differential milestones pass;
checked sampler, range and per-key precision bounds are in
[NUMERICS.md](NUMERICS.md); not qualified for deployment.** This is an experimental, standalone
`no_std` library for the standard (dynamic-tree) 512 signer of
[c-fn-dsa-fx32.64](https://github.com/pornin/c-fn-dsa-fx32.64/tree/10e9c031bce4705965305bb7e5923f8cd8e286e5).
No FFI, allocator, system RNG, floating-point signer, SIMD dispatch or Cargo
dependencies. `#![forbid(unsafe_code)]` applies to the whole library.
Not a claim of FIPS 206 conformance.

This implementation and its qualification tests were prepared with AI assistance (OpenAI GPT-6.2 Astra), independently of the AI-assisted [C research fork](https://github.com/offline-ant/falcon-fixed-point-c). No human security review is implied.

## Interface and deterministic contract

```rust,ignore
keygen(seed: &[u8], sk: &mut [u8; 1345], pk: &mut [u8; 897]);
sign(sk: &[u8; 1345], ctx: &[u8], msg: &[u8], draw: &[u8], out: &mut [u8; 666]) -> bool;
verify(pk: &[u8; 897], ctx: &[u8], msg: &[u8], sig: &[u8; 666]) -> bool;
```

`try_sign` returns the reason for a refusal (`SignError::{Context, Key, Range,
Rejected}`); `try_sign_with` and `keygen_with` take caller-provided
`SignScratch`/`KeygenScratch` working memory (const-constructible, so it
can be static instead of ~35 KiB / ~27 KiB of stack).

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
  and the Keccak permutation in `src/shake.rs` derive from that same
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

**Numerical.** [NUMERICS.md](NUMERICS.md) states what is now checked and
under which assumptions: (a) the exact law of the integer SamplerZ is within
statistical distance 2^-110.7 of a law whose order-255 Rényi divergence from
the ideal discrete Gaussian is at most 1 + 2^-81.6, for every center and
every inverse sigma the leaf guard admits; (b) under the run-time guards no
Q32.64 operation of the signing path overflows, for every key, message and
history; (c) *per key*, for each key of three public test corpora (512, 24
and 24 keys, overlapping) and every history,
center errors have l2 norm <= 2^-31.9 (RMS <= 2^-36.9) and relative sigma
errors are <= 2^-55.3. These are hand derivations evaluated in exact
arithmetic on models tied to the code by differential tests; (c) is not
uniform over accepted keys, and none of it is a security level or a query
budget. The older statements below remain true.

The Q8 certificate encloses root components using nearest Q24
twiddles and outward integer rounding. It is a *sufficient*, conservative
filter for the selected 255/4/3500/24 requirements, not the paper's exact
candidate law. In particular it uses a bound on the root multiplier and an
upper sum for the dual norm. A checksum or a verified signature cannot
show this, nor establish that a finite Gaussian sampler has the desired
law. See [the qualification report](../../esp-pq/qualification/README.md)
and [de Almeida Braga et al., Theorem 2 and §8](https://eprint.iacr.org/2026/1531).
The authors' artifact uses different thresholds and computation paths.

The same-history test ties this Rust path to the C worker's **measured**
errors on those fixtures. See `../c/evidence/history.log`: the largest
per-key center and relative sigma RMS in that sample were about 2^-46.58
and 2^-57.38. The observed primitive division error reached 35,302 units
of 2^-64, larger than 2^-51 absolute; the original division comment is
not a uniform error theorem. The C worker's interval work on Gram FFTs
and dynamic leaves concerns only parts of the calculation. Neither a
uniform same-history center-error bound over accepted keys, messages and
all sampler histories, nor the required distributional bound for the
actual finite CDT/rounded Bernoulli decisions follows from our tests.
There is no proof here of whole-program cross-target equality for every
seed, unforgeability or a safe signature-query budget. If the sampler ever
has to change, its deterministic algorithm/domain needs joint review and
new vectors; switching modes behind this API would be unsafe.

**Timing.** Addresses in the twiddle table and convolution loops depend on
public indices. The certificate uses fixed-iteration integer long division
instead of a hardware divide with a secret divisor. These facts do not
make the implementation constant-time. Keygen rejection, NTRU failures,
import validation, Gaussian rejection, lazy byte comparisons and signature
encoding/retry are data-dependent. Fixed-width Rust arithmetic also does
not promise operand-independent instruction timing; check compiler lowering
of widened multiplies, shifts and helper calls on each target. Repeated
measurements of deterministic operations on the same secret are especially
relevant. No timing, EM/power, fault or physical-hardware qualification.

**Memory and failure.** No dynamic allocation, OS entropy or host imports
are required. The wasm32 matrix module ran with no imports and a 1 MiB
configured stack. In this release build, `scripts/frames.sh` shows **function
frames alone** of 24,800 bytes (keygen), 33,232 bytes (sign), 3,216 bytes
(verify); with `*_with` the scratch is the caller's and those frames are
small. Nested frames, callers and toolchain options matter. These are
not stack high-water bounds. Stack exhaustion may abort/trap, not return
false. All secret-dependent arrays of signing and key generation live in
one scratch structure that is overwritten before every return and on drop,
and SHAKE states are overwritten on drop; in this wasm build the stores are
present (`evidence/wasm-frames.txt`). This is best effort in safe Rust:
there is **no guaranteed erasure**, and compiler copies in registers, spill
slots or leaf-function frames (e.g. `acceptable`, Keccak) are not all reached. The caller owns and
must protect its seeds, key and draw; wiping caller storage alone does not
wipe those temporaries. No allocator in the library is not an erasure or
small-device suitability claim. Native ARM hardware, board stack, integrated
Lace WASM, compiler-level leakage, and independent security review are open.
**Do not provision or freeze this signer on the basis of these results.**
