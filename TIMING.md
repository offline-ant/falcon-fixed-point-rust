# Timing assurance: selected operations, not the signer

**Follow-up:** [SIGNING-TIMING.md](SIGNING-TIMING.md) covers the compatible full-word
comparison, rejected-candidate preflight and the separate finite-schedule proposal.
The binary observations below are for the earlier checkpoint.

**Keep the deployment hold.** On the same public parameters, private seeds, keys,
draws, stream positions and discarded candidates can still affect control flow
and addresses. Only specified outputs/status may be released. The fixed-point
bounds and conditional *output* law in [ASSURANCE.md](ASSURANCE.md) do not cover
these observables. This review changes neither C512-Q8-v1 nor the public API.
No timing measurements or leakage experiments were used.

## What changed and why it preserves the mapping

Source `adf9d2a` against `3634c2b`, default release build:

- **Certificate long division.** In the old x86-64 link LLVM branched on
  `r >= d` to implement a source-level mask. Both the import and keygen
  paths use this code. Pass the comparison's **integer** 0/1 through
  `core::hint::black_box` before using it as a quotient bit and negating it
  into the subtraction mask. The hint is the identity; the numerator bits,
  60 rounds, remainder recurrence, ceiling and admission decision are identical.
- **Key digest and top guard.** Compare all 64 recomputed/embedded digest
  bytes by OR-reducing XORs at public offsets, then pass the difference byte
  through the hint before testing it for zero. Equality permits the next
  import stage, not an earlier exit on a particular byte. This does not make
  the *rest* of key validation uniform. For G3 let `L = 32*d[i]` in scaled
  units. Previously a short-circuit pair of lexicographic comparisons tested
  `-L <= v <= L`. Now OR both signed differences `L+v` and `L-v` into one
  accumulator for every component. Each fits i128 (two sign-extended 96-bit
  values); its sign is set exactly on a violation. Equality at either bound
  still passes. No check was postponed past a sample or removed.
- **Exact arithmetic, not a new approximation.** For the normalization left
  shift let `e=a+b`, `a=floor(e/2)`, `b=e-a`; both are in 0..32 including
  at `e=64`. Shift the low fractional and high integral portions left first
  by a then by b. The carry into the integral word is the fraction shifted
  right successively by `32-a` and `32-b`: those counts sum to `64-e` and
  no individual shift is by 64. OR the carry into the shifted integral word
  and retain the low 32 bits of that word. This is the same low-96-bit
  shift, including when either part is zero. Audit mode still checks
  reversibility, signed range, and now the split result against the widened
  operation. Newton operations/counts and rounding are unchanged.
- For the final **q' lift**, compute the centered residue of x by subtracting
  q' times its nearest integer quotient, instead of signed remainder plus
  correction. With `q'=18433` and `R=round(2^46/q')=3817541593`,
  `(x*R+2^45)>>46` is that exact quotient for **every** i32. Error before
  rounding is at most `2^-16 < 1/(2*q')`, the minimum gap to a half-integer
  since q' is odd. The largest absolute intermediate is at most
  `2^31*R+2^45 < 2^63`. The unique centered result is in [-9216,9216].
- **Wipe less by making fewer copies.** Keccak now permutes the actual 25
  lanes instead of assigning the state to a second array, copying it back and
  scrubbing the copy. Restart/Drop resets the lanes, cursor and phase before
  passing a shared reference to the *whole reset object* through the hint.
  The cursor can itself reveal private stream consumption. Main typed scratch
  still overwrites its fields on normal return (including refusals) and Drop.
  No volatile access or unsafe code. No promise about padding, compiler-created
  copies, caller buffers, registers, red zones, panic/abort/trap paths or VM
  storage. In particular a scalar optimization barrier can itself cause a spill.

## References and adoption decision

Read-only research checkouts below are outside the build. No new crate,
vendored source, feature, asm or license obligation from copying source.
The implementations above are local arithmetic and safe-core idioms, not
translations of the reference backends.

