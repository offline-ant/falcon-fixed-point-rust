#!/usr/bin/env python3
"""Range theorem for the guarded signer (NUMERICS.md section 3).

Hypotheses checked at run time by the Rust code:
  G1  every Gram FFT value (root metric) has integer part in [512, 2^18);
  G2  every Schur complement produced by LDL_fft has integer part there;
  G3  each component of the mixed FFT is at most 32 times the Gram value;
  G4  leaf metric in (6327, 16823), inverse sigma in [ISIGMA_LO, ISIGMA_HI];
  G5  |floor(center)| <= 32747;
and by key decoding: |f|^2+|g|^2 <= 16822, |F_i|,|G_i| <= 127.

Conclusion checked here by exact rational evaluation of the recursions in
NUMERICS.md 3.2-3.5: for EVERY key, message and sequence of sampled
integers, as long as no guard trips, every Q32.64 addition, subtraction,
multiplication and shift of the signing path has a mathematical result
below 2^30 in magnitude (the format holds 2^31), each div_spec has a
positive divisor and a quotient below 2^30, and each sampled integer fits
i16. Table constants are the stored ones. Standard library only.
"""
import re
import sys
from fractions import Fraction as Fr
from math import ceil

import graph as g
from iv import I, log2_up

U = g.U
u = Fr(1, U)
LIMIT = 1 << 30


def rt(x):
    return I.of(x).sqrt().hif


def check(cond, what):
    if not cond:
        print("FAILED:", what)
        sys.exit(1)


def rust_int(path, name):
    src = (g.ROOT / path).read_text()
    m = re.search(r"const %s: \w+ = ([^;]+);" % name, src)
    return int(eval(m.group(1), {"__builtins__": {}}))


def stored(name, i):
    return Fr(g.C[name][i].fx, U)


def gram_fft_peak(bound):
    """Triangle-inequality magnitude bound of every intermediate of
    integer_selfadj(9) for inputs of magnitude <= bound."""
    logn = 9
    hn, qn = 256, 128
    d = [Fr(bound)] * hn
    peak = Fr(bound)
    for lk in range(logn - 2):
        k = 1 << lk
        dk = 2 * k
        for i in range(hn - dk, 0, -dk):
            for j in range(i, i + k):
                d[j + k] = d[j + k] + d[j - k]
        for j in range(k, dk):
            d[j] = 2 * d[j]
        peak = max(peak, max(d))
    s2 = Fr(g.C["SQRT2"].fx, U)
    for j in range(qn):
        xz = d[j + qn] * s2 + u
        d[j + qn] = d[j] + xz
        d[j] = d[j] + xz
    peak = max(peak, max(d))
    for lm in range(1, logn - 1):
        k = 1 << (logn - 2 - lm)
        m = 1 << lm
        for j in range(m):
            c = abs(stored("RNJ", m + j))
            for i in range(2 * j * k, 2 * j * k + k):
                xz = d[i + k] * c + u
                d[i + k] = d[i] + xz
                d[i] = d[i] + xz
        peak = max(peak, max(d))
    return peak


def forms_l1():
    """Largest l1 norm of the linear form (over the 256 inputs) held by any
    slot or product at any stage of integer_selfadj(9), with the stored
    constants. Coefficients are integers scaled by 2^-S; every scaled
    product is floored, the accumulated error is bounded separately."""
    S = 256
    logn, hn, qn = 9, 256, 128
    one = 1 << S
    d = [[one if i == j else 0 for i in range(hn)] for j in range(hn)]
    l1 = lambda row: sum(abs(v) for v in row)
    peak = one
    for lk in range(logn - 2):
        k = 1 << lk
        dk = 2 * k
        for i in range(hn - dk, 0, -dk):
            for j in range(i, i + k):
                d[j + k] = [a + b for a, b in zip(d[j + k], d[j - k])]
        for j in range(k, dk):
            d[j] = [2 * a for a in d[j]]
        peak = max(peak, max(l1(r) for r in d))
    err = 0  # per-coefficient error bound, units of 2^-S
    s2 = g.C["SQRT2"].fx
    for j in range(qn):
        xz = [(a * s2) >> 64 for a in d[j + qn]]
        peak = max(peak, l1(xz))
        d[j + qn], d[j] = [a - b for a, b in zip(d[j], xz)], [a + b for a, b in zip(d[j], xz)]
    err = 1
    peak = max(peak, max(l1(r) for r in d))
    for lm in range(1, logn - 1):
        k = 1 << (logn - 2 - lm)
        m = 1 << lm
        cmax = 0
        for j in range(m):
            c = g.C["RNJ"][m + j].fx
            cmax = max(cmax, abs(c))
            for i in range(2 * j * k, 2 * j * k + k):
                xz = [(a * c) >> 64 for a in d[i + k]]
                peak = max(peak, l1(xz))
                d[i + k], d[i] = [a - b for a, b in zip(d[i], xz)], [a + b for a, b in zip(d[i], xz)]
        err = err + (err * ((cmax >> 64) + 1) + 1)
        peak = max(peak, max(l1(r) for r in d))
    # l1 of the true form <= l1 of the scaled form + 256 coefficients * err
    return Fr(peak + 256 * err, one)


