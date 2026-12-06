"""Column-wise identity of the *real* graph's input FFT, over Q[Z]/(Z^512+1).
Z denotes exp(i*pi/512). No tolerance decides polynomial equality.
Also enclose the *rounded* FFT's error vs those columns, uniformly in input.
"""

from fractions import Fraction as F

import graph as g
from iv import I


def mono(e):
    e %= 1024
    return {e % 512: 1 if e < 512 else -1}


def add(a, b, sign=1):
    r = a.copy()
    for i, x in b.items():
        r[i] = r.get(i, 0) + sign * x
        if not r[i]:
            del r[i]
    return r


def shift(a, e):
    return {(i + e) % 512: v if (i + e) % 1024 < 512 else -v for i, v in a.items()}


def times_cos2(a, e):
    return add(shift(a, e), shift(a, -e))


def freq(k, j):
    return 4 * g.rev(j, k - 1) + 1


def run():
    # Reverse the rounded-constant-free merge stages from exact real DFT
    # columns. The reciprocal of signed RNJ is 2 cos(pi*freq/(4m)).
    # Carry a common power-of-two denominator, rather than doing division.
    errs = [I.of(0)] * 256
    for col in range(256):
        d = [
            add(mono(freq(9, i) * col), mono(-freq(9, i) * col)) if col else {0: 1}
            for i in range(256)
        ]
        for lm in reversed(range(1, 8)):
            m, step = 1 << lm, 1 << (7 - lm)
            for j in range(m):
                e = (4 * g.rev(j, lm) + 1) * 128 // m
                for i in range(2 * j * step, (2 * j + 1) * step):
                    x, y = d[i], d[i + step]
                    d[i], d[i + step] = add(x, y), times_cos2(add(x, y, -1), e)
        a = [int(i == col) for i in range(256)]
        for lk in range(7):
            k = 1 << lk
            for i in range(256 - 2 * k, 0, -2 * k):
                for j in range(i, i + k):
                    a[j + k] += a[j - k]
            for j in range(k, 2 * k):
                a[j] *= 2
        for i in range(128):
            x = {0: 128 * a[i]} if a[i] else {}
            y = times_cos2({0: 128 * a[128 + i]}, 128) if a[128 + i] else {}
            assert d[i] == add(x, y) and d[128 + i] == add(x, y, -1)

        # Linear map of the stored multipliers WITHOUT per-op rounding.
        # Enclose each coefficient error before summing absolute values.
        d = list(map(I.of, a))
        for lm in range(8):
            m, step = 1 << lm, 1 << (7 - lm)
            for j in range(m):
                c = g.C["RNJ"][m + j] if lm else g.C["SQRT2"]
                r = I.of(F(c.fx, g.U))
                for i in range(2 * j * step, (2 * j + 1) * step):
                    x, y = d[i], d[i + step] * r
                    d[i], d[i + step] = x + y, x - y
        for i, x in enumerate(d):
            exact = 2 * g.cos_grid(2 * freq(9, i) * col) if col else 1
            errs[i] += (x - exact).abs()
    rad = [F(0)] * 256  # in ulps; prefix is integral
    for lm in range(8):
        m, step = 1 << lm, 1 << (7 - lm)
        for j in range(m):
            c = g.C["RNJ"][m + j] if lm else g.C["SQRT2"]
            for i in range(2 * j * step, (2 * j + 1) * step):
                rad[i] = rad[i + step] = (
                    rad[i] + abs(F(c.fx, g.U)) * rad[i + step] + F(1, 2)
                )
    for cap, bits in [(16822, 37), (2 * 527101, 31)]:
        assert max(x.hif * cap + y / g.U for x, y in zip(errs, rad)) < F(1, 2**bits)
    print(
        "256 x 256 exact cyclotomic column identities; D error < 2^-37, mixed BEFORE halving < 2^-31"
    )
    for k in range(2, 10):
        n = 1 << k
        for i in range(n // 4):
            f = freq(k, 2 * i)
            t = freq(k - 1, i)
            assert f == t and freq(k, 2 * i + 1) == f + n
            angle = f * 1024 // n
            ci = n // 2 - 1 - (i // 2)
            si = n // 4 + (i // 2)
            assert angle == g.rev(si, 9) + 512 * (i % 2)
            assert g.rev(ci, 9) + g.rev(si, 9) == 512
            # b1 = signed (x-y) cos(arg w); sign from cos at this root
            assert (angle < 512) == (i % 2 == 0)
    print(
        "all split, merge and signed IRNJ phases match paired roots w,-w over child w²"
    )


if __name__ == "__main__":
    run()
