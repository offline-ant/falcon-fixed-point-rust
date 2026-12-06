# Numerical assurance of the Rust signer: what is checked, what is assumed

**Independent follow-up:** [ASSURANCE.md](ASSURANCE.md) reviews the five gates
at the end of this baseline analysis, including a uniform Q8 center bound,
conditional guard unreachability, and an adaptive probability transfer.
The baseline assumptions and limits below describe what §§1–4 alone establish.

Scope: degree 512, the standard dynamic-tree path of this crate at HEAD,
profile C512-Q8-v1. Notation: u = 2^-64 (one Q32.64 ulp), q = 12289.
Everything below is reproduced by `proofs/run.sh` (standard-library Python
3 with outward-rounded 320-bit interval arithmetic, plus Lean 4 integer lemmas);
baseline transcript `evidence/proofs.txt`, reviewed results `evidence/astra-proofs.txt`.

**Status of each kind of statement.**

- *Checked*: an inequality evaluated in exact integer/rational or
  outward-rounded interval arithmetic by a script here. The derivation that
  reduces the claim to those inequalities is written below and is a hand
  proof. Nothing is a machine proof of the Rust program.
- *Tied to the code*: the scripts analyse integer models (`proofs/fxmodel.py`,
  `proofs/graph.py`). The models are linked to the Rust code only by
  differential tests: pinned arithmetic vectors, a 155,952-threshold digest
  (`proposal_matches_model`), and a bit-exact replay of all 24,576 centers
  and 24,576 inverse sigmas of the public C/Rust traces.
- *Conditional*: depends on a stated assumption (A1-A4).
- *Observed*: measured on public test inputs only.

**Assumptions.**

- A1. The *exact graph* (the signer's operation graph evaluated over the
  reals with exact constants, same sampled integers) is Falcon's ffSampling
  with the symplectic tree on fractional targets. All center and sigma errors
  below are differences between the fixed-point program and this exact
  graph. The identification with the reference algorithm is not proved in §§1–4.
- A2. The SHAKE256 output is an ideal uniform byte stream.
- A3. `rx_div_spec` satisfies |result - a/b| < (6|a/b| + 4)u for b > 0 and
  |a/b| < 2^30, and `rx_sqrt_spec` keeps a fractional iterate on
  (6327, 16823): the derivations in `../c/NUMERICS.md`. Used only for the
  *range* statement (section 3); probed with 40,000 generated pairs, observed
  under the `audit` feature, not re-proved. Sections 2 and 4 do not use A3
  (they evaluate the integer model directly).
- A4. The model/code correspondence above (differential, not proved).

## 1. Summary of results

| Statement | Quantifier | Kind |
|---|---|---|
| SamplerZ law: SD(P, M) <= 2^-110.70 and R_255(M ‖ D_{Z,1/isigma,c}) <= 1 + 2^-81.61 (alpha = 513: 2^-83.57, 2^-80.24) | every 64-bit fractional center, every inverse sigma admitted by the integer guard; per call | checked; A2, A4 |
| No Q32.64 overflow, valid div/sqrt preconditions, sampled integer fits i16 | every key, message, history, as long as no run-time guard trips | checked; A3, A4 |
| Per-key all-history center error: l2 over the 1024 centers <= 2^-31.88, RMS <= 2^-36.88; relative sigma error max <= 2^-55.29, per-key RMS <= 2^-57.37 | each key of three public test corpora (512, 24, 24 keys; they overlap); every message and history on which no guard trips | checked per key; A4 |
| Same-history replay: center error RMS <= 2^-46.54 (max 2^-44.19), sigma max 2^-56.32 | 24 recorded public histories, with rigorous enclosures of each error | observed |

Not established by §§1–4 alone: any bound uniform over all certificate-accepted keys for
centers; A1; a security level or signature-query budget; constant time.

## 2. The concrete integer sampler (`proofs/samplerz.py`)

