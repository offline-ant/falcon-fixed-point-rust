# What the work of the compatible signer reveals in an ideal-stream model

At each guarded leaf the **one-proposal** acceptance probability is within `2^-46` of
`p*≈0.575745406040`. This bounds the variation in how many proposals a leaf takes; it does not make
the count constant. The question here is whether the work of the scheduled Rust reader, **together
with the released result**, resembles work simulated without the key. It is not a claim about elapsed
time or about C's reader.

## Experiment

- Fix one generated, validated Q8 key. Public data: pk, effective request identity, context, message,
  lengths, final signature or failure. No partial signatures or telemetry. Exclude keygen, admission
  (even though Rust decodes on every call), faults and resource errors.
- The service derives a fixed-length private draw deterministically per identity. Model each **new**
  identity's 27 counter-indexed tapes as independent uniform streams; repeats get the same tapes.
  Public equality must capture effective input equality. Assume private tape domains do not alias in
  framing, message representative, seed or draw, and the public challenge XOF is an independent
  consistent random function of `(nonce,mu)`. The label-hit bound below does not pay for these
  assumptions or justify multi-role SHAKE.
- Work `W` records the challenge keep/discard pattern to 512 good words, each leaf's proposal count,
  and both refill decisions before every proposal, through first success or failure after 27 attempts.
  No discarded nonce, coefficient, comparison length, cursor or address is public. Transfer to an
  observed cost requires a **common key-independent kernel** given this transcript and the public
  record. The API does not expose W or enforce this service experiment.

The comparison is over ideal tables, including replays, not independently resampled noise per
measurement. Even ordinary window loads depend on the private cursor. Branch prediction, operand
latency, caches, spills, backend buffering, engine execution, wiping and cross-call state are outside
W. See the [linked-code review](TIMING.md) for what was actually inspected.

## 1. One proposal: bound the unnormalized mass

