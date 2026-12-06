# The finite sampler, range guards and per-key accuracy

This analysis starts with the degree-512 Q32.64 graph, `q=12289`, `u=2^-64` (one ulp). It answers
three distinct questions: what law one leaf samples, whether the arithmetic fits its representation,
and what precision can be certified for a given key. The subsequent [all-key argument](ASSURANCE.md)
does not use a corpus.

## 1. Assumptions and evidence

- **A1 — reference.** Compare against the same graph over the reals at the same preceding integers.
  [Exact graph identification](ASSURANCE.md#1-identifying-the-exact-graph) connects this to ffSampling
  with deferred offsets. The per-key comparison here uses the *stored* global inverse sigma; the
  uniform result includes its analytic rounding error.
- **A2 — randomness.** For the leaf law, assume an ideal uniform byte stream. Range and same-history
  error bounds do not assume Gaussian probabilities.
- **A3 — primitives.** Section 3 uses positive divisor and `<2^30` absolute quotient with division
  error `<(6|a/b|+4)u`, and a fractional inverse-root iterate for `6327<a<16823`. The original
  40,000-pair division probe is not a proof; see the
  [Newton derivations](ASSURANCE.md#4-primitives-and-correspondence). Sections 2 and 4 evaluate the
  integer model directly.
- **A4 — correspondence.** The hand proofs reduce to integer/rational and outward-rounded 320-bit
  interval checks, not verification of the Rust program. Pinned vectors, a 155,952-threshold digest
  and [trace replay](tests/README.md#what-the-fixtures-contain) tie model to code on tested inputs.
  See [proof tools](proofs/README.md), [baseline log](evidence/proofs.txt) and
  [reviewed log](evidence/astra-proofs.txt).

## 2. The concrete integer sampler

Fix a 64-bit fractional center `r` and representable inverse sigma `i`: in ulps its integer lies
between `floor(0.5716/u)` and `floor(0.78257/u)` inclusive. [samplerz.py](proofs/samplerz.py) reads
both guards from Rust. In each proposal one bit chooses the sign, the other 79 select magnitude `m`
with probability `P0[m]/2^79`. The positive CDT differences `P0` sum to `2^79`. The resulting offset
`z` is `−m` or `m+1`.

The lazy comparison accepts with exact probability `T/2^64`: a uniform unsigned word below threshold
T, equality rejected. At a logical stopping prefix the uncommitted suffix is fresh. Thus the
**returned** law P on `−18..19` is proportional to `P0[m] T`; its normalizer cancels the sign factor.
For the probability of acceptance **in one proposal**, that factor must stay
([work model](ISOCHRONOUS.md#1-one-proposal-bound-the-unnormalized-mass)).

### Threshold arithmetic (S1 to S5)

1. **Constants.** With `U=2^64` and constant names denoting stored words, `0 < LOG2/U − ln 2 < 0.22u`,
   `0 < 1 − LOG2*INV_LOG2/U² < 0.04u`, `0 < INV_2SQRSIGMA0/U − 1/(2·1.8205²) < 0.19u`. The represented
   scale `ccs=round_Q(SIGMA_MIN*i)` (SIGMA_MIN in real units) lies in `[1/2,1)`.
2. **Argument.** For `sigma0=1.8205`, the real argument is `x=(z−r)² i²/2 − m²/(2 sigma0²)`. With
   `|z−r|≤19` and the stored products/halving, `|x_fx−x|≤334u`, `0≤x_fx<62`. For `m≥1`,
   `i²/2−1/(2 sigma0²)>0.01`; for `m=0` nonnegative products round nonnegative. Put `X=x_fx/u`,
   `si=floor(round(X*INV_LOG2/U)/U)`. The integer remainder `X−si*LOG2` lies in `[0, LOG2+2]` and
   `si≤89`. [Reduction.lean](proofs/Reduction.lean) checks the remainder inequality. Fraction
   extraction is not wrapping a negative value.
3. **Polynomial.** On `[0,(LOG2+2)u]` the stored degree-12 FACCT polynomial including twelve Horner
   floors approximates `exp(−x)` to `2^-51.20`. All Horner values stay positive. Enclose the Taylor
   coefficients of the difference at 512 midpoints, through degree 12 with explicit order-13
   remainder; accumulate the floors geometrically.
4. **Threshold.** For `si≤63`, `T/U = ccs exp(−x)(1+e) − k/U`, `|e|≤2^-50.16`, `−1≤k≤4`. The relative
   term includes argument error, `si*|LOG2/U−ln 2|` and polynomial error divided by the minimum
   reduced exponential. Scaled high product, subtract-one and flooring of the shift cost at most four
   threshold units; `y≥1` before `(y<<1)−1`. For `64≤si≤89`, the capped shift gives T of 0 or 1 and
   the ideal scaled weight is below two threshold units. Use the **absolute** allowance there, not a
   relative tail guarantee.
5. **CDT.** `P0[m]/P0[0] = exp(−m²/(2 sigma0²))(1+d0[m])`. The per-entry upper bounds on `|d0|` range
   from `2^-79.32` at `m=1` to `2^-7.78` at `m=18`; the coarse entries are in the tail.

### Normalized output law (S6)

For each of 64 width buckets choose a cut `zc`. Inside the 38-point support keep `P0[m] T` for
`m<zc`; for `m≥zc` use `P0[0] U ccs exp(−i²(z−r)²/2)` with the same rounded `ccs`. Normalize to obtain M.
Divide the sum of absolute tail-weight differences by a lower bound on real weight (`z=0,1` suffice)
to bound total variation, `TV(P,M)`.

For the bulk, condition the ideal Gaussian Q at `(r,1/i)` on that support. Write V for the relative
weight perturbation, zero on the replaced tail. Bucket extrema and `(x+y)²≤2(x²+y²)` give `E V²≤s2`.
Then `|E V|≤√s2`; the normalized density perturbation has variance ≤`s2/(1−√s2)²`. Taylor-bound
`(1+t)^α` using the tabulated maximum `t` and take its `(α−1)`th root by concavity. Removing support
conditioning costs at most `1/(1−τ)` in multiplicative Rényi divergence, where τ bounds the missing
ideal tail. The second moment, not a uniform relative tail error, gives the bound.

| Order α | `TV(P,M)` at most | `Rα(M‖Q)−1` at most | Cuts |
|---|---:|---:|---|
| 255 | `2^-110.70` | `2^-81.61` | 15–19 |
| 513 | `2^-83.57` | `2^-80.24` | 14–19 |

These policies target `Rα−1≤2^-80` in every bucket. Without a cut the method only bounds order 255
below `i≈0.7068` (41/64 buckets); this does **not** mean infinite divergence elsewhere. The 60 Decimal
spot checks use the looser order-255 `2^-76` policy, not the policy used in
[adaptive composition](ASSURANCE.md#3-output-events-under-fresh-ideal-streams). They are not the
uniform proof.

## 3. Range theorem for the guarded signer

[The range checker](proofs/ranges.py) assumes valid decoded inputs: `|f_i|,|g_i|≤31`,
`|F_i|,|G_i|≤127`, `‖f‖²+‖g‖²≤16822` and the NTRU relation. Challenge-derived offsets use
centered residues modulo q. At each leaf the sample is its center floor plus an offset in `−18..19`.
The run-time hypotheses are:

| Guard | Condition |
|---|---|
| G1, G2 | Every Gram-FFT metric and Schur complement has floor in `[512,2^18)`. |
| G3 | Both mixed-FFT component magnitudes are ≤32 times D at that root. |
| G4 | Leaf metric in `[6328,16823)`, inverse sigma inside the inclusive integer guard of §2. |
| G5 | Leaf center floor between −32747 and 32747 inclusive. |

Up to the first guard failure, the graph’s Q32.64 adds, subtracts, multiplies and shifts give
magnitudes `<2^30`, inside the signed range. Division has a positive divisor and `|a/b|<2^30`; sqrt
and Bernoulli arguments lie in their specified domains.
The sampled integer fits i16 (`−32747−18≥−32768`, `32747+19≤32767`). This is not a claim that
intermediate *scaled word products* fit 32 bits.

- **3.1 Primitives:** use A3.
- **3.2 Key FFTs:** Gram coefficient magnitude ≤16822 by Cauchy–Schwarz, mixed coefficient magnitude
  ≤527101. Triangle propagation through `integer_selfadj` bounds Gram intermediates by 449,543,497.
  Each mixed linear form has ℓ₁ norm ≤325.949; including rounding gives ≤343,615,352.
- **3.3 Split and LDL:** the mean `a0` stays in range, `|b1|≤2 IRNJ a0` up to product rounding.
  `THETA*a0>0.07`; `|e|≤81.49`, `|e*b1|≤1.000001 a0<2^19`. The effective multiplier of `mul_iXadj_fft`
  has `|L_fx|≤1+2^-48.98` (`|L|≤1` exactly). The general right leaf quotient is ≤294,961: use the
  **ceiling** of `q²/512`, not integer truncation.
- **3.4 Residuals:** in the isometric split norm `ν`, each leaf coordinate's residual is ≤19. With
  product/merge roundoff `m,m′`, the recurrence `n[k]=sqrt((n[k−1](1+|L_fx|)+m)²+n[k−1]²)+m′` gives
  root residual norm ≤16,794. With G3 the left target norm is ≤760,002 and each history-dependent
  intermediate ≤48,640,066.

### Guard transitions

G1–G4 are key-only; the per-key checker can test them directly. The coarse G1–G4 argument does **not**
prove G5: its general left-center bound is 773,567; per-key estimates reach 46,887, and the largest
observed magnitude in 24 traces was 42.3. A small Gaussian tail probability is not unreachability.
[The Q8 energy argument](ASSURANCE.md#2-uniform-rounding-and-guard-reachability) discharges all five
guards for valid admitted model inputs and finite offsets.

Off that domain the distinction matters. Where pinned C would continue on wrapped or out-of-domain
values, Rust returns `SignError::Range` for G1–G4 or retries for G5. No differential input exercised
such a divergence. The two workstreams have not agreed to change C's behavior.

## 4. Per-key all-history analysis

[keycert.py](proofs/keycert.py) evaluates the key-only graph twice: as integers and with exact-real
interval enclosures (stored global inverse-sigma constant). This encloses each relative inverse-width
error, `sup|L|`, `sup|L_fx|`, `sup|L_fx−L|`, and the top `B/D` and its error without a primitive error
lemma.

For incoming target error `E`, a child triple `(A,B,ρ)` bounds leaf-center error norm by `A ν(E)+B`
and returned residual error by **E plus** a vector of norm ≤`ρ`. For odd child 1 and even child 0 use:

    κ = s0 + |L|(s1+ρ1) + n1 sup|L_fx−L| + m
    A = spectral norm of [[A1, 0], [A0 |L|, A0]]
    B = sqrt((A1 s1+B1)² + (A0 κ+B0)²)
    ρ = sqrt((s0+ρ0)² + (s1+ρ1)²) + m′.

Here `s0,s1` bound split rounding, `m` the three product roundings, `m′` the merge, all using §3.4
with this key's multipliers. The exact addition then subtraction of the represented update cancels its
error in the returned residual. Each leaf coordinate has deferred-offset error ≤`6144 |IQ−1/q|`;
left-root input error is
`(B/D)*(right residual error) + (fixed right residual)*(B/D error) + top rounding` (B/D here denotes
the root multiplier).

For the overlapping 512-key, 24-matrix-key and 24-trace-key corpora, on every challenge and finite
history where no guard trips: center ℓ₂ ≤`2^-31.88`, RMS ≤`2^-36.88`, relative **inverse**-sigma error
max ≤`2^-55.29`, per-key RMS ≤`2^-57.37`. On the 512-key corpus the script reports `A≈5.502`,
`sup|L|≈0.971986`, `sup|B/D|≈22.0782` as the largest computed bounds. Reported upper exponents round
outward (`152e3b4`). Keygen does not run this per-key recursion.

On the 24 *recorded histories*, replay encloses worst per-key RMS center error by `2^-46.54`, max
coordinate by `2^-44.19`, max relative inverse-width error by `2^-56.32`. Observed RMS is neither an
all-history bound nor a query budget.