Fix the fractional center r in [0,1) (any 64-bit value) and a representable
inverse sigma i in [ISIGMA_LO, ISIGMA_HI] in integer ulps (both decimal endpoints 0.5716 and 0.78257 scaled and floored; the leaf guard
of `src/sampler.rs`; the script reads the two constants from that file).
One proposal draws 80 uniform bits: bit 0 is b, the other 79 give z0 with
probability exactly P0(z0)/2^79, where P0 are the differences of the stored
thresholds (all positive, sum 2^79). The lazy byte comparison accepts iff a
uniform 64-bit integer is below the threshold T (equality rejects), so the
acceptance probability is exactly T/2^64. Hence the output law is exactly
P(z) = P0(z0) T(b, z0) / W on z in {-18..19}, W the total weight.

2.1 *Constants (S1).* 0 < LOG2 - ln 2 < 0.22u; 0 < 1 - LOG2*INV_LOG2/2^128
< 0.04u; 0 < INV_2SQRSIGMA0 - 1/(2*1.8205^2) < 0.19u; ccs = SIGMA_MIN*i < 1
and >= 1/2 on the domain.

2.2 *Argument (S2).* x = (z-r)^2 * dss - z0^2 * INV_2SQRSIGMA0 with three
nearest roundings, |z - r| <= 19: |x_fx - x| <= 334u, 0 <= x_fx < 62. For
z0 >= 1 nonnegativity follows from i^2/2 - 1/(2 sigma0^2) > 0.01; for z0 = 0
from rounding of nonnegative products. Reduction: with X = x_fx/u,
si = floor(round(X*INV_LOG2/2^64)/2^64), the remainder r' = X - si*LOG2
satisfies 0 <= r' <= LOG2 + 2 and si <= 89. This integer statement is also
accepted by Lean (`proofs/Reduction.lean`, `omega`). So `r.frac()` is the
remainder itself and never a wrapped negative value.

2.3 *Polynomial (S3).* On [0, (LOG2+2)u] the degree-12 FACCT polynomial
with the stored coefficients differs from exp(-x) by <= 2^-51.20, including
the twelve floor operations (each Horner value stays positive, so no
`wrapping_sub` wraps). Method: exact Taylor expansion of the polynomial
minus an interval enclosure of exp at 512 midpoints, order 13, explicit
remainder.

2.4 *Threshold (S4).* T/2^64 = ccs * exp(-x) * (1 + e) - k/2^64 with
|e| <= 2^-50.16 and -1 <= k <= 4, where x is the real argument and the
factor 2^-si is exact for si <= 63; for 64 <= si <= 89 the capped shift is
absorbed in the tail hop below. y >= 1, so `(y << 1) - 1` does not wrap.

2.5 *Table (S5).* P0(z0)/P0(0) = exp(-z0^2/(2 sigma0^2)) (1 + d0(z0)) with
|d0| <= 2^-79.3 ... 2^-7.78 (z0 = 1 ... 18; the large values sit in the far
tail, where the table has few bits).

2.6 *Law (S6).* Because the tail entries are coarse and the shift is capped,
this method obtains a small no-cut Rényi bound at order 255 only for the lower buckets (i below about 0.7068). The general
statement uses one statistical hop: M is the law with the true weights for
z0 < zc and ideal Gaussian weights for z0 >= zc (cut zc in 14..19 chosen per
bucket of i; 64 buckets). Then, uniformly in r and i,

    SD(P, M) <= 2^-110.70,   R_255(M ‖ D_{Z, 1/i, r}) <= 1 + 2^-81.61,
    alpha = 513:  SD <= 2^-83.57,  R_513 <= 1 + 2^-80.24,

where D is the ideal discrete Gaussian on all of Z (the mass outside
{-18..19} is included). 60 laws with exact integer weights are spot-checked numerically against the
uniform bounds. Here 1/i is the *computed* sigma and r the *computed*
center: errors of those two inputs are sections 3-4, not this section.

