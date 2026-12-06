"""Uniform over Q8-accepted keys, no corpus input. See ASSURANCE.md.
Rationals upper-rounded only to avoid unbounded denominator growth.
"""

from fractions import Fraction as F
from math import ceil
from iv import I
import graph as g

u = F(1, g.U)
up = lambda x: I.of(x).hif
rt = lambda x: I.of(x).sqrt().hif
q = g.Q


def run():
    # Exact FFT enclosures: embeddings.py; half of a 2c split floors.
    eD = F(1, 2**37)
    eB = rt(2) * (F(1, 2**32) + u / 2)
    rho = eD * 16 / q
    dl = {}
    for k in range(9, 1, -1):
        assert q * (1 - rho) / 16 > 767 and 16 * q * (1 + rho) < 196626
        rel = eta = 0
        for i in range(1 << (k - 2), 2 << (k - 2)):
            ir, th, mu = [g.C[n][i] for n in ("IRNJ", "THETA", "MU")]
            tf = th.fx * u
            a = 2 * ir.ex.hif
            t = th.ex.lof
            v = 2 * ir.err().mag() + u / (2 * 767)  # |b'-b|/m
            s = (th.err().mag() + (tf + 1) * u / (2 * 767)) / t  # |t'-t|/t (relative)
            assert (
                s < 1
                and t * 767 * (1 - s) > F(7, 100)
                and (a + v) / (t * (1 - s)) < 100
            )
            b = a / t  # |e| exact
            de = (v / t + b * s) / (1 - s)  # operand errors in quotient
            de += (6 * (b + de) + 4) * u  # includes special degree-2 div then half
            h = (u / 767 + de * (a + v) + b * v) * 65  # m/H<=65 on bootstrap
            rel = max(rel, h, u / (2 * 767))
            dbt = (de * tf + b * th.err().mag()) / 2 + 3 * u / 4
            eta = max(
                eta, dbt * rt(1 + (mu.fx * u) ** 2) + b * th.ex.hif * mu.err().mag() / 2
            )
        dl[k] = up(eta + 2 * rho / (1 - rho))
        rho = up((1 + rho) * (1 + rel) - 1)
    ratio = F(196626, 767)
    assert (ratio + 1) ** 2 / (4 * ratio) < 65
    leafmin = F(q * q, 16822)
    rr = rho / (1 - rho) + (6 / (1 - rho) + 4 / leafmin) * u
    assert rr < F(1, 2**42)
    assert leafmin * (1 - rr) > 8977 and 16822 * (1 + rr) < 16823
    # parameters.py in the C workstream: true global inverse differs by <=u/2
    isig = g.INV_SIGMA.fx * u
    assert (isig - u / 2) * 166 > 1 and 16822 * (isig + u / 2) ** 2 < 1
    ilo = (I.of(leafmin * (1 - rr)).sqrt().lof - 32768 * u) * isig - u / 2
    ihi = (rt(16822 * (1 + rr)) + 32768 * u) * isig + u / 2
    from samplerz import ISIGMA_LO, ISIGMA_HI

    assert ilo > ISIGMA_LO * u and ihi < ISIGMA_HI * u
    ds = (1 + rr * F(501, 1000) + 32768 * u / 90) * (1 + 100 * u) - 1 + u
    assert ds < F(1, 2**43) and max(dl.values()) < F(1, 2**40)
    # Top coefficients (absolute complex multiplier error). Bound relative
    # denominator perturbation using |B/D|<=24, not max B over min D.
    bm = 24 * (16 * q) + eB
    # For a=1 the normalizing right shift is exact on a (r<=18),
    # only b moves by <u at scale b_norm>=1/2. Newton residual <3u.
    dg = (eB + 24 * eD) / 767 + ((2 + 3 * (1 + 2 * u)) / 767 + F(1, 2)) * u * bm
    assert (eB + 24 * eD) / 767 + 24 < 32
    rtop = bm * rt(2) * u / 2 + 2 * u  # three-product rounding norm <=sqrt(1+2.25)u
    # Uniform envelopes, both halves. Norm = RMS of the packed complex values.
    # Account for fixed residual norm, rounded split, product and merge.
    lam = 1 + max(dl.values())
    m = 2 * u  # |bt| <= |L_fx| <= lam
    n = {1: 19 * rt(2)}
    for k in range(2, 10):
        n[k] = up(
            rt(((1 + lam) * n[k - 1] + m) ** 2 + n[k - 1] ** 2)
            + rt(2) * u
            + u * n[k - 1]
        )
    t = (24 + dg) * n[9] + rtop
    for k in range(9, 1, -1):
        t = up((1 + u) * t + 2 * u + lam * n[k - 1] + m)
    assert t < 500000 and n[9] < 16800
    # Each child split contributes at most s to nu. Merge of split input
    # error is isometric; rho_r is error in residual *minus* incoming E.
    s = t * u + 2 * u
    A = F(1)
    B = r = rt(2) * 6144 * g.IQ.err().mag()
    for k in range(2, 10):
        kappa = 2 * s + r + n[k - 1] * dl[k] + m
        B = up(rt((A * s + B) ** 2 + (A * kappa + B) ** 2))
        # The exact linear map from incoming error alone to all leaf
        # center errors preserves metric energy (hold every z fixed).
        assert 16 * q / leafmin < 25
        A = min(5, up(A * (1 + rt(5)) / 2))
        r = up(rt(2) * (s + r) + rt(2) * u + u * n[k - 1])
    root = 24 * r + dg * n[9] + rtop
    l2 = rt(B**2 + (A * root + B) ** 2)
    assert l2 < F(1, 2**19)
    # No circular appeal to G5: use an unbounded-integer sample *store*
    # in the mathematical walk. Each exact leaf residual <= 19+l2 < 20.
    energy = 20 * rt(512 * 16822)
    right = energy * rt(16 * q) / q
    shift = energy * 3500 * rt(2) / q
    left = energy * rt(F(16, q))  # min(left root metric)=q/16
    zmax = F(1, 2) + max(right, shift + left)
    assert zmax + 20 < 32747
    # Bootstrap once: at the right root, E=0, so fixed residual norm is
    # <= exact residual norm + r. B did not depend on this refinement.
    root = 24 * r + dg * (right + r) + rtop
    l2 = rt(B**2 + (A * root + B) ** 2)
    bits = next(i for i in range(100) if l2 > F(1, 2 ** (i + 1)))
    assert l2 < F(1, 2**26)
    print(
        "Q8 all-key bounds: max relative inverse-sigma error < 2^-43; center l2 < 2^-%d (RMS < 2^-%d)"
        % (bits, bits + 5)
    )
    print(
        "right/left root residual norms <= %d/%d; exact left update norm <= %d; |floor(fixed center)| <= %d"
        % tuple(map(ceil, (right, left, shift, zmax + 20)))
    )


if __name__ == "__main__":
    run()
