"""Bounds for the ideal-stream work observer in ISOCHRONOUS.md. No timing data."""
from fractions import Fraction as F

import fxmodel as fx
from iv import I
from samplerz import (
    U, ISIGMA_LO, ISIGMA_HI, C0R, s1_constants, s2_argument,
    s3_polynomial, s4_threshold,
)


def atan_inv(n):
    # Alternating arctan series; even partial sum is a lower bound.
    s = sum(F((-1)**k, (2*k+1)*n**(2*k+1)) for k in range(32))
    return I.hull(s, s + F(1, 65*n**65))


def rate():
    lam, eta = s1_constants()
    error = s2_argument(eta)
    ep, xmax = s3_polynomial()
    rel = s4_threshold(lam, error, ep, xmax)
    pi = 16*atan_inv(5) - 4*atan_inv(239)
    A = F(fx.P0[0], 2**79)
    pstar = (2*pi).sqrt() * (A * F(fx.SIGMA_MIN, 2*U))
    lo, hi = F(ISIGMA_LO, U), F(ISIGMA_HI, U)
    # Expected threshold error under the probability CDT. Also covers
    # capped si>=64 by the absolute allowance of S4. exp(-x)<=1.
    err = rel + F(4, U)
    for m in range(19):
        g = (-I.of(m*m*C0R)).exp()
        err += (F(fx.P0[m], 2**79) - A*g).mag()
    # Unround ccs on the finite support, then supply the missing tails.
    err += 38*A/(2*U)
    tail = (-I.of(19**2*lo**2/2)).exp() / (1 - (-I.of(39*lo**2/2)).exp())
    err += A * tail.hif  # factor 2 cancels sign probability
    # Covers both the computed i and exact i < .783 (ASSURANCE §2).
    assert hi < F(783, 1000) and hi/(1-F(1, 2**43)) < F(783, 1000)
    v = (-2*pi.sq()/F(783, 1000)**2).exp().hif
    ripple = 2*v/(1-v)
    err += pstar.hif * ripple
    delta = F(1, 2**46)
    assert err < delta and pstar.lof-delta > F(57, 100) and pstar.hif+delta < F(58, 100)
    # Independent spot checks of normalization: proposal has 80+64 bits.
    for i in [ISIGMA_LO, (ISIGMA_LO + ISIGMA_HI)//2, ISIGMA_HI]:
        for r in [0, U//3, U//2, U-1]:
            p = F(sum(fx.law(r, i).values()), 2**144)
            assert (p-pstar).mag() < err
    print('p* ≈ %.12f; uniform absolute |p-p*| < 2^-46' % float(pstar.lof))
    kl = delta**2 / (F(57, 100)**2 * F(42, 100))
    assert kl < F(1, 2**89)
    print('KL(Geom(p) || Geom(p*)) < 2^-89 per leaf')
    # Ratio of max to min reciprocal product of exact normalizers.
    assert ((1+ripple)/(1-ripple))**1024 - 1 < F(1, 2**34)
    print('fresh uniform challenge + exact ffSampling vs product Z Gaussian: TV < 2^-34 per attempt')


def refill():
    # Conditional MGF bounds; no independence between success and extra.
    n = 3072
    long = 2**1024 * (1-F(57, 200))**n
    extra = F(255, 256-8)**n / 8**136
    assert long + extra < F(1, 2**280)
    print('Pr[catch-up refill in one attempt] < 2^-280')


def example_budget():
    # ISOCHRONOUS §4, in its private-tape + public challenge oracle model.
    D, H = 4096, 2**40
    M, L = 27*D, 27648*D
    root = lambda x: I.of(x).sqrt().hif
    B = (F(M, 2**280) + root(F(L, 2**90))
         + F(L, 2**110) + root(F(D, 2**32)) + F(M, 2**958)
         + root(F(M, 2**72)) + F(4*M*(H+M), 2**320))
    assert 2*B < F(2, 1000)
    print('at 4096 distinct requests and 2^40 external queries: ideal-model TV < 0.002')


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('run without -O')
    rate()
    refill()
    example_budget()
