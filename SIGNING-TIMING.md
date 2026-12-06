# Signing decision: keep v1, do not approve a fixed-work profile yet

**C512-Q8-v1 remains variable-time.** The compatible changes remove a loop on
the first differing byte of each proposal and avoid partially encoding rejected
signatures. Neither change makes the remaining proposal count, stream position
or retry count public. The alternative below changes the deterministic
mapping. It is an experiment, not a feature of this branch.

**Compatible follow-up:** [ISOCHRONOUS.md](ISOCHRONOUS.md) replaces the 153-byte refill policy described below with a scheduled 288-byte window and bounds the joint ideal-stream work transcript. The earlier binary observations below are checkpoint-specific. The deployment hold is unchanged.

## Evidence from other signers and samplers

Read-only sources; no code or dependencies imported:

* Pornin, [rust-fn-dsa, fn-dsa-sign 0.4.0, sampler.rs](https://github.com/pornin/rust-fn-dsa/blob/dc1832bc755a2803c82b7d43a0a32af25dce5c42/fn-dsa-sign/src/sampler.rs):
  scans a fixed CDT and rescales Bernoulli acceptance to decorrelate the
  rejection rate from center and width. Its `ber_exp` compares successive
  bytes and its scalar draw retries. The author's rationale about the
  *rate* is not a trace theorem for our different fixed-point computations,
  SHAKE cursor, deterministic replay, caches or discarded candidates.
* De Almeida Braga, Fouque, Lachguel and Prest,
  [ePrint 2026/1531](https://eprint.iacr.org/2026/1531), authors' PDF SHA-256
  `f9bd6b64f3a0f030e8970e999356a93ec3df436c4872371a64d4a88b0410c7dd`,
  §6.3: fixed-point arithmetic and iterative square root avoid dependence on
  a platform FP unit. The authors explicitly call their TIMECOP test neither
  sound nor complete. Their [artifact, common.c](https://github.com/fixed-point-fndsa/fixed-point-c/blob/ad1e5bf7714d53230ad457364db8a46a1b459c94/common.c)
  implements `hash_to_point_ct`: fixed oversampling (512+205 words) and
  power-of-two compaction passes rather than an unbounded discard loop.
  This is a **challenge**, not a conditional Gaussian. It uses BE words;
  v1 requires LE, and its contract does not allow even rare shortages.
* [mldsa-native, 311de386](https://github.com/pq-code-package/mldsa-native/tree/311de386aba37aac7dbea4004b822f380fc2c5c6),
  `mldsa/mldsa_native_config.h`, `src/sign.c` under `mldsa/`: a finite
  attempt range, distinct exhaustion status, exit on the first success.
  Its note on a minimum of 821 references **ML-DSA** (FIPS 204 Appendix C
  and updates); neither that number nor its tail estimate applies to Falcon.
  A cap bounds iterations, not equal work. Its SOUNDNESS.md separately
  describes proofs for specific asm samplers: public matrix expansion versus
  secret eta sampling, where the trace may depend on the reject pattern
  and independence from accepted values is needed. That rationale does
  not authorize declassifying Falcon's adaptive Gaussian histories.
* The [pinned C signer](https://github.com/pornin/c-fn-dsa-fx32.64/tree/10e9c031bce4705965305bb7e5923f8cd8e286e5)
  deliberately separates its seed derivation from implementations with
  different precision. Hedging combines a private key-derived value, message
  representative and draw. A fresh private draw can randomize executions;
  a deterministic draw can repeat them. Neither establishes independence
  of control flow, addresses, arithmetic latency and secret operands.
  Ideal independent bytes are an assumption for **distribution**, not
  permission to observe bytes or how they were consumed.

## Compatible changes (4b79ff8, 4eeb4b2, c0cec95)

**Compare eight, commit one through eight.** Start a logical stream at byte
40 of the attempt XOF and keep it through both walks. A window is 10 bytes
of CDT input and 8 bytes interpreted as an unsigned big-endian word x.
For threshold t, x<t is exactly byte-lexicographic less-than, including
rejection on equality. If the first mismatch is at j, the high j bytes of
x XOR t are zero. Thus `1 + clz((x^t)|1)/8` (integer quotient) is j+1;
changing the last bit to one gives 8 for equality as well. Advance by 10
plus **that count**, never by a padded 18. At refill, copy the last 17
bytes to the front of a 153-byte array, append the next 136 XOF bytes and
subtract 136 from the cursor. Every still-live suffix survives at its
translated index. Initially the cursor is 153, so no synthetic prefix
is read. By induction the next window starts at the same byte as C on
every possible stream, not just with the same marginal law. Physical
read-ahead is private scratch; no caller resumes the underlying SHAKE
cursor before restart. The array is scrubbed on Drop (best effort).

**Challenge reduction.** Still discard the same LE16 words and keep exactly
w mod 12289. Replace the WASM unsigned remainder on a private numerator
with a widened multiply by R=ceil(2^32/12289)=349497 and a shift by 32.
The approximate quotient exceeds or equals w/q, with error <65536/2^32
<1/q. Its floor is exact (the next integer is at least 1/q away); subtract
that many q. The intermediate fits u64; the final quotient is at most 5.
Tested exhaustively for all 65,536 words. This is not a change to the
challenge rejection loop. In the linked module, 147d6 loads the reciprocal
and the reduction has no i32.rem_u. Neither this nor fixed-width integer
source guarantees operand-independent latency.

**Screen candidate size, range and norm together.** For signed coefficients
v, encoded length in bits is exactly 9*512 + sum(floor(abs(v)/128)).
Test against 5000 and both inclusive infinity limits, not the position of
the first byte that failed to fit. Compute s0 and the norm even on an s1
range failure: s1 is centered modulo 18433, hence strictly between -q and
q and one conditional add yields an external residue. The s1 squared sum
fits u64 even on out-of-range candidates; s0's existing saturation value
already exceeds the acceptance bound. These predicates are the same
conjunction as the old one; a retry regenerates its challenge. Only a
candidate whose encoder must succeed now enters that variable-length
encoder. No change to keygen, signed bytes, guards, status or untouched
output on refusal. A public successful encoding does not justify releasing
discarded candidates.

**Evidence.** Unit tests compare every mismatch index and equality at every
offset through two buffer turnovers to a lazy reader, including subsequent
bytes; they straddle the 5000-bit codec limit and ±840. Reproduction: run
TIMING.md's oracle/matrix, unit/audit/overflow, frames, timing-review and
watermark commands plus `scripts/history.sh /home/devops/Projects/falcon/c`.
Native, zero-import WASM/Node and static arm64/QEMU all match the corrected
C transcript, all 24,576 public leaf observations match. See
[evidence/signing-timing.txt](evidence/signing-timing.txt) for IDs/counts.
In the final leaf, the x86-64 BSR at 692ce takes a nonzero operand; arm64
CLZ at 41a694 and WASM i64.clz at eeff implement the same step. There is
no byte-mismatch backedge. There **are** branches on the result and on
whether the logical cursor needs a refill, and reads indexed by that
cursor. BSR, shifts, wide multiplies/helpers, and VM/JIT latency remain
unqualified. WASM acceptable at 123ec scans signed words by a public
stride; it performs both transforms and reduces the flags at the end.
Not a whole-binary noninterference proof.

Keeping the leaf and the WASM split/merge out of the recursive frame matters:
the first link with lookahead observed 45,376 bytes of explicit WASM stack
decrement in the instrumented harness; the final link observed **37,888**
(previous work 39,920). None is a worst-case stack requirement.

**Why v1 cannot promise a fixed finite evaluation.** In the specified uniform
stream model, for any finite proposal budget there are prefixes with no
success: e.g. comparison bytes FF cannot be below any 64-bit threshold.
The next proposal can still succeed, and it affects later centers. Likewise
any finite run of rejected challenge words can be followed by usable ones.
This is a contract argument, not a claim to have found SHAKE seeds with
long runs. Unconditional eight-byte *consumption* breaks the very next
cursor when the first byte differs; arbitrary caps introduce new outcomes.

## Isolated design: Batch160-v0 (not C512-Q8-v1)

**Implemented only on `research/batch160-v0` (`d6b38b4`).** Inspect with
`git show d6b38b4:BATCH160-RESULTS.md`; that branch exposes a distinct
`try_sign_batch160_with`, with `BatchError::Exhausted` and no fallback.
An independent Python graph reproduced its first public signature; all
666 bytes matched on x86-64, import-free WASM and emulated arm64, and the
historical verifier accepted it. A warm aggregate over the six published
master00 requests on one Ryzen 9 5950X took 2.36 s vs 8.37 ms for v1.
These are complete API costs on public inputs, not timing assurance.

Owner choice before adoption: retain only the compatible changes in v1.
Evaluate the following **separate deterministic signing function**, with
fresh research keys, if bounded work is worth its cost. No new signature
header, verifier behavior or claim to be an approved wire protocol:
a verifier cannot identify the signing algorithm from these bytes. An
application requiring algorithm identification would need separate key/
protocol binding. Never use shared live keys to compare these mappings.

1. Keep admission, mu, Hfg and the 40-byte seed derivation, replacing the
   initial ASCII domain `20261006` with literal ASCII
   `falcon-fx512/research/batch160-v0` (no NUL). For each i=0..26 use the
   first 40 bytes of SHAKE256(seed||u8(i)) as nonce. Evaluate **all 27**.
2. Squeeze exactly 717 LE16 words from SHAKE256(nonce||mu). Keep the first
   512 words <61445, reduced modulo q. Use a fixed-address compactor;
   if short, fill missing residues with zero and mark the attempt invalid,
   but do the walks. On success this gives the verifier's exact challenge.
3. After the nonce, partition the attempt XOF into 1024 rows, in the
   canonical traversal order, each containing exactly 160 packets of 18
   bytes. Thus packet (leaf l, slot j) begins at 40+18*(160*l+j).
   Use the pinned CDT and threshold arithmetic with the current center and
   scale; the last 8 bytes are an unsigned BE word. Evaluate every slot,
   mask-select the **first** x<t without a secret address. If none pass,
   use offset zero at that leaf (within the finite-support range used in
   the guard proof), latch invalid for this attempt, and continue the walk.
   Never output a candidate containing a dummy. Keep range guards.
4. Compute size and both norms on every candidate. Mask-collect the first
   eligible nonce and integer polynomial into fixed slots. After the loop,
   pack the selected result (or a zero dummy) by scanning all 625 public
   output slots for each coefficient. Copy to the caller only on success;
   on exhaustion return a typed failure, output untouched. No retry with a changed domain or relaxed
   limits, no reports of which leaf/attempt failed. Scope of the bounded
   proposal schedule starts **after successful admission** on the
   conditionally guard-safe domain. Faults/invalid keys are not silently
   made valid to maintain a deadline.

### Why these finite parameters, and what they do not prove

Run `python3 proofs/finite.py` (standard library only). It uses the S4
threshold enclosure in NUMERICS.md, not the frequency of successes in
a benchmark. Split each guarded inverse-sigma and fractional center
interval into eight. For each rectangle and each sign of magnitudes 0..3,
upper-bound x at the farthest center endpoint and largest inverse sigma;
lower-bound ccs at the smallest inverse sigma minus one ulp. Weight
`ccs_lo exp(-x_hi)(1-2^-50) - 4*2^-64` by the exact proposal mass,
including the factor 1/2 for the sign. Outward-rounded bounds on the sum
exceed 0.52 in **every** rectangle, even ignoring magnitudes 4..18.
On independent uniform packets p>1/2 gives shortage <2^-160 per leaf at
any concrete prefix.

At fixed history let a_z be the single-slot probability of accepting z,
p=sum a_z. The first accepted result has subprobability
`a_z*(1-(1-p)^160)/p`, plus shortage mass `(1-p)^160`. Conditional on
success at *that leaf* this is exactly the uncapped concrete law a_z/p.
Do **not** condition the entire signature on success and assume it is
unbiased: shortages can depend on the history. Couple each row to an
unbounded independent-packet sampler until the first shortage. Lazy vs
full-word comparison has the same acceptance law on independent bytes;
that statement alone would not give deterministic compatibility. The
challenge shortage is the exact binomial lower tail with n=717 and
probability 61445/65536, <2^-256. Union over 27 attempts, 1024 conditional
leaves each, gives additional failure/disagreement probability <2^-145
per call under fresh independent ideal streams. This is **not** a bound
on 27 ordinary norm/codec rejections, nor on failure for a fixed draw,
nor an end-to-end security level. The comparator uses the same keys,
challenge/nonce law and first-eligible rules with unbounded inner draws.
A concrete SHAKE/hedging argument, including nonce reuse/collisions,
adaptive/deterministic repeats and domain separation, is still needed.

Cost before any failure/success declassification: 4,423,680 full proposal
evaluations and 79,626,240 proposal bytes per admitted call, plus 27 nonce
and challenge expansions, 54 half-tree walks and 27 reconstructions. The
rows can be streamed; this is work, **not** an 80 MB scratch allocation.
One extra selected s1 and nonce cost 1064 bytes of storage, before frames.
No hard deadline follows without budgets for input lengths, validated
import, helpers, memory hierarchy, engine and stack. This research budget
is intentionally conservative; changing it changes the mapping.

**Release gates:** independent review of per-leaf inequalities, coupling,
ordinary outer failure and PRF/key assumptions; a distinct profile and
cross-implementation KATs for any adopted alternative; public verifier
and failure/untouched-output tests; final-link control flow, addresses,
operand latency, stack, wipe and error policy review on each exact target.
Provisioning and invalid-input handling need separate policies. A fixed
delay does not constrain internal work. No physical leakage, fault,
hardware, deployment or standards qualification is claimed.