Independence of fresh streams is A2. Section 2 alone does not give a
composed statement; see ASSURANCE.md §3. As
arithmetic only: 2^-81.61 <= 1/(4N) holds for N <= 2^79, and N calls add
N * 2^-110.70 statistical distance.

## 3. Range theorem for the guarded signer (`proofs/ranges.py`)

Run-time hypotheses (the guards in `src/sampler.rs`, `src/core_sign.rs`):

- G1 every Gram-FFT value has integer part in [512, 2^18);
- G2 every Schur complement from `LDL_fft` has integer part there;
- G3 each component of the mixed-term FFT is at most 32 times the Gram value
  at that root;
- G4 leaf metric in [6328, 16823), inverse sigma in [ISIGMA_LO, ISIGMA_HI];
- G5 |floor(center)| <= 32747 at every leaf;

and from key decoding: |f|^2 + |g|^2 <= 16822, |F_i|, |G_i| <= 127, exact
NTRU equation.

**Claim.** For every key, message and sequence of sampled integers, up to
the first guard that trips: every Q32.64 add, subtract, multiply and shift
on the signing path has a mathematical result below 2^30 in magnitude (the
format holds 2^31), every `div_spec` has a positive divisor and a quotient
below 2^30, every `sqrt_spec` operand is in its specified interval, the
Bernoulli argument is in the domain of section 2, and every sampled integer
fits its `i16` slot (32747 + 19 <= 32767).

3.1 Primitives: A3.

3.2 Key FFTs. Gram coefficients are <= 16822 in magnitude (Cauchy-Schwarz),
mixed coefficients <= 527101. Gram: triangle-inequality propagation through
`integer_selfadj` with the stored constants gives <= 449,543,497. Mixed
term: the linear form held by every slot/product at every stage has l1 norm
<= 325.949, so every intermediate is <= 343,615,352. Both < 2^30.

3.3 Split and LDL. The mean a0 of two guarded metrics is in range;
|b1| <= 2*IRNJ*a0. The divisor THETA*a0 >= 1.506e-4 * 512 > 0.07; the
stored quotient satisfies |e| <= 81.49 and |e*b1| <= 1.000001 a0 < 2^19. The
multiplier of `mul_iXadj_fft` has modulus |L_fx| <= 1 + 2^-48.98 at every
node (exactly: |L| <= 1). The right leaf quotient q^2/a <= 294,961.

3.4 History-dependent values. Let nu be the Euclidean norm in the
normalization where split/merge are isometries. A leaf residual is at most
19 per coordinate whatever the target; the recursion
nbar_k = sqrt((nbar_{k-1}(1+|L|) + m)^2 + nbar_{k-1}^2) + m' gives an
any-history root residual norm <= 16,794, hence with G3 a left-tree target
norm <= 760,002. Every split, product, update and merge is then
<= 48,640,066 < 2^30.

