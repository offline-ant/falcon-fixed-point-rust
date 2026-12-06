#!/usr/bin/env python3
"""Checked bounds for the concrete integer sampler (src/sampler.rs).

Proves, by exact integer/rational and outward-rounded interval evaluation
of the inequalities derived in NUMERICS.md section 2, statements S1-S6
below for EVERY 64-bit fractional center r and EVERY representable inverse
sigma in [ISIGMA_LO, ISIGMA_HI]. Standard library only.

Scope: the model in fxmodel.py (tied to Rust by pinned vectors) and an
ideal uniform byte stream. Nothing here bounds centers or tree leaves.
"""
import sys
from fractions import Fraction as Fr
from math import factorial

import fxmodel as fx
from iv import I, log2_up

U = fx.U
u = Fr(1, U)


def _rust_const(name):
    import re
    from pathlib import Path
    src = (Path(__file__).resolve().parent.parent / "src/sampler.rs").read_text()
    return int(re.search(r"const %s: u64 = (\d+);" % name, src).group(1))


# Sampler input domain: the integers that guard the Rust leaf (sampler.rs).
ISIGMA_LO = _rust_const("ISIGMA_LO")  # floor(0.5716 * 2^64)
ISIGMA_HI = _rust_const("ISIGMA_HI")  # floor(0.78257 * 2^64)
SIGMA0 = Fr(18205, 10000)
C0R = 1 / (2 * SIGMA0 * SIGMA0)  # exact 1/(2 sigma0^2)


def lg(x):
    return "2^%.2f" % log2_up(x)


def check(cond, what):
    if not cond:
        print("FAILED:", what)
        sys.exit(1)


def ln2_interval():
    # ln 2 = sum_{k>=1} 1/(k 2^k); remainder after n terms < 2^-n.
    n = 400
    s = sum(Fr(1, k << k) for k in range(1, n))
    return I(I.of(s).lo, I.of(s + Fr(1, 1 << (n - 1))).hi)


def s1_constants():
    """S1: stored constants versus the reals they name."""
    assert ISIGMA_LO == (5716 * U) // 10000 and ISIGMA_HI == (78257 * U) // 100000
    ln2 = ln2_interval()
    lam = I.of(Fr(fx.LOG2, U)) - ln2  # LOG2 - ln 2
    check(lam.lo > 0 and lam.hif < Fr(22, 100) * u, "0 < LOG2 - ln2 < 0.22u")
    eta = 1 - Fr(fx.LOG2 * fx.INV_LOG2, U * U)  # exact
    check(0 < eta < Fr(4, 100) * u, "0 < 1 - LOG2*INV_LOG2 < 0.04u")
    d0 = Fr(fx.INV_2SQRSIGMA0, U) - C0R
    check(0 < d0 < Fr(19, 100) * u, "0 < INV_2SQRSIGMA0 - 1/(2 sigma0^2) < 0.19u")
    smin = Fr(fx.SIGMA_MIN, U)
    check(Fr(ISIGMA_HI + 1, U) * smin + u < 1, "ccs < 1 on the domain (no wrap of frac)")
    check(Fr(ISIGMA_LO, U) ** 2 / 2 - u > C0R + Fr(1, 100), "isigma^2/2 - 1/(2 sigma0^2) > 0.01")
    print("S1 constants: LOG2-ln2 in (0,0.22u); 1-LOG2*INV_LOG2 = %.4fu;" % float(eta / u),
          "INV_2SQRSIGMA0 error %.4fu" % float(d0 / u))
    return lam, eta