Width cancellation in joint proposal/acceptance weights is prior work
([Howe, Prest, Ricosset & Rossi](https://tprest.github.io/pdf/pub/isochronous-gaussian-sampling.pdf),
§6, Apps. B–C; [Falcon v1.2](https://falcon-sign.info/falcon.pdf) §3.9.3;
[Pornin](https://falcon-sign.info/falcon-impl-20190918.pdf) §4). Here the table, threshold, capped
shift and equality rule are the profile's own.

Let `i,r` be the computed inverse width and fractional center, `m` the magnitude, `z=−m` or `m+1`,
`U=2^64`, `A=P0[0]/2^79`, `s` the stored SIGMA_MIN in real units. For one trial:

    a_z = P0[m] T / 2^144,    p = Σ a_z.

This counts one sign bit, 79 magnitude bits and an equivalent 64-bit comparison. The normalized leaf
law alone does not determine `p`. Put `g_m=exp(−m²/(2 sigma0²))`, `ρ_z=exp(−i²(z−r)²/2)`. Replacing
the base mass by `A g_m` and threshold probability by `s i ρ_z/g_m` leaves `(A/2) s i ρ_z`.

[isochronous.py](proofs/isochronous.py) encloses three **absolute** errors:

1. [S1–S4](NUMERICS.md#threshold-arithmetic-s1-to-s5) give relative exponential error plus `4/U`
   absolute threshold allowance. Weight by proposal probabilities summing to one: the argument is
   nonnegative, `ccs<1`, and the absolute allowance suffices for capped shifts. The script recomputes
   the polynomial enclosure.
2. With rounded ccs and real exponential (≤1), replacing the table costs ≤`Σ_m |P0[m]/2^79 − A g_m|`.
   Removing scale rounding costs ≤`38 A/(2U)` since `ρ_z≤1`. Bound either omitted tail by
   `exp(−19² i_lo²/2)/(1−exp(−39 i_lo²/2))`; multiplying by A suffices for both sides because of the
   sign factor and `s i<1`.
3. By Poisson summation `i Σ_Z ρ_z / sqrt(2π) = 1 + 2 Σ_{k≥1} exp(−2π² k²/i²) cos(2πkr)`. Its
   deviation is ≤`e=2v/(1−v)`, `v=exp(−2π²/.783²)`. This covers exact inverse widths too by the
   [uniform bound](ASSURANCE.md#2-uniform-rounding-and-guard-reachability). Without `s i` the leading
   term would still vary as `1/i`.

Hence `p*=A s sqrt(2π)/2`, `|p−p*|<2^-46`, `.57<p,p*<.58`. At fixed history each rejection returns to
the same parameters with a fresh **logical** suffix: no decision or commitment uses bytes beyond the
first mismatch or eight bytes. Thus `Pr[N=k,Z=z]=(1−p)^(k−1) a_z`; the geometric count N is
independent of the accepted integer at that prefix.

Replace N by independent `Geom(p*)`, keeping the conditional integer law. The KL cost in nats is
`kl(Ber(p)||Ber(p*))/p ≤ (p−p*)²/[p p*(1−p*)] < 2^-89` (Bernoulli KL ≤ chi-square). The chain rule and
Pinsker cost at most `sqrt(L·2^-90)` TV over L adaptive leaves. The conditional means sum to between
`1024/(p*+2^-46)` and `1024/(p*−2^-46)` proposals for a new attempt (about 1779), not a worst case or
a work-selected replay estimate.

## 2. Why refills can be included, but not addresses

Comparison length need not be independent of outcome: for threshold `01 00 … 00`, acceptance implies a
one-byte commitment. Do not simulate length from its marginal law. Instead
[the reader](src/sampler.rs) separates minimum commitment 11 (ten CDT bytes plus one comparison byte)
from excess `D=used−1` in `0..7`.

**Byte invariant, every stream.** Fill 288 bytes in place at first use, immediately after the nonce.
Before reading a window, for each cursor component ≥136 slide the buffer forward 136, append 136
contiguous bytes and subtract 136 from **that** component. Each increment is <136. After normalization
both components are ≤135, so `135+135+18=288` suffices. Even if both slides fire, `base+pos+extra`
equals total logical commitment since the nonce. Advancing by `11+D` preserves all bytes across both
walks. No other reader resumes the physical XOF. Rarity is not needed for this invariant.

**Catch-up observation.** The nominal refill depends only on proposal number. A catch-up needs
cumulative excess ≥136 during an attempt. Given past logical consumption and the threshold,
`Pr[D≥j]=256^-j` for `1≤j≤7`, hence `E[8^D]≤255/248` by the uncapped geometric prefix length. Pad
after stopping with dummy trials with the same bounds. A walk longer than 3072 trials has fewer than
1024 acceptances in that prefix, and conditional success is >.57 before drawing the current CDT bits.
Apply Markov separately to `2^(−successes)` and `8^(Σ D)`:

    Pr[any catch-up] ≤ 2^1024 (1−.57/2)^3072 + (255/248)^3072 / 8^136 < 2^-280.

Couple the **observation** to “no catch-up”; do not condition on this event or change the reader. Off
the exceptional event refill work follows from counts. The two estimates do not require independent
success and commitment. Neither estimates cost depending on `pos+extra` on the normal path.

## 3. Outer work: a public comparison law

Common proposal counts do not hide the number of attempts. For this hop retain counts and
nonce/challenge records and require a fresh challenge at each new label.

**From finite to exact.** Apply the
[history comparison](ASSURANCE.md#3-output-events-under-fresh-ideal-streams), not just its output
corollary. On supported paths its midpoint law has `log R127` to exact ffSampling `<Dq·2^-31` for `Dq`
new identities, plus the finite-to-midpoint TV hop `L·2^-110`. By monotonicity to KL and Pinsker the
former costs ≤`sqrt(Dq·2^-32)` TV in the pinned argument. Identical conditional kernels for counts and
challenge records add zero log-divergence. Charge `<2^-958` per exact attempt for true integer rather
than modular coordinates.

**Average over syndromes.** At an untouched challenge input each of the 512 good residues is uniform
independently of the keep pattern (five good words per residue). For fixed syndrome `c`, exact
ffSampling enumerates every pair `s0+s1*h=c mod q` once via the integral basis coefficients. The NTRU
basis belongs to the zero coset and spans it: its lattice index is `q^512` by determinant `q` at every
root, the index of the kernel of this surjective map. Integer target translations preserve
bijectivity.

The [energy identity](ASSURANCE.md#1-identifying-the-exact-graph) makes the product of 1024
unnormalized leaf Gaussians `exp(−||s||²/(2g²))`, `g` the analytic global width. Widths are key-only;
every conditional normalizer is within a factor `[1−e,1+e]` of `sqrt(2π)*sigma_leaf` by §1. Averaging
over uniform `c` counts each pair once with common factor `q^-512`. The likelihood ratio to **1024
independent** centered `D_Z,g` integers therefore has max/min ≤`((1+e)/(1−e))^1024 < 1+2^-34`;
path-independent constants cancel. This is not a product law at a fixed challenge.

For log density ratio X under exact ffSampling, `E exp(−X)=1`. Hoeffding's bounded-variable lemma
gives `KL=EX≤range(X)²/8<2^-68/8`; for J attempts Pinsker costs ≤`sqrt(J·2^-72)` TV.

**Attach the challenge conditionally.** In the product reference draw the pair first, set
`c=s0+s1*h mod q`. Draw iid keep bits with probability `61445/65536` to 512 successes. Rejected words
are uniform on the 4091 bad words; a good word is its residue plus q times a uniform integer in 0..4.
Append a fresh suffix. This is the old conditional challenge kernel given `c`, so it preserves the
comparison of joint observations. Use the actual two infinity bounds, norm and compressed bit count on
true integers. Release the first accepted nonce and compressed `s1`, or failure after 27.

**Public oracle consistency.** Define the fresh-label reference even on collisions: generate fresh,
forget failed streams, overwrite on publication with the successful stream including its suffix.
Couple to the consistent table *until* a hit, not conditional on no hit. A fresh uniform 320-bit label
is independent of work and rejection before publication. Charge at most `(H+J)/2^320` per label for
hitting earlier labels/queries and as much per forgotten label for a later guess while hidden.
Re-reading a published nonce is not a guess. This coupling also applies on the uniform-challenge side
before the product hop. Over table transitions use `4J(H+J)/2^320` in a one-way comparison; H bounds
external challenge queries. This is not a construction for concrete SHAKE.

## 4. Simulating work from the public transcript

In the product reference fresh attempts are iid. Let b be the single-attempt rejection probability. A
keyless simulator need not know b numerically:

1. On success draw index `k=1..27` with weights `b^(k−1)`: propose a uniform index and retain it if
   `k−1` independent public product candidates all fail. This takes at most 27 index proposals in
   expectation since `k=1` passes. For any successful record y the mass at k is
   `b^(k−1) Pr[one trial releases y]`, so the index law does not depend on which success was
   published. On failure take 27 failed attempts.
2. Simulate failed challenge keep patterns with fresh words, independently of the product pairs. For
   success **read** the pattern at the published nonce and public `mu`; resampling it would break
   consistency. Generate 1024 independent `Geom(p*)` counts per attempt, nominal refills and no
   catch-ups. Encoding cost on success can use the completed signature. This is the reference
   conditional work law with failed labels forgotten.
3. Cache work and the output law consistently by effective identity, including failure. Replays incur
   no fresh-tape term. Caching is a proof device, not a change to the signer.

**Pinned result.** For `Dq` distinct adaptive identities, `J=27 Dq`, `L=1024 J`, one-way TV to the
timed product reference is at most

    B = J·2^-280 + sqrt(L·2^-90) + L·2^-110 + sqrt(Dq·2^-32)
        + J·2^-958 + sqrt(J·2^-72) + 4J(H+J)/2^320.

Add TV costs by coupling and sum conditional KL **before** Pinsker in each KL hop. Stop or pad at
first return. Identical simulator kernels on matched public histories also compare the output-only
signer with simulated work to the product reference with that simulator. Its reference interaction
coincides with the timed reference by steps 1–3. Going there and back bounds joint TV by `min(1,2B)`,
including next requests selected using earlier work, without conditioning on a future transcript.

The
[archived report at `48049f6`](https://github.com/offline-ant/falcon-fixed-point-rust/blob/48049f68090869177b45c84939269800238c2e24/ISOCHRONOUS.md)
and [recorded checker](evidence/isochronous.txt) give `<0.002` for `Dq≤4096`, `H≤2^40`.

### Follow-up: a shorter TV bound

For this **same experiment**, the dominant Pinsker term need not pass through order 127. At a midpoint
prefix let M,Q,S be as in
[the output comparison](ASSURANCE.md#3-output-events-under-fresh-ideal-streams). Tilt Q by `Q/S` and
normalize: the density is `Q²/(S R₂(Q‖S))`. Nonnegativity of KL from M to the tilt gives

    KL(M‖S) ≤ 2 KL(M‖Q) + log R₂(Q‖S).

For the unnormalized log-partition F there, `log R₂(Q‖S)=F(1)−2F(0)+F(−1) ≤ sup F″` on `[−1,1]` by the
triangular integration kernel of area one. Thus the last term is ≤`320 d_j² + 25600·2^-86`. Use
`KL(M‖Q)≤log R255(M‖Q)<2^-81`. Sum conditional KL **under M histories**: `Σ d_j² < 2^-52` on each
supported attempt. Common kernels cost zero, stopped steps may be padded, and no numerical estimate is
required at unsupported S prefixes. Per new request the KL cost is at most

    27 [320·2^-52 + 1024 (2·2^-81 + 25600·2^-86)] < 2^-38 nats.

In B replace **only** `sqrt(Dq·2^-32)` by `sqrt(Dq·2^-39)`. The same two-way comparison then gives
`<0.00018` for the pinned example. This is a subsequent hand calculation, **not** a result printed by
`isochronous.py`, a new hardware test or a change to v1. Neither example is a bound conditional on
every rare signature, a signing budget or a concrete security level. Independent mathematical review
and a justified model for the actual observer are still missing.
