# Why a finite signing schedule is a different profile

Each `C512-Q8-v1` leaf draw stops at its first successful proposal. For every finite budget, the ideal stream has
prefixes with no success (comparison bytes FF cannot be below any threshold). Any finite run of
rejected challenge words can likewise be followed by usable ones. This is a contract argument, not an
observation of SHAKE seeds. Consuming all eight comparison bytes changes the next cursor; capping
trials introduces a new outcome. See
[compatible changes](TIMING.md#why-the-compatible-changes-preserve-bytes).

## Batch160-v0: isolated experiment, not adopted

Branch `research/batch160-v0`, commit `d6b38b4` (`git show d6b38b4:BATCH160-RESULTS.md`), implements
`try_sign_batch160_with` and `BatchError::Exhausted`. It is not a Cargo feature of this tree. Its
schedule **after successful admission on the conditionally guard-safe domain** is:

1. Replace domain `20261006` with ASCII `falcon-fx512/research/batch160-v0` (no NUL); keep mu, Hfg and
   the 40-byte seed derivation. Evaluate all counters 0–26, each nonce the first 40 bytes of
   SHAKE256(seed||counter byte).
2. From SHAKE256(nonce||mu) take 717 LE16 words. Compact the first 512 below 61445 at fixed addresses
   and reduce modulo q. On shortage zero-fill and mark invalid; still do both walks.
3. After the nonce take 1024 rows in traversal order, each 160 packets of 18 bytes. Evaluate the
   pinned CDT and threshold on every packet; mask-select the first strict acceptance (last eight bytes
   BE). On shortage select offset zero and latch invalid. Keep range guards; never release a dummy.
4. Check size and norms on all candidates, mask-collect the first eligible nonce and polynomial, then
   pack the result (or a zero dummy) scanning all 625 public output slots per coefficient. Exhaustion
   leaves output untouched. No fallback, changed verifier or identifying wire header.

An independent Python graph reproduced the first public signature; all 666 bytes matched across
native, zero-import WASM and emulated arm64 and passed historical verification. Six public master00
requests took 2.36 s vs 8.37 ms for v1 in a warm Ryzen 5950X aggregate. Use separate research keys: a
verifier cannot identify the signing algorithm from these bytes.

## Shortage bound

Run `python3 proofs/finite.py` (standard library only). It uses the S4
[threshold enclosure](NUMERICS.md#2-the-concrete-integer-sampler), not the frequency of successes in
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

A finite schedule does not qualify machine latency or ordinary rejection. Adoption would require a
distinct profile and vectors, independent distribution and exhaustion review, and target-specific
stack, control-flow, address, erasure and failure-policy checks.

## Comparisons informing the design

- [Pornin’s Rust sampler](https://github.com/pornin/rust-fn-dsa/blob/dc1832bc755a2803c82b7d43a0a32af25dce5c42/fn-dsa-sign/src/sampler.rs)
  scales Bernoulli acceptance but retains a lazy comparison and retries. Its rate rationale is not a
  trace theorem for this port.
- The
  [fixed-point paper’s artifact](https://github.com/fixed-point-fndsa/fixed-point-c/blob/ad1e5bf7714d53230ad457364db8a46a1b459c94/common.c)
  oversamples **challenge words**, not adaptive Gaussian leaves: 512+205 BE words and compaction. V1
  uses LE and permits no shortage. The paper does not treat TIMECOP tests as sound or complete.
- [mldsa-native at `311de386`](https://github.com/pq-code-package/mldsa-native/tree/311de386aba37aac7dbea4004b822f380fc2c5c6)
  has finite attempts, first-success return and an exhaustion status. Its ML-DSA-specific minimum of
  821 and its sampler trace arguments do not apply to Falcon.