def s2_argument(eta):
    """S2: 0 <= x < 62 and |x_fx - x_real| <= EX*u; reduction r in [0, LOG2+2u]."""
    ihi = Fr(ISIGMA_HI + 1, U)
    ilo = Fr(ISIGMA_LO, U)
    # |dss - isigma^2/2| <= 3/4 u; |d| <= 19; three nearest roundings.
    ex = Fr(1, 2) * (ihi * ihi / 2 + u) + 361 * Fr(3, 4) + Fr(1, 2) + 324 * Fr(19, 100)
    check(ex < 334, "argument error below 334u")
    EX = 334
    xmax = max((z0 + 1) ** 2 * ihi * ihi / 2 - z0 * z0 * C0R for z0 in range(19)) + EX * u
    check(xmax < 62, "x < 62")
    # z0 >= 1: x_real >= z0^2 (isigma^2/2 - c0) > 0.01 > EX*u; z0 = 0: product of
    # nonnegative values rounds to a nonnegative value.
    check(ilo * ilo / 2 - C0R > EX * u, "x_fx >= 0")
    # Reduction, with X = x_fx in units of u, 0 <= X < 62*2^64:
    #   si*LOG2 <= X(1-eta) + LOG2/2^65 < X + 1, hence r = X - si*LOG2 >= 0;
    #   r - LOG2 < X*eta + LOG2/2^65 < 3, hence r <= LOG2 + 2.
    check(Fr(fx.LOG2, 2 * U) < 1, "lower reduction bound")
    check(62 * U * eta + Fr(fx.LOG2, 2 * U) < 3, "upper reduction bound")
    simax = int((xmax * Fr(fx.INV_LOG2, U)) + 1)
    check(simax <= 89, "si <= 89")
    # Exhaustive boundary probe of the model (not needed for the proof).
    for k in range(0, 90):
        for dlt in range(-3, 4):
            X = k * fx.LOG2 + dlt
            if X < 0:
                continue
            si = fx.mul(X, fx.INV_LOG2) >> 64
            r = X - si * fx.LOG2
            check(0 <= r <= fx.LOG2 + 2, "boundary probe k=%d" % k)
    print("S2 argument: 0 <= x_fx < 62, |x_fx - x| <= %du, 0 <= r <= LOG2+2u, si <= %d" % (EX, simax))
    return EX


def s3_polynomial():
    """S3: |y/2^63 - exp(-xi)| <= EP for xi in [0, (LOG2+2)u], no wrap."""
    ximax = Fr(fx.LOG2 + 2, U)
    c = [Fr(p, 1 << 63) for p in reversed(fx.EXPM)]  # p(x) = sum (-1)^k c[k] x^k
    coeff = [(-1) ** k * c[k] for k in range(13)]
    # Horner intermediates stay positive; truncations: |d12| < 1/(1-xi) units.
    ylo = yhi = Fr(fx.EXPM[0])
    for p in fx.EXPM[1:]:
        ylo, yhi = Fr(p) - ximax * yhi - 4, Fr(p) + 4
        check(ylo > 8, "Horner value stays positive")
    trunc = 1 / (1 - ximax)
    check(trunc < Fr(327, 100), "truncation accumulation < 3.27 units of 2^-63")
    n = 512
    h = ximax / (2 * n)
    worst = Fr(0)
    for i in range(n):
        m = (2 * i + 1) * h
        em = (-I.of(m)).exp()
        bound = Fr(0)
        hk = Fr(1)
        for k in range(13):
            # k-th derivative of the polynomial at m, exactly
            dk = sum(coeff[j] * Fr(factorial(j), factorial(j - k)) * m ** (j - k)
                     for j in range(k, 13))
            ek = I.of(dk) - (em if k % 2 == 0 else -em)
            bound += ek.mag() * hk / factorial(k)
            hk *= h
        bound += hk / factorial(13)  # |e^(13)| = exp(-xi) <= 1
        worst = max(worst, bound)
    ep = worst + trunc * Fr(1, 1 << 63)
    # y >= 2^63 (exp(-ximax) - ep) > 2^62: with ccs >= 2^63 the final
    # mulhi is >= 1, so (f << 1) - 1 does not wrap.
    check(Fr(1, 2) - Fr(1, 1 << 60) - ep > Fr(1, 4), "y > 2^61")
    print("S3 polynomial: sup|p - exp(-x)| <= %s on [0, LOG2+2u]; with floors EP = %s" % (lg(worst), lg(ep)))
    return ep, ximax


def s4_threshold(lam, EX, ep, ximax):
    """S4: T/2^64 = a*exp(-x)*(1+eps) - kappa/2^64, |eps| <= EREL, -1 <= kappa <= 4."""
    expo = I.of(EX * u) + lam * 63
    erel_i = expo.exp() * (1 + I.of(ep) * I.of(ximax).exp()) - 1
    erel = erel_i.hif
    check(Fr(ISIGMA_LO, U) * Fr(fx.SIGMA_MIN, U) - u > Fr(1, 2), "ccs >= 2^63")
    print("S4 threshold: EREL = %s; absolute term kappa in [-1,4] units of 2^-64" % lg(erel))
    return erel