| Local checkout under `/mnt/llm/Projects/` | Revision / license | Lesson used or deliberately not adopted |
|---|---|---|
| [falcon-ref-subtle](https://github.com/dalek-cryptography/subtle) | 2.6.1, `5457b5448b021d1da101ababbb854e6657233943`; BSD-3-Clause (`LICENSE`) | README and `src/lib.rs`: hide an integer choice to discourage bool refinement before masking. Default out-of-line volatile read, optional core hint; debug invariant checks may branch. Best effort. Used the **idea** at one mask site where the baseline binary branched, not its Choice abstraction or volatile code. |
| [falcon-ref-constant_time_eq](https://github.com/cesarb/constant_time_eq) | 0.6.2, `7ef12b714453a666eefa98dd6bdbf44a2731d975`; CC0-1.0 OR MIT-0 OR Apache-2.0 (three LICENSE files) | `src/{lib,generic,sse2,neon,dit}.rs`: contents/first difference should not affect duration for equal sizes; length and address may. Generic hides differences **and** accumulator with register asm or a non-inlined hint fallback; vector paths use pinned instructions, arm64 can use DIT where available. Our fixed-size full reduction hides only its final byte, allowing vectorization; does **not** inherit those guarantees. |
| [falcon-ref-utils](https://github.com/RustCrypto/utils), `zeroize/`, `cmov/`, `ctutils/` | `8895e247c64b9c0cc5536e33e7be11d30a94b89a`; each Apache-2.0 OR MIT (per-crate LICENSE files) | zeroize 1.9.2 `src/{lib,bulk,barrier}.rs`: typed bulk fills plus an asm read barrier on supported targets, volatile writes for the portable slice fallback; moves/spills can leave other copies. Used the placement of the final observation and avoidance of copies, **not** its asm/volatile guarantee. cmov 0.5.4 soft backend obscures mask bits; x86/arm64 have instruction-specific backends. ctutils 0.4.8 describes selected binary checks and its crypto-bigint lineage, not universal codegen guarantees. No bigint abstraction needed for these bounded words. |

Rust documents `black_box` as a best-effort optimization hint, not a
cryptographic primitive. A compiler could still reconstruct a select or
short-circuit a saturated accumulator. A compiler fence alone would not
make an unobserved store volatile. No dependency approval is needed for
this patch; do not infer approval for a later switch to these crates.

## What the linked test artifacts show

[Build IDs, test transcript and selected disassembly](evidence/timing-review.txt).
Addresses below identify *these links only*. Inspect executable code rather
than counting source branches or testing an isolated non-inlined mock:

- In baseline native `certificate::accepts` the two unrolled private
  compares drove `jb`/`jae`. In the revised loop at `5f8f0..5f931`
  only the **public bit counter** drives the jump; the private compare
  drives setae/neg/and/sub. arm64 `4112d8..41130c`: cset/neg/and/sub,
  b.hi on the counter; WASM `e14..e46`: unsigned compare, masked
  subtraction, counter backedge. Each lowering spills/reloads the hint
  at a fixed stack address. This is a local control-flow improvement, **not**
  a latency claim about every operation in the certificate.
- The old x86 digest check called libc bcmp. Now `try_sign_with` immediately
  after the first SHAKE hash uses four 16-byte XORs and an OR reduction on
  x86 and arm64. WASM advances by four through the full 64 bytes; the backedge
  at `133b9` tests the public counter, the later branch at `133d2` the final
  digest decision. G3, between FFT_int32 and mul_fft: x86 `66eee..66f82`,
  arm64 `418764..4187d8`, WASM `143b5..14485`: public stride of 12
  for Rx words, fixed offsets to both halves, add/subtract with carries,
  bitwise reduction, one final guard decision.
- WASM `Rx::div_spec` used to call `__ashlti3` twice; the helper branched
  on the shift count, including zero vs nonzero. Neither call remains.
  In `try_sign_with`, three former `i32.rem_s` q' sites now multiply, add,
  shift by 46 and reduce to a 16-bit store (hence logical shift suffices
  in this lowering). x86 uses imul and arm64 madd with an immediate
  shift, at public loop indices. Other operand latency is **open**: e.g.
  normalization still uses bsr/CLZ and variable shifts, widened products
  still call `__multi3` in WASM. A WASM opcode is not a host instruction.
- WASM `SignScratch::wipe` retains 23 bulk fills plus scalar stores; its
  205-byte zero fill covers the 200-byte SHAKE state and two metadata fields
  on **this layout**. Native wipe has fixed-length memset calls and stores;
  arm64 has paired zero stores and memset. The Keccak process no longer
  references the WASM linear stack pointer (previously a 208-byte frame);
  VM locals, native spills and other frames are not accounted for. The
  *whole harness* watermark remains 39,920 bytes, not a worst case.
- A second compile with one codegen unit and cross-crate fat LTO also
  matched native and import-free WASM vectors. The x86 certificate mask
  still lowers without private jumps in its division loop; the WASM link
  still has the three reciprocal sites and no signed remainder or wide
  shift helper named above. This is not a survey of all flags or releases.

Reproduce with existing tools from this tree (`scripts/oracle.sh` builds in
target/, **not** in the C tree):

```sh
C=/home/devops/Projects/falcon/c
scripts/oracle.sh "$C" target/corrected
scripts/matrix.sh target/corrected
scripts/timing-review.sh target/corrected
scripts/frames.sh && scripts/wasm-watermark.sh
RUSTFLAGS='-C overflow-checks=yes' scripts/keys512.sh target/corrected
cargo test --frozen --release
cargo test --frozen --release --features audit
RUSTFLAGS='-C overflow-checks=yes' cargo test --frozen --release
```

The timing-review script emits complete listings under
`target/corrected/listings/` and checks two particular WASM regressions.
A changed pattern requires reinspection; a pass is not an all-path check.
The matrix compared every keypair and signature byte to the separate
corrected C oracle, including retry and context edges. New unit tests check
each digest mismatch position, fractional G3 boundaries, every nearest-
quotient transition in i32, basis-bit and complemented left shifts for all
65 counts, SHAKE restart, and scrub/reuse after a partially decoded key.
These are functional tests on public data, not a timing distribution.

## Release boundary and design decision

Keygen candidate/parity, invertibility and NTRU failures vary. Rust import
still rejects malformed encodings, norms and relations in stages. During
signing, even a challenge derived from a *discarded* nonce is private:
challenge rejection varies. Leaf guards still fail closed as before.
The CDT has public scan indices but the lazy Bernoulli test consumes 1–8
bytes, the next proposal starts at that cursor, and rejection repeats with
**no finite bound**. Refills, candidate norm/encoding and up to 27 outer
attempts vary. A 27-attempt cap is not a signing deadline. Equal return
status, ideal-XOF bytes or a public successful nonce do not justify hiding
any of this from the leakage model.

For a **strict** fixed-work service, first review a separate profile:
domain-separate indexed fixed-size proposal blocks per attempt/coordinate,
bound the number evaluated, select the first acceptable candidate without
secret indices, define exhaustion and a fixed outer schedule. Include
challenge mapping, scratch access, encoding of rejected candidates and
failure handling in that design; qualify provisioning separately. This
changes the deterministic byte mapping and can change the output/failure
law. It requires new vectors, failure probability and distribution analysis,
guard review and independent cryptographic sign-off. Neither consuming eight
comparison bytes unconditionally nor simply adding a delay is a compatible
repair.

No end-to-end constant-time, guaranteed erasure, hard stack/deadline,
power/EM, fault or hardware qualification. No production keys, board, Lace
or upstream interaction beyond public source checkout. Freeze and review
each actual final link (including helpers, ISA, VM/JIT, CPU and call paths)
and service error policy before considering release. The independent
deployment hold in the owner's TIMING-REVIEW.md stands.