def div_probe():
    """Sanity probe (not a proof) of the bound |div_spec(a,b) - a/b| <
    (6|a/b| + 4) ulp derived in ../c/NUMERICS.md (used in NUMERICS.md 3.1)
    on pseudo-random operands covering the signer's normalization shifts."""
    import random
    import fxmodel as fx
    rnd = random.Random(512)
    worst = Fr(0)
    tested = 0
    for _ in range(40000):
        b = rnd.getrandbits(rnd.randrange(50, 84)) | 1          # 2^-14 .. 2^20
        qmag = rnd.randrange(1, 1 << rnd.randrange(1, 30))
        a = rnd.choice((-1, 1)) * min((b * qmag) >> rnd.randrange(0, 8), (1 << 94) - 1)
        if abs(Fr(a, b)) >= (1 << 29):
            continue
        tested += 1
        out = fx.div_spec(a, b)
        err = abs(Fr(out) - Fr(a << 64, b))
        allowed = 6 * abs(Fr(a, b)) + 4
        check(err <= allowed, "div_spec error lemma violated on a probe")
        worst = max(worst, err / allowed)
    print("3.1 div_spec probe: %d of 40000 generated pairs checked within (6|a/b|+4) ulp (largest ratio %.3f)" % (tested, float(worst)))