def s5_table():
    """S5: P0(z0)/2^79 = C0*G0(z0)*(1+delta0(z0)), C0 = P0(0)/2^79."""
    g = [(-I.of(z0 * z0 * C0R)).exp() for z0 in range(19)]
    delta = []
    for z0 in range(19):
        d = I.of(Fr(fx.P0[z0], fx.P0[0])) / g[z0] - 1
        delta.append(d.mag())
    print("S5 table: |delta0(z0)| <=", " ".join(lg(d) if d else "0" for d in delta))
    return g, delta


def s6_law(erel, g, delta, alphas=(255, 513), buckets=64):
    """S6: per bucket of isigma and cut zc, SD(P, M) <= eta and
    R_alpha(M || D_{Z, 1/isigma, c}) <= 1 + eps."""
    smin = Fr(fx.SIGMA_MIN, U)
    c0 = Fr(fx.P0[0], 1 << 79)
    p0 = [Fr(p, 1 << 79) for p in fx.P0]
    Aq = [delta[z] + erel * (1 + delta[z]) for z in range(19)]
    two64 = Fr(1, U)
    results = {}
    edges = [ISIGMA_LO + (ISIGMA_HI + 1 - ISIGMA_LO) * i // buckets for i in range(buckets + 1)]
    for bi in range(buckets):
        lo, hi = Fr(edges[bi], U), Fr(edges[bi + 1], U)
        a_lo = lo * smin - u
        zsum_lo = 2 * (-I.of(hi * hi / 4)).exp().lof  # rho(0)+rho(1) >= 2 exp(-i^2/4)
        xmin = [z * z * (lo * lo / 2 - C0R) for z in range(19)]
        xmax = [(z + 1) ** 2 * hi * hi / 2 - z * z * C0R for z in range(19)]
        emin = [(-I.of(x)).exp().hif for x in xmin]  # upper bound of exp(-xmin)
        emax = [I.of(x).exp().hif for x in xmax]  # upper bound of exp(xmax)
        ghi = [gz.hif for gz in g]
        # ideal mass outside {-18..19}
        t19 = (-I.of(361 * lo * lo / 2)).exp().hif
        ratio = (-I.of(39 * lo * lo / 2)).exp().hif
        tau = 2 * t19 / (1 - ratio) / zsum_lo
        # acceptance weight: W >= C0 a (rho(0)+rho(1)) (1 - |Delta|) for z0 = 0
        d00 = Aq[0] + 4 * two64 * (1 + delta[0]) * emax[0] / a_lo
        w_lo = c0 * a_lo * zsum_lo * (1 - d00)
        for zc in range(1, 20):
            # statistical distance between the real law and the mid law
            num = sum(2 * (c0 * ghi[z] * emin[z] * Aq[z] + 4 * two64 * p0[z]) for z in range(zc, 19))
            eta = num / w_lo
            # second moment and sup of Delta on the bulk
            s2 = sum(2 * (2 * ghi[z] * emin[z] * Aq[z] ** 2
                          + 32 * two64 ** 2 * ghi[z] * (1 + delta[z]) ** 2 * emax[z] / a_lo ** 2)
                     for z in range(zc)) / zsum_lo
            dB = max(Aq[z] + 4 * two64 * (1 + delta[z]) * emax[z] / a_lo for z in range(zc))
            s = I.of(s2).sqrt().hif
            if s >= Fr(1, 4):
                continue
            tmax = (dB + s) / (1 - s)
            row = [eta]
            for al in alphas:
                # (1+tmax)^(alpha-2) by exact rational power (tmax small or skip)
                if tmax * al > 64:
                    row.append(None)
                    continue
                grow = I.of(1 + tmax)
                powv = I.of(1)
                for _ in range(al - 2):
                    powv = powv * grow
                # (1-tau)^-1 (1+y) - 1 = (tau + y)/(1-tau)
                eps = (tau + Fr(al, 2) * powv.hif * s2 / (1 - s) ** 2) / (1 - tau)
                row.append(eps)
            results[(bi, zc)] = (lo, hi, tau, row)
    return results, edges


def consistency(results, edges, alphas, policy):
    """Exact laws on sample inputs must respect the uniform bounds."""
    import random
    from decimal import Decimal as D, getcontext
    getcontext().prec = 150
    rnd = random.Random(20261206)
    worst_sd = 0
    for trial in range(60):
        bi = rnd.randrange(len(edges) - 1) if trial >= 8 else (0 if trial < 4 else len(edges) - 2)
        isg = rnd.randrange(edges[bi], edges[bi + 1])
        rf = rnd.choice([0, 1, U - 1, U // 2, rnd.getrandbits(64)])
        zc = policy[bi]
        w = fx.law(rf, isg)
        cw = Fr(fx.P0[0], 1 << 79) * Fr(fx.scale(isg)[1], U)
        ii = D(isg) / D(U)
        c = D(rf) / D(U)
        rho = {z: (-(D(z) - c) ** 2 * ii * ii / 2).exp() for z in range(-80, 82)}
        mid = {}
        for z in w:
            z0 = -z if z <= 0 else z - 1
            mid[z] = D(w[z]) / D(1 << 143) if z0 < zc else D(cw.numerator) / D(cw.denominator) * rho[z]
        W = sum(D(v) for v in w.values()) / D(1 << 143)
        WM = sum(mid.values())
        sd = sum(abs(D(w[z]) / D(1 << 143) / W - mid[z] / WM) for z in w) / 2
        lo_, hi_, tau, row = results[(bi, zc)]
        check(sd <= D(row[0].numerator) / D(row[0].denominator), "exact SD exceeds bound")
        Z = sum(rho.values())
        for k, al in enumerate(alphas):
            if row[1 + k] is None:
                continue
            R = sum(mid[z] / WM * ((mid[z] / WM) / (rho[z] / Z)) ** (al - 1) for z in w)
            Rm1 = R ** (D(1) / (al - 1)) - 1
            bnd = D(row[1 + k].numerator) / D(row[1 + k].denominator)
            check(Rm1 <= bnd, "exact Renyi divergence exceeds bound")
        worst_sd = max(worst_sd, sd)
    print("consistency: 60 Decimal spot checks (exact integer real-law weights); largest estimated SD(P,M) = %.3e" % worst_sd)


def main():
    lam, eta = s1_constants()
    EX = s2_argument(eta)
    ep, ximax = s3_polynomial()
    erel = s4_threshold(lam, EX, ep, ximax)
    g, delta = s5_table()
    alphas = (255, 513)
    res, edges = s6_law(erel, g, delta, alphas)
    nb = len(edges) - 1
    print("S6 law, uniform over all r and isigma in [%.6f, %.6f] (%d buckets):"
          % (ISIGMA_LO / U, (ISIGMA_HI + 1) / U, nb))
    for target_exp in (76, 80):
        target = Fr(1, 1 << target_exp)
        for k, al in enumerate(alphas):
            worst_eta = Fr(0)
            worst_eps = Fr(0)
            policy = []
            ok = True
            for bi in range(nb):
                best = None
                for zc in range(1, 20):
                    v = res.get((bi, zc))
                    if v is None or v[3][1 + k] is None or v[3][1 + k] > target:
                        continue
                    if best is None or v[3][0] < best[0]:
                        best = (v[3][0], v[3][1 + k], zc)
                if best is None:
                    ok = False
                    break
                worst_eta = max(worst_eta, best[0])
                worst_eps = max(worst_eps, best[1])
                policy.append(best[2])
            if target_exp == 80 and al == 255:
                # Regression gate used by composition.py; printing an absent
                # policy or rounding a displayed decimal must not suffice.
                check(ok and worst_eta < Fr(1,2**110) and worst_eps < Fr(1,2**81),
                      "uniform order-255 statistical/Renyi cut")
            if ok:
                print("  alpha=%3d: SD(P,M) <= %s and R_alpha(M||D)-1 <= %s (cut chosen for <= 2^-%d; zc in [%d,%d])"
                      % (al, lg(worst_eta), lg(worst_eps), target_exp, min(policy), max(policy)))
                if al == 255 and target_exp == 76:
                    consistency(res, edges, alphas, policy)
            else:
                print("  alpha=%3d: no admissible cut reaches 2^-%d in every bucket" % (al, target_exp))
    # Pure Renyi without a statistical hop (zc = 19 keeps every proposal).
    for k, al in enumerate(alphas):
        vals = [res[(bi, 19)][3][1 + k] if (bi, 19) in res else None for bi in range(nb)]
        if all(v is not None for v in vals):
            print("  alpha=%3d, no cut: R_alpha(P||D)-1 <= %s" % (al, lg(max(vals))))
        else:
            good = [bi for bi, v in enumerate(vals) if v is not None]
            print("  alpha=%3d, no cut: bound available only for isigma < %.4f (%d of %d buckets)"
                  % (al, edges[max(good) + 1] / U if good else 0, len(good), nb))
    print("samplerz: all checks passed")


if __name__ == "__main__":
    main()
