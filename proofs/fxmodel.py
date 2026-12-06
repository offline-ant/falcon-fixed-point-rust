"""Exact integer model of the signer's Q32.64 primitives and of the
accept/reject arithmetic in src/sampler.rs (function 'proposal').

An Rx value is a Python int in units of u = 2^-64, kept in the signed
96-bit range by wrap(). The model is tied to the Rust code by the pinned
vectors of tests in src/rx.rs and src/sampler.rs (see proofs/README.md);
it is evidence about the code only through those differential checks.
"""
U = 1 << 64
M96 = (1 << 96) - 1


def rx(lo, mid, hi):
    return wrap((hi << 64) | (mid << 32) | lo)


def wrap(x):
    x &= M96
    return x - (1 << 96) if x >> 95 else x


def ufmul(a, b):
    return (a * b + (1 << 63)) >> 64


def mul(a, b):
    ah, al = a >> 64, a & (U - 1)
    bh, bl = b >> 64, b & (U - 1)
    return wrap((((ah * bh) & 0xFFFFFFFF) << 64) + ah * bl + bh * al + ufmul(al, bl))


def mul_exact_round(a, b):
    """Mathematical nearest (ties up) of a*b/2^64 with no wrap."""
    return (a * b + (1 << 63)) >> 64


def rx_ufmul(a, b):
    return wrap((a >> 64) * b + ufmul(a & (U - 1), b))


def div_spec(a, b):
    r = (b >> 64).bit_length() if b >> 64 > 0 else 0
    assert 0 <= (b >> 64) < (1 << 32)
    b >>= r
    bf0 = b & (U - 1)
    l = 64 - bf0.bit_length()
    a = wrap((a >> r) << l)
    bf = wrap(b << l) & (U - 1)
    c32_17 = rx(3789677026, 3789677025, 1)
    c48_17 = rx(3537031891, 3537031890, 2)
    x = wrap(c48_17 - rx_ufmul(c32_17, bf))
    for _ in range(5):
        x = wrap(x + mul(wrap(U - rx_ufmul(x, bf)), x))
    return mul(a, x)


def sqrt_spec(a):
    b = (a & M96) >> 12
    xf = 11805916207174113034
    for _ in range(8):
        y = wrap(3 * U - rx_ufmul(b, ufmul(xf, xf))) >> 1
        xf = rx_ufmul(y, xf) & (U - 1)
    return rx_ufmul(a, xf >> 6)


LOG2 = rx(3520035244, 2977044471, 0)
INV_LOG2 = rx(3090145655, 1901360722, 1)
IQ = rx(3827689952, 349496, 0)
INV_2SQRSIGMA0 = rx(125273110, 647960451, 0)
INV_SIGMA = rx(3863772309, 25914413, 0)
SIGMA_MIN = rx(4154935963, 1193286641, 1)

GAUSS0 = [
    (1375468055, 6936092, 9176346), (711562636, 1023934, 15582455),
    (289335016, 4826132, 14746371), (90749601, 12313548, 10843417),
    (21676598, 5732767, 9419414), (3908963, 11171514, 6206010),
    (529006, 11146683, 11891888), (53503, 15610582, 11661180),
    (4032, 7095613, 11671091), (225, 16701698, 407118),
    (9, 6787688, 1638204), (0, 4870085, 8687822),
    (0, 111406, 13946073), (0, 1887, 12017202), (0, 23, 11452285),
    (0, 0, 3689579), (0, 0, 25354), (0, 0, 129),
]
TH = [(a << 48) | (b << 24) | c for a, b, c in GAUSS0]
# Number of 79-bit strings v with exactly z0 thresholds strictly greater.
P0 = [(1 << 79) - TH[0]] + [TH[i - 1] - TH[i] for i in range(1, 18)] + [TH[17]]
assert sum(P0) == 1 << 79 and all(p > 0 for p in P0)

EXPM = [
    0x00000004741183A3, 0x00000036548CFC06, 0x0000024FDCBF140A,
    0x0000171D939DE045, 0x0000D00CF58F6F84, 0x000680681CF796E3,
    0x002D82D8305B0FEA, 0x011111110E066FD0, 0x0555555555070F00,
    0x155555555581FF00, 0x400000000002B400, 0x7FFFFFFFFFFF4800,
    0x8000000000000000,
]


def expm_p63(x, ccs):
    y = EXPM[0]
    for p in EXPM[1:]:
        y = (p - ((x * y) >> 64)) & (U - 1)
    return (ccs * y) >> 64


def ber_threshold(x, ccs):
    si = mul(x, INV_LOG2) >> 64
    r = wrap(x - si * LOG2)
    s = si & 0xFFFFFFFF
    shift = (s | (((63 - s) & 0xFFFFFFFF) >> 26)) & 63
    return (((expm_p63(r & (U - 1), ccs) << 1) - 1) & (U - 1)) >> shift


def scale(isigma):
    """(dss, ccs) exactly as SamplerScale::new."""
    return mul(isigma, isigma) >> 1, mul(isigma, SIGMA_MIN) & (U - 1)


def proposal(b, z0, rfrac, dss, ccs):
    """Acceptance threshold T (accept iff a uniform 64-bit X < T)."""
    z = b + (2 * b - 1) * z0
    d = wrap((z << 64) - rfrac)
    x = wrap(mul(mul(d, d), dss) - z0 * z0 * INV_2SQRSIGMA0)
    return z, ber_threshold(x, ccs)


def law(rfrac, isigma):
    """Exact unnormalized output weights {z: P0[z0] * T} (scale 2^-143)."""
    dss, ccs = scale(isigma)
    w = {}
    for b in (0, 1):
        for z0 in range(19):
            z, t = proposal(b, z0, rfrac, dss, ccs)
            w[z] = P0[z0] * t
    return w