3.5 What the guards mean. G1-G4 are key-only. `proofs/keycert.py` checks
them directly for each key it certifies. For certificate-accepted keys in
general they follow from the exact bounds [q/16, 16q], [q^2/16822, 16822]
and |B| <= 24 D *together with* the C workstream's fixed-point tree
derivation (`../c/NUMERICS.md`, reviewable, not machine-checked): conditional.
G5 is history-dependent. The coarse G1-G4 argument does **not establish** G5: the any-history
bound on a left leaf center is 773,567 in general and 25,944-46,887 for
the certified test keys, while the largest |center| in the 24 traces is
42.3. In exact Falcon large centers have negligible probability (the
paper's Lemma 12 is probabilistic); this alone says nothing about reachability. ASSURANCE.md derives a stronger bound using Q8 and the concrete sampler’s finite support.

**Deviation to review jointly.** Where the pinned C would continue (wrapping
the `int16_t` store on a G5 state, or computing on out-of-domain operands
on a G1-G4 state), this crate fails closed: G5 rejects the attempt and moves
to the next retry counter; G1-G4 end the call with `SignError::Range`. On
every state where no guard trips the bytes are those of C (all differential
gates unchanged). On guard states the outputs can differ from C; none was
observed. Keeping byte equivalence there requires the C workstream to adopt
the same guards (or both to agree to remove them); this is a proposal, not
an agreed change of C512-Q8-v1.

## 4. Per-key, all-history center and sigma errors (`proofs/keycert.py`)

For one key, the key-only part of the signer (both FFTs, top reciprocals,
both trees to the 1024 inverse sigmas) is evaluated twice: with the integer
model (the values Rust computes) and over the exact graph (stored global inverse-sigma constant) in interval
arithmetic. This yields rigorous per-key enclosures of: each relative sigma
error; at every node sup|L|, sup|L_fx| and sup|L_fx - L|; at the top
sup|B/D| and its fixed-point error. No primitive error lemma is used.

History-dependent errors are then bounded by a recursion over the tree.
For a node with child bounds (A, B, rho), meaning "the l2 norm of the leaf
center errors below is <= A*nu(E) + B and the returned residual has error E
plus at most rho", where E is the error of the incoming target:

    kappa = s0 + |L|(s1 + rho_1) + nbar_1 * sup|L_fx - L| + m
    A  = spectral norm of [[A_1, 0], [A_0 |L|, A_0]]
    B  = sqrt((A_1 s1 + B_1)^2 + (A_0 kappa + B_0)^2)
    rho = sqrt((s0 + rho_0)^2 + (s1 + rho_1)^2) + m'

s0, s1 (split), m (three roundings of the L product), m' (merge) are the
local rounding terms, each a small multiple of u times the any-history
norms of section 3.4 computed with this key's multipliers. The term u1*L is
added to t0 and subtracted after the second child, both exactly, so its
error does not enter the residual: errors do not compound through merges.
Leaves contribute the deferred-offset error 6144 * |IQ - 1/q|. The left
root receives E = (B/D)(right residual error) + (right residual)(error of
B/D) + top rounding.

Result (worst over the 512-key public corpus; 24-key corpora are similar):
for every message, challenge and history on which no guard trips,

    l2 over 1024 centers <= 2^-31.88  (also bounds each center; RMS <= 2^-36.88)
    relative sigma error: max <= 2^-55.29, RMS <= 2^-57.37
    left-tree amplification A <= 5.502, sup|L| <= 0.971986, sup|B/D| <= 22.08

The recorded histories (`proofs/replay.py`, bit-exact with the Rust and C
traces) have RMS <= 2^-46.54: the bound is about 2^10 loose.

**Limits.** (i) Per key: keygen does not run this certificate, and this per-key
recursion alone does not quantify over untested keys. For a uniform bound
from Q8 without changing keygen, see ASSURANCE.md §2. (ii) The
recursion is a hand derivation evaluated exactly; it needs independent
review. Its only empirical cross-check is that the 24 replayed histories lie
below it. (iii) A1. (iv) Arithmetic only, not a claim: ignoring the O(.)
factors of Theorem 2 of ePrint 2026/1531, alpha*Dt^2/2 <= 1/(4N) at
Dt = 2^-36.88, alpha = 255, N = 2^10 Qs would hold up to Qs about 2^54; the
measured 2^-46.54 is not a bound and gives no budget.

## 5. Open gates at the baseline (see ASSURANCE.md for review)

1. A1 (exact graph = reference ffSampling) and independent review of
   sections 2-4 and of the scripts.
2. A center bound uniform over accepted keys (or a keygen-time certificate),
   and a decision on the guard deviation of 3.5 in both implementations.
3. Composition of the sampler bound with the center/sigma bounds into a
   security statement with explicit constants; no query budget is claimed.
4. A proof (not a differential test) that the Rust code equals the models;
   A3 inside `div_spec`/`sqrt_spec`.
5. Timing/leakage, guaranteed erasure, hardware and stack qualification
   (README).
