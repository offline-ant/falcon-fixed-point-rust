"""Constants of the adaptive transcript comparison derived in ASSURANCE.md.
No sampling, no assumed empirical rejection probability or key distribution.
"""

from fractions import Fraction as F
from iv import I

den = lambda k: F(1, 2**k)


def moment(p):
    # Distance from c lies below k+2 in shell [k,k+1) about m, since
    # |m-c|<1. Z>=1/2 by nearest integer. At most two integers per shell.
    term = lambda k: (k + 2) ** p * (-I.of(F(k * k, 8))).exp().hif
    # Consecutive term ratio <= ((35/34)^p)exp(-65/8) after k=32.
    assert F(35, 34) ** p * (-I.of(F(65, 8))).exp().hif < F(1, 2)
    return 4 * (sum(term(k) for k in range(32)) + 2 * term(32))


def run():
    ds, dt = den(43), den(26)
    # j exact inverse sigma, i computed. |j²-i²|/2 < 2 ds since j<1.
    # Along the interpolation p=i²-2s*v, m=c+s*j²*d/p.
    assert (
        F(5715, 10000) ** 2 - 252 * 4 * ds > F(1, 4)
        and F(783, 1000) ** 2 + 252 * 4 * ds < 1
    )
    assert 252 * dt * 4 < 1 and (-I.of(F(1, 8))).exp().lof > F(1, 2)
    k2, k4 = moment(2), moment(4)
    assert k2 < 160 and k4 < 3200
    # alpha=127; CS costs log R_254(M||Q)*253/252 + log R_253(Q||R).
    # The latter <=(253/2)*Var bound: 2 E[X²] d²+8 E[X⁴] ds².
    step = F(253, 252) * den(81) + 253 * 4 * 3200 * ds**2
    attempt = 1024 * step + 253 * 160 * dt**2
    call = 27 * attempt
    assert call < den(31)
    # Ideal ffSampling with true reconstruction instead of centered lifts:
    # Poisson summation on Z gives Z(m+t)/Z(m) <= (1+x)/(1-x).
    v = (-I.of(18)).exp().hif
    x = 2 * v / (1 - v)
    assert ((1 + x) / (1 - x)) ** 1024 < 2
    assert F(6144**2, 2 * 166**2) > 970 * F(7, 10) and I.of(F(7, 10)).exp().gt(2)
    print("exact-Gaussian alias probability < 2^-958 per attempt")
    print(
        "alpha=127: log R_127(M transcript || exact transcript) < Qs * 2^-31; TV(real,M) <= 27648 Qs * 2^-110"
    )
    print(
        "event bound = 27648 Qs * 2^-110 + (exp(Qs * 2^-31) * Pr_exact[event])^(126/127)"
    )


if __name__ == "__main__":
    run()