def main():
    div_probe()
    lo = rust_int("src/sampler.rs", "METRIC_MIN")
    hi = (1 << 18)
    check(rust_int("src/sampler.rs", "CENTER_MAX") == 32747, "CENTER_MAX")
    check(lo == 512, "METRIC_MIN")
    src = (g.ROOT / "src/sampler.rs").read_text()
    check("const METRIC_MAX: i64 = (1 << 18) - 1;" in src, "METRIC_MAX")
    check("let lim = d[i].shl(5).scaled();" in (g.ROOT / "src/core_sign.rs").read_text(), "top ratio 32")

    # --- 3.2 key FFTs --------------------------------------------------------
    gp = gram_fft_peak(16822)
    check(gp < LIMIT, "Gram FFT intermediates")
    l1 = forms_l1()
    # each of the 256 inputs of a half is 2c[0], 2c[256], c[j]-c[n-j] or c[j]+c[n-j]
    cross_in = 2 * 527101
    # rounding: <= 1/2 ulp per multiplication, amplified by later stages (< 2^40)
    rad = u / 2  # sqrt(2) stage
    for lm in range(1, 8):
        c = max(abs(stored("RNJ", i)) for i in range(1 << lm, 2 << lm))
        rad = (1 + c)*rad + u/2
    check(rad < 1, "mixed FFT additive rounding allowance")
    cp = l1 * cross_in + 1
    check(cp < LIMIT, "mixed FFT intermediates")
    print("3.2 key FFTs: Gram intermediates <= %.0f; mixed-term forms have l1 <= %.3f, intermediates <= %.0f"
          % (ceil(gp), ceil(1000*l1)/1000, ceil(cp)))

    # --- 3.3 split and LDL ---------------------------------------------------
    theta_min = min(stored("THETA", i) for i in range(1, 256))
    theta_max = max(stored("THETA", i) for i in range(1, 256))
    check(theta_min * lo - u > Fr(7, 100) and theta_max <= 4, "LDL divisor is positive and below 2^20")
    eps = Fr(1, 1 << 49)
    emax = Fr(0)   # bound of |e| = |L10/(X+1)|
    prod = Fr(0)   # bound of |e*b1| / a0
    lam_g = Fr(0)  # bound of the multiplier modulus |L_fx|
    mu_max = {}
    for k in range(2, 10):  # node level; LDL and mul_iXadj at logn = k-1
        hn = 1 << (k - 2)
        mm = Fr(0)
        for i in range(hn):
            irnj, th, mu = stored("IRNJ", hn + i), stored("THETA", hn + i), stored("MU", hn + i)
            if k == 2:
                # degree 2: e = half(b1/a0); THETA[1] = 2 and MU[1] = -1 exactly
                check(th == 2 and mu == -1, "degree-2 constants")
            q = 2 * irnj / th * (1 + eps) + 8 * u          # |b1/t|
            check(q < LIMIT, "LDL quotient")
            e = q * (1 + 6 * u) + 4 * u                    # after div_spec
            emax = max(emax, e)
            prod = max(prod, e * (2 * irnj * (1 + eps)))   # |e*b1| <= prod * a0
            bt = (e * th + u) / 2 + u
            lam_g = max(lam_g, bt * rt(1 + mu * mu))
            mm = max(mm, abs(mu))
        mu_max[k] = mm
    check(emax < 128 and prod < Fr(1001, 1000), "LDL product e*b1 <= 1.001 a0 < 2^19")
    check(lam_g < Fr(100001, 100000), "|L_fx| <= 1.00001")
    print("3.3 tree: THETA in [%.3e, %.3f]; |e| <= %.3f; |e*b1| <= %.6f a0; |L_fx| <= 1 + %s; quotient q^2/a <= %d"
          % (float(theta_min), float(theta_max), ceil(1000*emax)/1000, ceil(10**6*prod)/10**6, "2^%.2f" % log2_up(lam_g - 1),
             ceil(Fr(g.QQ, lo))))
    check(ceil(Fr(g.QQ, lo)) < LIMIT, "right leaf quotient")

    # --- 3.4 history-dependent values ------------------------------------------
    sq2 = rt(2)
    nbar = {1: 19 * sq2}
    for k in range(2, 10):
        m = 2 * u
        mg = sq2 * u + u * nbar[k - 1]
        nbar[k] = rt((nbar[k - 1] * (1 + lam_g) + m) ** 2 + nbar[k - 1] ** 2) + mg
    gamma_g = 32 * sq2 * (1 + Fr(1, 1 << 40))
    worst = Fr(0)
    for tree, troot in (("right", Fr(0)), ("left", gamma_g * nbar[9] + 1)):
        t = troot
        for k in range(9, 1, -1):
            comp = rt(Fr(1 << (k - 1)))          # sqrt(n/2): FFT modulus per unit of nu
            child = rt(Fr(1 << (k - 2)))
            split = 4 * comp * t + 1             # sums of two products of sums
            a = child * nbar[k - 1]              # components of the first residual
            mul = Fr(100001, 100000) * a * (1 + mu_max[k]) + 1
            t = t * (1 + 2 * u) + lam_g * nbar[k - 1] + 4 * u  # larger child target
            merge = 4 * child * ((1 + lam_g) * nbar[k - 1] + t) + 1
            worst = max(worst, split, mul, merge, comp * t + 1)
        leaf_center = t + 1
        worst = max(worst, leaf_center)
        print("3.4 %s tree: any-history residual norm <= %.0f, target norm <= %.0f, |leaf center| <= %.0f (guard G5 admits 32747)"
              % (tree, ceil(nbar[9]), ceil(troot), ceil(leaf_center)))
    top = 4 * 16 * nbar[9] * gamma_g + 1         # |z - u - v| in mul_fft
    worst = max(worst, top, Fr(32 * hi))
    check(worst < LIMIT, "history-dependent intermediates")
    print("3.4 largest history-dependent intermediate <= %.0f = %s < 2^30; top product <= %.0f"
          % (ceil(worst), "2^%.2f" % log2_up(worst), ceil(top)))
    check(32747 + 19 <= 32767 and -32747 - 18 >= -32768, "sampled integer fits i16")
    print("ranges: all checks passed")


if __name__ == "__main__":
    main()
