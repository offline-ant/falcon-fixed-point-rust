"""Scalar inequalities for div_spec/sqrt_spec (derivation in ASSURANCE.md)."""

from fractions import Fraction as F
from iv import I
import fxmodel as fx

u = F(1, fx.U)
up = lambda x: I.of(x).hif


def run():
    for raw, nom in [
        (fx.rx(3789677026, 3789677025, 1), 32),
        (fx.rx(3537031891, 3537031890, 2), 48),
    ]:
        assert abs(raw * u - F(nom, 17)) < u / 2
    r = F(3, 50)
    assert F(1, 17) + 2 * u < r
    for _ in range(5):
        # b in [1/2,1); bx <= 1+r. Two products rounded.
        r = up(r * r + (2 + r) * u / 2)
    assert r < 3 * u
    for v in (0, 1 << 30):  # affine in |quotient|
        norm = 2 * (1 + v) * u
        assert norm + r * (v + norm) + u / 2 < (6 * v + 4) * u
    lo, hi = F(6327, 4096) - u, F(16823, 4096)
    x = 11805916207174113034 * u
    r = max(abs(1 - b * x * x) for b in (lo, hi))
    assert r < F(69, 100)
    # ideal g in (0,.81); x' differs by <3u while x in (0,1).
    assert lo * F(81, 100) ** 2 > 1 and hi / 4 + F(1, 4) + F(1, 2) + F(1, 2) < 3
    for _ in range(8):
        ideal = (3 + r) * r * r / 4
        assert ideal < F(1, 2) and F(1, 2) > hi * (3 * u) ** 2
        r = up(ideal + hi * 3 * u * (2 * F(81, 100) + 3 * u))
        assert r < F(69, 100)
    assert r < 33 * u and lo * (1 + F(99, 100)) ** 2 > 4 and 1 - r > F(99, 100) ** 2
    assert hi * 4096 * (r / 2 + u) / 64 + hi * 4096 * u + u / 2 < 32768 * u
    print(
        "five reciprocal steps: <3u normalized residual; eight inverse-root steps: <33u residual; sqrt abs <32768u"
    )


if __name__ == "__main__":
    run()
