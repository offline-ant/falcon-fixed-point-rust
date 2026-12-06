# All-key accuracy and the output comparison

Fix a valid C512-Q8-v1 key, the correct modular inputs and any challenge. Compare the Q32.64 model
with exact ffSampling at the **same preceding integers**, not by running both with the same coins. On
every path through the 1024 draws using the finite proposal offsets:

- The vector of full center errors has ℓ₂ norm `<2^-26` (RMS `<2^-31`). At every leaf
  `|i_fx/i_exact − 1| < 2^-43` for inverse standard deviation `i`, including rounding of the global
  parameter.
- The fixed center floor has magnitude ≤25,780. All five
  [range guards](NUMERICS.md#3-range-theorem-for-the-guarded-signer) hold in the model; no additional
  key filter is needed.

These are hand derivations with [checked inequalities](proofs/README.md), not measurements or a
refinement theorem for Rust. Sections 1–2 are deterministic.
[Section 3](#3-output-events-under-fresh-ideal-streams) adds randomness to compare returned signatures
**and failures**, not time or forgery probabilities.

## 1. Identifying the exact graph

The reference is Algorithms 7–8 of
[de Almeida Braga, Fouque, Lachguel & Prest](https://ddealmei.github.io/assets/pdf/papers/2026-crypto-falcon_fxp.pdf),
extended paper SHA-256 `f9bd6b64f3a0f030e8970e999356a93ec3df436c4872371a64d4a88b0410c7dd`. Write `ν²`
for the **average** squared modulus at packed roots, equal by Parseval to the sum of squared
coefficients.

**Embeddings.** At degree `n=2^k`, slot `j` evaluates at `exp(iπ(4 rev_{k−1}(j)+1)/n)`, one root per
conjugate pair. For the degree-512 input FFT, [embeddings.py](proofs/embeddings.py) checks every
self-adjoint basis column in `Z[Z]/(Z^512+1)`: at frequency `f`, column `b>0` gives `Z^(fb)+Z^(−fb)`
and column zero gives 1. Undoing seven real merges multiplies differences by the signed `2 cos`
reciprocal of RNJ. The missing halves give a common denominator 128. Compare these polynomials exactly
with the integral prefix and the `√2` butterfly (`Z^128+Z^-128`); the defining square root in
`graph.py` selects the signed cosine.

For mixed input `c`, transform the first halves of `c+adj(c)` and `−X^256(c−adj(c))`. Since `X^256=i`
at every packed root, halving gives the real and imaginary parts with their signs. Separately,
enclosing each stored-table linear column with a roundoff radius per butterfly gives absolute error
`<2^-37` for the Gram value D and `<2^-31` per mixed component *before halving* for the bounded
coefficients. Interval overlap is not the algebraic identity check.

**Split and shear.** At parent roots `w,−w`, write `Y=w²`. Split a polynomial into `(p(w)+p(−w))/2`
and `(p(w)−p(−w))/(2w)`; merge inverts the split. The phase check includes odd-index quarter turns.
For positive metrics `x,y`, set `m=(x+y)/2`, `H=xy/m`, `h=(x−y)/(x+y)`. Completing the square gives

    (x|v0+w v1|² + y|v0−w v1|²)/2 = m|v0+w h v1|² + H|v1|².

The code forms `b1=(x−y) cos(arg w)` (IRNJ magnitude, parity sign), `θ=|1+Y|²`, `e=b1/(θ m)` including
the `k=2` half quotient. Then `m−e*b1=H`. The **actual multiplier** is `bt*(1−i MU)=e*(1+Y)=w h`,
since `MU=−Im(Y)/(1+Re(Y))`; it is not the stored real quotient `e`. Replacing `x,y` by `q²/x,q²/y`
exchanges the means for `q²/H,q²/m` and negates `h`. This proves the swap/negate recursion down to the
reciprocal leaf. Degree two evaluates at `i`, drawing real then imaginary with independent ideal draws
at the scalar metric.

**Targets and order.** The basis rows `(g,−f),(G,−F)` give first Gram diagonal `D=|f|²+|g|²`, lower
off-diagonal `B=F adj(f)+G adj(g)`, and determinant `q²` by NTRU. The right metric is `q²/D`; its
residual updates the left target through `B/D`. Splits select even/odd coefficient subsequences. Eight
odd-first choices select the low eight index bits first, reversing a counter descending from 255;
base-pair indices differ by 256. Adding `center(−cF mod q)/q` and `center(cf mod q)/q` at those
indices supplies precisely the deferred coefficients.

The odd child returns target minus chosen polynomial. Add its update to the even target, then subtract
the same update before merging: the parent returns original target minus merged integer polynomial.
Induction gives the reference conditional centers; removing an integer part from the original target
translates the sample by the same polynomial (Algorithm 7/Lemma 9). The exact leaf width is global
analytic sigma divided by the square root of the metric. These identities do not license reassociation
of rounded operations.

## 2. Uniform rounding and guard reachability

**Inputs.** Each rounded Q24 sine/cosine contributes at most half a unit of table error. For 512
signed bytes the component sum error is ≤`512*128/2=32768` Q24 units. The
[certificate](src/certificate.rs) rounds magnitude endpoints outward to Q8 before squaring. At every
root its tests imply `q/16 ≤ D ≤ 16q`, `|F|,|G| ≤ 3500` and `|B| ≤ 24D` by Cauchy–Schwarz at the same
embedding: `|B|² ≤ D(|F|²+|G|²) ≤ 576 D²`. The primal norm and sum of reciprocal ceilings bound the
averages of D and `q²/D` by 16822. Import also checks small coefficients and NTRU; `q=12289`.

Both means are monotone and homogeneous, and `H≤m`. All exact subtree metrics stay in `[q/16,16q]`.
Iterating only harmonic (only arithmetic) branches lower-bounds (upper-bounds) every leaf by the
global corresponding mean. Thus `[q²/16822,16822]` contains every leaf including its reciprocal
partner, **not every divisor**.

### Key-only roundoff

[uniform.py](proofs/uniform.py) starts with relative metric error `ρ=2^-37/(q/16)`, `u=2^-64`. At each
depth first work relative to the **represented** `x,y`, checking from `ρ` that both lie in
`[767,196626]`. Set `a=2 sup IRNJ_exact`, `t=inf θ_exact`, `tf=θ_fx`, `b=a/t`. In units of `m` the
`b1` error is at most `v`; in units of `θm` the divisor error is at most `s`:

    v = 2|IRNJ_fx − IRNJ_exact| + u/(2·767)
    s = (|tf−θ| + (tf+1)u/(2·767))/t.

The mean floors by at most half an ulp; the product rounds. The exact quotient magnitude is ≤`b`;
operand perturbation costs `δ=(v/t+b*s)/(1−s)`. Add the
[division error](#4-primitives-and-correspondence), giving `de=δ+(6(b+δ)+4)u`. When division precedes
the half at `k=2`, the additive cost after halving is at most `(6|quotient/2|+2.5)u`, covered here.

The Schur complement error in units of `m` is ≤`u/767+de*(a+v)+b*v`. Convert to relative error using
`m/H=(x/y+1)²/(4x/y)<65`. With `rel` bounding errors of both means, homogeneity propagates both signs
via `ρ'=(1+ρ)(1+rel)−1`.

For the conditional multiplier, bound error in `bt` by `(de*tf+b*|tf−θ|)/2+3u/4`. Multiply by
`sqrt(1+MU_fx²)` and include the MU constant error on exact `bt`. The parent perturbation of `h` adds
at most `2ρ/(1−ρ)`. The resulting `dl[k]` bounds the **complex difference** at every slot. Eight
levels, reciprocal leaf, sqrt and rescaling give computed leaves inside the guards and relative
inverse-sigma error `<2^-43`. This includes the global inverse's half-ulp error from the
[analytic parameter check](evidence/astra-parameters.txt) (Machin/atan, log series and isqrt).

At the top the ratio perturbation before reciprocal rounding is ≤`(|δB|+24|δD|)/767`; normalizing the
numerator 1 loses no bits. The effective ratio error `dg` adds reciprocal error times `sup |B_fx|`.
Product roundoff `rtop` includes half an ulp in each component times `sup |B_fx|` and at most
`sqrt(1²+1.5²)u` for the complex multiply. These FFT bounds imply G3 without assuming it.

### History-dependent roundoff

Start with a **virtual walk** with no center guard and unbounded integer sample slots. At each
coordinate allow *every* offset `−18..19` from the fixed center floor. Each leaf residual coordinate
has magnitude ≤19;
the written slot is not read again during the walk. The
[coarse range recursion](NUMERICS.md#3-range-theorem-for-the-guarded-signer) uses the residual, not
the i16 store; its center bound suffices for i32 arithmetic. This avoids assuming the conclusion about
storage.

Split and merge are isometries to/from the direct sum of child norms. For target norm `T`, each split
child has error at most `s=T*u+2u`: twiddle error ≤`u`, products and halves cost ≤`u` per real
coordinate. With `L_fx=bt_fx(1−i MU_fx)` the extra product error `mₑ≤(|bt_fx|+1)u/√2<2u`; merge costs
`m′=√2 u+u ν(v1_fx)`. The triangle recursion for fixed residuals gives bounds `n[k]`, then for targets
`T<500000`, with headroom for intermediate products before cancellation.

For incoming target error `E` excluding offsets, bound leaf-center error norm by `A ν(E)+Bₑ`. Write
returned residual error as **E plus** a vector of norm ≤`r`. Initially `A=1`, `Bₑ=r=√2·6144·|IQ−1/q|`;
multiplying this constant by an integer is exact. With a uniform split allowance `s`, one level gives:

    κ = 2s + r + n[k−1] dl[k] + 2u
    Bₑ′ = sqrt((A s+Bₑ)² + (A κ+Bₑ)²)
    A′ ≤ min(5, A(1+√5)/2)
    r′ ≤ √2 (s+r) + m′.

The odd child adds at most `A s+Bₑ`, the even child `A κ+Bₑ`: use exact `|L|≤1` on input error and
fixed odd residual on multiplier error. The shear `[1,0;1,1]` has norm `(1+√5)/2`. With integers held
fixed the **linear part alone** preserves weighted energy by §1, capping its unweighted norm by
`sqrt(16q/(q²/16822))<5`. This does not cap `Bₑ`. Subtracting back the *identical represented update*
explains the absence of its error in `r′`.

### From energy to the integer store

The right root has `E=0`; at the left root `ν(E)≤24r+dg*n[9]+rtop`. Combining both halves already
gives center ℓ₂ `<2^-19`. Each **exact** innovation (conditional center minus the same integer) thus
has magnitude <20. By §1 each half-tree has energy at most `K²=20²·512·16822`. The right residual norm
is ≤`K sqrt(16q)/q` and its contribution to the left target is at most

    K sup |B|/(q sqrt(D)) ≤ K·3500 sqrt(2)/q.

This uses right `q²/D` energy and the bound on F,G at the **same embedding**. Left residual norm is
≤`K sqrt(16/q)`. Each integer coefficient is bounded by `1/2+max(right_norm, update_norm+left_norm)`;
adding 20 covers the fixed floor. The result ≤25,780 is below the guard 32,747. By induction the
guarded walk agrees with the virtual walk. Replace `n[9]` at the top by `right_norm+r` to obtain ℓ₂
`<2^-26`. Every prefix extends to such a path; no deterministic bound on arbitrary integers of an
unbounded ideal Gaussian follows.

## 3. Output events under fresh ideal streams

Fix a generated admitted key. At a leaf let P be the concrete **integer output** law, M the supported
order-255 midpoint law and Q the Gaussian on all integers at the computed parameters
([single-leaf proof](NUMERICS.md#2-the-concrete-integer-sampler)). Let S use exact same-history
parameters. Use natural logs and multiplicative Rényi divergence
`R_a(P||Q)=(Σ P^a Q^(1−a))^(1/(a−1))`.

**One prefix.** Cauchy–Schwarz under Q on `(M/Q)^127 (Q/S)^126` gives

    log R127(M||S) ≤ (253/252) log R254(M||Q) + log R253(Q||S).

By monotonicity and `log(1+x)≤x` the first log is `<2^-81`. For the second put `X=z−c` about the
computed center, `d=c−c_exact`, `i,j` the computed and exact inverse widths, `ds=2^-43`. The
unnormalized log weight ratio is `v X²+j²dX+const`, `v=(j²−i²)/2`, `|v|<2ds`. For unnormalized weights
`q₀,p₀` of Q,S define `F(t)=log Σ q₀^(1+t) p₀^(−t)`. On `−1≤t≤252` the tilt has precision `i²−2tv` in
`[1/4,1]` and center within 1 of `c` (`|d|<2^-26`, `j<1`).

Absolute convergence permits differentiating twice: `F″` is the variance of the log weight ratio. In
annulus `[k,k+1)` about the tilted center there are at most two integers with `|X|<k+2` and weight
≤`exp(−k²/8)`. Nearest-integer mass lower-bounds the normalizer by 1/2.
[composition.py](proofs/composition.py) sums through 31 and bounds the rest geometrically, giving
`E X²<160`, `E X⁴<3200`. Hence

    F″ ≤ 320 d² + 25600 ds²
    log R253(Q||S) = (F(252)−F(0))/252 − (F(0)−F(−1)) ≤ (253/2) sup F″.

**Adaptive calls.** Allow at most `Qs` calls, messages chosen using prior outputs but otherwise
independently of private draws. Both signers use fresh independent attempt streams, the same
nonce/challenge law and the same final acceptance/codec, including failure after 27 attempts. Pad
stopped steps. At each prefix normalize `M^127 S^(−126)` to a kernel. The global moment is the
expectation, under those kernels, of the product of their local normalization factors. Only *finite
offsets* occur on those paths, so the pathwise sum `Σ d² < 2^-52` per attempt applies. No independence
of centers or mean retry estimate is needed.

Count at most 1024 scalar outputs per attempt, not 1024 proposals. Summing local TV bounds costs at
most `27648 Qs · 2^-110` for P to M. The moment bound for M to S costs `log R127 < Qs · 2^-31`.
Postprocessing these stopped histories yields the returned bytes or failure. For transcript event `E`
with exact-comparator probability `p`,
Hölder gives

    Pr_concrete(E) ≤ 27648 Qs · 2^-110 + (exp(Qs · 2^-31) p)^(126/127).

Take the minimum with 1. This is a one-way comparison; even the additive allowance is about `2^-95`
per call. It does not estimate `p` or authorize a number of signing queries.

**Which exact comparator?** Initially `p` uses exact ffSampling with the profile's modular
reconstruction extended to arbitrary integers, not i16 wrapping. On M paths the store bound justifies
that comparison. For true integer coordinates substitute `p_true + 27 Qs · 2^-958` for `p`, keeping
the same nonce, norm, infinity, encoding and retry rules. To see the cost:

1. The true pair `s=(tfrac−z) basis` is integral with `s0+s1*h=c mod q`. Step 5's reconstruction gives
   the second coordinate **modulo** `q'=18433` since `3q ≡ 1 mod q′`. If all true coefficients have
   magnitude <6144 the lifts agree.
2. Write `s=Ae` in terms of the exact 1024 leaf innovations. Inverting the triangular updates and
   merges gives `AᵀA=diag(leaf metrics)` for all real `e`, including the top LDL. Since A is square
   and nonsingular, each row satisfies `Σ Aji² sigma_i² = sigma_global²`.
3. For each conditional leaf with `sigma_i>1`, complete the square about its parameter center. The
   centered MGF at `t` is at most `K exp(t² sigma_i²/2)`. Poisson summation on Z bounds the normalizer
   at every shift, divided by `sqrt(2π)*sigma_i`, within `x=2 exp(−18)/(1−exp(−18))` of 1 (`π>3`);
   `K=(1+x)/(1−x)`. Iterate conditional MGFs: `K^1024<2`. Two-sided Chernoff at 6144 and a union over
   1024 rows give `<2^-958` per exact attempt using `sigma_global<166`.

This is an alias *probability*, not equality of unrestricted integer intermediates. Other acceptance
rules or Algorithm 7's retry schedule need another comparison. Filtered-key hardness and concrete
private-XOF/PRF hops are open. Repeats with deterministic draws are not fresh calls;
[the work experiment](ISOCHRONOUS.md#experiment) specifies replay semantics separately.

## 4. Primitives and correspondence

**Product.** [Product.lean](proofs/Product.lean) expands `(ah*U+al)*(bh*U+bl)` with `U=2^64`, adds
`U/2` and divides by U. Reducing the integral product by a multiple of `2^32` preserves the low 96
bits. Rx words implement the floor/fraction split even when negative. Fractional product plus half
fits u128; even the unreduced sum fits i128 (integral contribution magnitude ≤`2^126`, cross terms
≤`2^95` each). Add/subtract/negate and narrowing implement modular integers. Right shift floors; left
shift retains low 96 bits. Audit checks reversibility *before* narrowing (`046899b`, regression where
the old intermediate was zero). See
[32-bit column recombination](qualification/division.md#arithmetic-that-must-not-change) for
`48049f6`.

**Division.** For `b≥1`, integer leading-word bit length puts floored normalized `b′` in `[1/2,1)`;
the second shift is zero. For `0<b<1` the right shift is zero and fraction clz scales both operands
exactly. In the first case each normalization error is `<u`, so quotient perturbation is
≤`2(1+|a/b|)u`. For `|a/b|<2^30` the normalized numerator magnitude is `<2^30+1`.

The reciprocal polynomial's initial residual magnitude is ≤1/17 before rounding (quadratic extrema at
endpoints and 3/4), <0.06 after. With `e=1−b′x` the ideal next residual is `e²`. Rounding `b′x` and
the correction product adds ≤`(b′|x|+b′)u/2 ≤ (2+|e|)u/2`. [primitives.py](proofs/primitives.py)
bounds five steps and the final rounded product: total absolute error `<(6|a/b|+4)u`. Iterates stay
between 0 and 2.12. This is not a fixed few ulps for every quotient.

**Square root.** For `6327<a<16823` set `b=floor_Q(a/4096)`, `e=1−bx²`. The seed gives `|e|<0.69`.
Ideal `g=x(3−bx²)/2` has residual `(3+e)e²/4` and `0<g≤1/sqrt(b)<.81`. For `0<x<1`, rounding x²,
multiplication by b, halving and final product perturb g by at most `(b/4+1/4+1/2+1/2)u<3u`. Ideal
residual <1/2 keeps `g>3u`; the fractional extraction loses no integer bit. Eight iterations with
residual perturbation `3bu(2*.81+3u)` give `|e|<33u`. Divide by `sqrt(b)(1+sqrt(b)x)>2` for
inverse-root error. Flooring b costs `<u` by the derivative for `b>1.5`. The shift `xf>>6` **before**
the last product costs `<a*u` in the returned sqrt. Including final rounding gives absolute error
`<32768u`.

**Scope of correspondence.** The iteration counts, constants and rounded order can be matched from
[rx.rs](src/rx.rs) to [fxmodel.py](proofs/fxmodel.py); the quotient headroom check uses represented
operands. In the CDT, each 24-bit subtraction propagates the strict-less-than borrow; the top
difference including borrow fits signed 32 bits. `mulhi` splits inputs at 32 bits and propagates the
middle carry; partial sum `ad` fits u64 and the four returned terms sum to the high half. FFT tables
are read from source, not fitted to traces.

In-place split consumes each pair before overwriting its first slot; compaction reads `2*i` ahead of
`i`. Parent scratch preserves the unused metric and L during the first child, copies them to child
scratch before storing the odd residual, and retains delta across the second call. `noout` elides only
the unused inverse update/merge; the right root uses an implicit zero target and both walks reset the
index. These are source arguments, not a machine-checked loop simulation. Neither integer lemmas nor
trace agreement prove Rust refinement, SHAKE/NTT/keygen, injected backend semantics, compiler behavior
or machine cost.

**Review record.** The Astra follow-up to Fable's numerical analysis used `046899b` (scratch/audit),
`a056a47` (embedding, primitive and uniform checks), `152e3b4` (composition and outward-rounded
reports) and `8a09a3e` (WASM probe/oracle flags). See
[reviewed proof output](evidence/astra-proofs.txt), [parameter check](evidence/astra-parameters.txt)
and [reproduction guide](proofs/README.md). No corpus is an input to the uniform or composition check.
