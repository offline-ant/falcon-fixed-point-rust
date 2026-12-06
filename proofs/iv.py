"""Outward-rounded fixed-point interval arithmetic on Python integers.

Only the standard library is used. An interval is a pair of integers
(lo, hi) denoting the real set [lo, hi] * 2^-P. Every operation returns a
superset of the exact real image. This is the arithmetic of the checked
bounds in this directory; it is not used by the Rust library.
"""
from fractions import Fraction
from math import isqrt

P = 320  # fractional bits of an endpoint


def _fl(n, d):  # floor(n/d), d > 0
    return n // d


def _ce(n, d):  # ceil(n/d), d > 0
    return -((-n) // d)


class I:
    __slots__ = ("lo", "hi")

    def __init__(self, lo, hi=None):
        self.lo = lo
        self.hi = lo if hi is None else hi
        assert self.lo <= self.hi

    # --- construction -------------------------------------------------
    @staticmethod
    def of(x):
        """Enclose an int or Fraction."""
        if isinstance(x, I):
            return x
        if isinstance(x, int):
            return I(x << P)
        x = Fraction(x)
        n = x.numerator << P
        return I(_fl(n, x.denominator), _ce(n, x.denominator))

    @staticmethod
    def hull(a, b):
        a, b = I.of(a), I.of(b)
        return I(min(a.lo, b.lo), max(a.hi, b.hi))

    @staticmethod
    def pm(r):
        """[-r, r] for r >= 0."""
        r = I.of(r)
        assert r.lo >= 0
        return I(-r.hi, r.hi)

    # --- exact endpoints as Fractions -----------------------------------
    @property
    def lof(self):
        return Fraction(self.lo, 1 << P)

    @property
    def hif(self):
        return Fraction(self.hi, 1 << P)

    def mag(self):
        """Upper bound of |x| as a Fraction."""
        return Fraction(max(abs(self.lo), abs(self.hi)), 1 << P)

    def mig(self):
        """Lower bound of |x| as a Fraction."""
        if self.lo <= 0 <= self.hi:
            return Fraction(0)
        return Fraction(min(abs(self.lo), abs(self.hi)), 1 << P)

    def width(self):
        return Fraction(self.hi - self.lo, 1 << P)

    # --- arithmetic ---------------------------------------------------
    def __neg__(self):
        return I(-self.hi, -self.lo)

    def __add__(self, o):
        o = I.of(o)
        return I(self.lo + o.lo, self.hi + o.hi)

    __radd__ = __add__

    def __sub__(self, o):
        o = I.of(o)
        return I(self.lo - o.hi, self.hi - o.lo)

    def __rsub__(self, o):
        return I.of(o) - self

    def __mul__(self, o):
        if isinstance(o, int):
            a, b = self.lo * o, self.hi * o
            return I(min(a, b), max(a, b))
        o = I.of(o)
        c = (self.lo * o.lo, self.lo * o.hi, self.hi * o.lo, self.hi * o.hi)
        return I(min(c) >> P, -((-max(c)) >> P))

    __rmul__ = __mul__

    def sq(self):
        if self.lo >= 0:
            return I((self.lo * self.lo) >> P, -((-(self.hi * self.hi)) >> P))
        if self.hi <= 0:
            return I((self.hi * self.hi) >> P, -((-(self.lo * self.lo)) >> P))
        m = max(-self.lo, self.hi)
        return I(0, -((-(m * m)) >> P))

    def inv(self):
        assert self.lo > 0 or self.hi < 0, "division by an interval containing 0"
        one = 1 << (2 * P)
        if self.lo > 0:
            return I(_fl(one, self.hi), _ce(one, self.lo))
        return -((-self).inv())

    def __truediv__(self, o):
        return self * I.of(o).inv()

    def __rtruediv__(self, o):
        return I.of(o) * self.inv()

    def half(self):
        return I(self.lo >> 1, -((-self.hi) >> 1))

    def sqrt(self):
        assert self.lo >= 0
        return I(isqrt(self.lo << P), isqrt((self.hi << P) - 1) + 1 if self.hi else 0)

    def abs(self):
        if self.lo >= 0:
            return self
        if self.hi <= 0:
            return -self
        return I(0, max(-self.lo, self.hi))

    def exp(self):
        return I(_exp_point(self.lo).lo, _exp_point(self.hi).hi)

    # certain comparisons
    def lt(self, o):
        return self.hi < I.of(o).lo

    def le(self, o):
        return self.hi <= I.of(o).lo

    def gt(self, o):
        return self.lo > I.of(o).hi

    def ge(self, o):
        return self.lo >= I.of(o).hi

    def __repr__(self):
        return "[%.20g, %.20g]" % (float(self.lof), float(self.hif))


def _exp_point(x):
    """Enclosure of exp(x * 2^-P) for an integer endpoint x."""
    # Halve until |t| <= 1/2, sum the Taylor series with an explicit
    # remainder, then square back with outward rounding.
    k = 0
    while abs(x) > (1 << (P - 1 + k)):
        k += 1
    t = I(x >> k, -((-x) >> k))  # encloses x/2^k
    n_terms = 80
    term = I.of(1)
    acc = I.of(1)
    for j in range(1, n_terms):
        term = term * t / j
        acc = acc + term
    # |sum_{j >= n} t^j/j!| <= 2 |t|^n/n! for |t| <= 1/2; |term| covers t^(n-1)/(n-1)!
    acc = acc + I.pm(term.abs() * I.of(2))
    for _ in range(k):
        acc = acc.sq()
    return acc


def log2_up(x):
    """Upper exponent on a 0.01 grid; integer comparison, float for display."""
    x = Fraction(x)
    if x <= 0:
        return float("-inf")
    p, q = x.numerator**100, x.denominator**100
    k = p.bit_length() - q.bit_length()
    if (p << max(-k, 0)) > (q << max(k, 0)):
        k += 1
    return k / 100


def selftest():
    one = I.of(1)
    e = one.exp()
    # e = 2.718281828459045235360287471352662497757...
    assert e.lof < Fraction(2718281828459045235360287471352662497758, 10**39) and \
        e.hif > Fraction(2718281828459045235360287471352662497757, 10**39)
    assert e.width() < Fraction(1, 1 << (P - 16))
    x = I.of(Fraction(-123, 2))
    y = x.exp() * (-x).exp()
    assert y.lof <= 1 <= y.hif and y.width() < Fraction(1, 1 << (P - 200))
    s = I.of(2).sqrt()
    assert (s.sq() - 2).mag() < Fraction(1, 1 << (P - 4)) and s.lof ** 2 <= 2 <= s.hif ** 2
    q = I.of(1) / I.of(3)
    assert q.lof <= Fraction(1, 3) <= q.hif
    z = I.of(Fraction(-1, 3)).sq()
    assert z.lof <= Fraction(1, 9) <= z.hif
    w = I(-5 << P, 3 << P).sq()
    assert w.lo == 0 and w.hif == 25
    assert (I.of(7).half()).lof == Fraction(7, 2)


if __name__ == "__main__":
    selftest()
    print("iv selftest ok, P =", P)
