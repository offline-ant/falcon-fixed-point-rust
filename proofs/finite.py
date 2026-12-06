#!/usr/bin/env python3
"""Conditional exhaustion bound for the separate Batch160 research design.
Uses S1-S4 of NUMERICS.md, not signing runs. No change to v1 parameters.
"""
from fractions import Fraction as F
from math import comb
from iv import I
from samplerz import U, C0R, ISIGMA_LO, ISIGMA_HI
from fxmodel import SIGMA_MIN, P0


def proposal_min():
    # Bound just the z0=0,1,2,3 contribution, ignoring nonnegative tail.
    # Here x < 5, so the exceptional large shift in S4 cannot occur.
    floor = F(1)
    for j in range(8):
        def edge(j):
            return F(ISIGMA_LO, U) + F((ISIGMA_HI - ISIGMA_LO)*j, 8*U)
        lo, hi = edge(j), edge(j+1)
        ccs = lo * F(SIGMA_MIN, U) - F(1, U)
        for k in range(8):
            left, right = F(k, 8), F(k+1, 8)
            p = F(0)
            for m in range(4):
                for z in [-m, m+1]:
                    d = max(abs(z-left), abs(z-right))
                    xmax = d*d*hi*hi/2 - m*m*C0R
                    assert xmax < 5
                    accept = ccs * (-I.of(xmax)).exp().lof * (1-F(1, 2**50)) - F(4, U)
                    p += F(P0[m], 2**80) * accept  # includes the sign bit
            floor = min(floor, p)
    return floor


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("run without -O")
    p = proposal_min()
    assert p > F(52, 100)
    print("uniform per-proposal acceptance > 0.52 (first four magnitudes alone)")
    n = 717
    short = F(sum(comb(n,k)*61445**k*4091**(n-k) for k in range(512)), 2**(16*n))
    assert short < F(1, 2**256)
    print("probability of fewer than 512 good LE16 words in 717 < 2^-256")
    bound = 27*(short + 1024*F(1, 2**160))
    assert bound < F(1, 2**145)
    print("27-attempt union bound on additional shortages < 2^-145 per call")
