"""Dual evaluation of the signer's numeric operation graph.

Every value carries (fx) the exact integer the Rust Q32.64 code computes and
(ex) an interval enclosing the value of the SAME operation graph over the
reals with exact constants ("exact graph"). Table constants are parsed from
src/xpoly/tables.rs and each is checked against its defining formula.

The fixed-point half is tied to Rust by replaying scripts/history.sh traces
bit for bit (proofs/replay.py). Standard library only.
"""
import re
from fractions import Fraction as Fr
from pathlib import Path

import fxmodel as fx
from iv import I

U = fx.U
N = 512
Q = 12289
ROOT = Path(__file__).resolve().parent.parent


class RangeError(Exception):
    pass


class Stats:
    """Largest |value| produced by any fixed-point operation (units of 1)."""
    peak = 0


def _chk(x):
    """Reject a mathematical result outside the signed 96-bit range."""
    if not -(1 << 95) <= x < (1 << 95):
        raise RangeError("Q32.64 overflow")
    a = abs(x)
    if a > Stats.peak:
        Stats.peak = a
    return x


class Dual:
    __slots__ = ("fx", "ex")

    def __init__(self, f, e):
        self.fx = f
        self.ex = e

    @staticmethod
    def of(n):
        return Dual(_chk(n << 64), I.of(n))

    def __add__(self, o):
        return Dual(_chk(self.fx + o.fx), self.ex + o.ex)

    def __sub__(self, o):
        return Dual(_chk(self.fx - o.fx), self.ex - o.ex)

    def __neg__(self):
        return Dual(_chk(-self.fx), -self.ex)

    def half(self):
        return Dual(self.fx >> 1, self.ex.half())

    def __mul__(self, o):
        return Dual(_chk((self.fx * o.fx + (1 << 63)) >> 64), self.ex * o.ex)

    def ufmul(self, c):
        assert 0 <= c.fx < U
        return Dual(_chk((self.fx * c.fx + (1 << 63)) >> 64), self.ex * c.ex)

    def div_spec(self, b):
        if not 0 < b.fx < (1 << 95):
            raise RangeError("div_spec divisor not positive")
        r = fx.div_spec(self.fx, b.fx)
        # The model wraps; the true quotient must be representable with margin.
        q = self.ex / b.ex
        if q.mag() >= (1 << 30):
            raise RangeError("div_spec quotient beyond 2^30")
        return Dual(_chk(r), q)

    def sqrt_spec(self):
        if not 6327 * U < self.fx < 16823 * U:
            raise RangeError("sqrt_spec operand outside (6327, 16823)")
        return Dual(_chk(fx.sqrt_spec(self.fx)), self.ex.sqrt())

    def err(self):
        """Enclosure of fx/2^64 - ex."""
        return I.of(Fr(self.fx, U)) - self.ex


# --- exact trigonometry on the pi/1024 grid ---------------------------------

def _roots():
    # (cos, sin) of pi/2^k by half-angle from pi/2, then powers of pi/1024.
    c, s = I.of(0), I.of(1)
    for _ in range(9):
        c, s = ((1 + c).half()).sqrt(), ((1 - c).half()).sqrt()
    cs = [(I.of(1), I.of(0))]
    for _ in range(2048):
        a, b = cs[-1]
        cs.append((a * c - b * s, a * s + b * c))
    return cs


_CS = _roots()


def cos_grid(k):
    return _CS[k % 2048][0]


def sin_grid(k):
    return _CS[k % 2048][1]


def rev(x, bits):
    r = 0
    for _ in range(bits):
        r = (r << 1) | (x & 1)
        x >>= 1
    return r


# --- tables -----------------------------------------------------------------

def _parse_tables():
    text = (ROOT / "src/xpoly/tables.rs").read_text()
    out = {}
    for name, kind in (("SIN", "u64"), ("RNJ", "Rx"), ("IRNJ", "u64"), ("THETA", "Rx"), ("MU", "Rx")):
        body = text.split("static %s: [%s; 256] = [" % (name, kind))[1].split("];")[0]
        nums = [int(t) for t in re.findall(r"\d+", re.sub(r"Rx::words", "", body))]
        if kind == "u64":
            assert len(nums) == 256
            out[name] = nums
        else:
            assert len(nums) == 768
            out[name] = [fx.rx(nums[3 * i], nums[3 * i + 1], nums[3 * i + 2]) for i in range(256)]
    return out


TAB = _parse_tables()
HALF_U = Fr(1, 2 * U) + Fr(1, 1 << 200)


def _const(stored, exact, what):
    d = Dual(stored, exact)
    assert d.err().mag() <= HALF_U, "table entry is not the nearest value: " + what
    return d


def _build_constants():
    c = {}
    # SIN[k] = sin(rev9(k) pi/1024).
    c["SIN"] = [_const(TAB["SIN"][k], sin_grid(rev(k, 9)), "SIN[%d]" % k) for k in range(256)]
    c["COS"] = {}
    rnj, irnj, theta, mu = [None] * 256, [None] * 256, [None] * 256, [None] * 256
    for lm in range(0, 8):
        m = 1 << lm  # n/4
        for hjr in range(m):
            j = 2 * rev(hjr, lm)
            # t = sqrt(2 + 2 cos(pi (2j+1)/(2m))) = 2 |cos(pi (2j+1)/(4m))|
            t = (2 + 2 * cos_grid((2 * j + 1) * 2048 // (4 * m))).sqrt()
            xt = t if j < m else -t
            rnj[m + hjr] = _const(TAB["RNJ"][m + hjr], 1 / xt, "RNJ[%d]" % (m + hjr))
            irnj[m + hjr] = _const(TAB["IRNJ"][m + hjr], t.half(), "IRNJ[%d]" % (m + hjr))
    for ln in range(1, 9):
        hn = 1 << (ln - 1)  # n/2
        for jr in range(hn):
            j = rev(jr, ln - 1)
            ang = (4 * j + 1) * 1024 // (2 * hn)  # pi (4j+1)/n in units of pi/1024
            co, si = cos_grid(ang), sin_grid(ang)
            theta[hn + jr] = _const(TAB["THETA"][hn + jr], 2 + 2 * co, "THETA[%d]" % (hn + jr))
            mu[hn + jr] = _const(TAB["MU"][hn + jr], -si / (1 + co), "MU[%d]" % (hn + jr))
    c["RNJ"], c["IRNJ"], c["THETA"], c["MU"] = rnj, irnj, theta, mu
    s2 = fx.rx(4089235721, 1779033703, 1)
    c["SQRT2"] = _const(s2, I.of(2).sqrt(), "SQRT2")
    return c


C = _build_constants()
IQ = _const(fx.IQ, I.of(Fr(1, Q)), "IQ")
# sigma is DEFINED by the stored inverse (165.7366171829775904...).
INV_SIGMA = Dual(fx.INV_SIGMA, I.of(Fr(fx.INV_SIGMA, U)))
QQ = Q * Q


def twiddle(hn, qn, i):
    """(c, s) used by split_fft/merge_fft and proof that it is a unit pair."""
    ci, si = hn - 1 - (i >> 1), qn + (i >> 1)
    s = C["SIN"][si]
    key = (ci, si)
    if key not in C["COS"]:
        # SIN[ci] must be the cosine of the angle whose sine is SIN[si].
        C["COS"][key] = _const(TAB["SIN"][ci], cos_grid(rev(si, 9)), "cos pair %d,%d" % key)
    return C["COS"][key], s


# --- sign_xpoly ports (lists of Dual) -----------------------------------------

def integer_selfadj(logn, d):
    if logn == 1:
        return
    hn = 1 << (logn - 1)
    qn = hn >> 1
    for lk in range(logn - 2):
        k = 1 << lk
        dk = 2 * k
        for i in range(hn - dk, 0, -dk):
            for j in range(i, i + k):
                d[j + k] = d[j + k] + d[j - k]
        for j in range(k, dk):
            d[j] = d[j] + d[j]
    for j in range(qn):
        xz = d[j + qn] * C["SQRT2"]
        d[j + qn] = d[j] - xz
        d[j] = d[j] + xz
    for lm in range(1, logn - 1):
        k = 1 << (logn - 2 - lm)
        m = 1 << lm
        for j in range(m):
            start = 2 * j * k
            for i in range(start, start + k):
                xz = d[i + k] * C["RNJ"][m + j]
                d[i + k] = d[i] - xz
                d[i] = d[i] + xz


def fft_selfadj(logn, a):
    d = [Dual.of(a[j]) for j in range(1 << (logn - 1))]
    integer_selfadj(logn, d)
    return d


def fft_int32(logn, c):
    n = 1 << logn
    hn = n >> 1
    d = [None] * n
    d[0] = Dual.of(2 * c[0])
    d[hn] = Dual.of(2 * c[hn])
    for j in range(1, hn):
        d[j] = Dual.of(c[j] - c[n - j])
        d[hn + j] = Dual.of(c[hn + j] + c[hn - j])
    a, b = d[:hn], d[hn:]
    integer_selfadj(logn, a)
    integer_selfadj(logn, b)
    return [x.half() for x in a + b]


def mul_fft(logn, a, b):
    hn = 1 << (logn - 1)
    for i in range(hn):
        ar, ai, br, bi = a[i], a[i + hn], b[i], b[i + hn]
        z = (ar + ai) * (br + bi)
        u = ar * br
        v = ai * bi
        a[i] = u - v
        a[i + hn] = (z - u) - v


def div_selfadj(logn, a, b):
    hn = 1 << (logn - 1)
    rs = []
    for i in range(hn):
        r = Dual.of(1).div_spec(b[i])
        rs.append(r)
        a[i] = a[i] * r
        a[i + hn] = a[i + hn] * r
    return rs


def mul_ixadj(logn, a, b):
    hn = 1 << (logn - 1)
    d = [None] * (2 * hn)
    for i in range(hn):
        bt = (b[i] * C["THETA"][hn + i]).half()
        m = C["MU"][hn + i]
        d[i] = bt * (a[i + hn] * m + a[i])
        d[i + hn] = bt * (a[i + hn] - a[i] * m)
    return d


def ldl(logn, a0, b1):
    hn = 1 << (logn - 1)
    d, e = [None] * hn, [None] * hn
    for i in range(hn):
        if logn == 1:
            e[i] = b1[i].div_spec(a0[i]).half()
        else:
            e[i] = b1[i].div_spec(C["THETA"][hn + i] * a0[i])
        d[i] = a0[i] - e[i] * b1[i]
    return d, e


def split_fft(logn, f):
    """Returns (f0, f1), each of length n/2."""
    assert logn >= 2
    hn = 1 << (logn - 1)
    qn = hn >> 1
    f0 = [None] * hn
    f1 = [None] * hn
    for i in range(qn):
        j = 2 * i
        re = f[j] - f[j + 1]
        im = f[j + hn] - f[j + hn + 1]
        f0[i] = (f[j] + f[j + 1]).half()
        f0[qn + i] = (f[j + hn] + f[j + hn + 1]).half()
        c, s = twiddle(hn, qn, i)
        if i & 1 == 0:
            u, v = re.ufmul(c) + im.ufmul(s), im.ufmul(c) - re.ufmul(s)
        else:
            u, v = im.ufmul(c) - re.ufmul(s), -(re.ufmul(c) + im.ufmul(s))
        f1[i] = u.half()
        f1[qn + i] = v.half()
    return f0, f1


def split_selfadj(logn, a):
    assert logn >= 2
    qn = 1 << (logn - 2)
    a0, b1 = [None] * qn, [None] * qn
    for i in range(qn):
        x, y = a[2 * i], a[2 * i + 1]
        a0[i] = (x + y).half()
        b1[i] = (x - y if i & 1 == 0 else y - x).ufmul(C["IRNJ"][qn + i])
    return a0, b1


def merge_fft(logn, f0, f1):
    assert logn >= 2
    hn = 1 << (logn - 1)
    qn = hn >> 1
    f = [None] * (2 * hn)
    for i in range(qn):
        re, im = f1[i], f1[qn + i]
        c, s = twiddle(hn, qn, i)
        if logn == 2:
            br, bi = (re - im).ufmul(s), (re + im).ufmul(s)
        elif i & 1 == 0:
            br, bi = re.ufmul(c) - im.ufmul(s), re.ufmul(s) + im.ufmul(c)
        else:
            br, bi = -(re.ufmul(s) + im.ufmul(c)), re.ufmul(c) - im.ufmul(s)
        j = 2 * i
        f[j] = f0[i] + br
        f[j + 1] = f0[i] - br
        f[j + hn] = f0[qn + i] + bi
        f[j + hn + 1] = f0[qn + i] - bi
    return f


# --- key material -------------------------------------------------------------

def decode_small(buf, nbits):
    out, acc, acc_len = [], 0, 0
    for byte in buf:
        acc |= byte << acc_len
        acc_len += 8
        while acc_len >= nbits:
            w = acc & ((1 << nbits) - 1)
            acc >>= nbits
            acc_len -= nbits
            out.append(w - (1 << nbits) if w >> (nbits - 1) else w)
    return out


def negacyclic(a, b):
    n = len(a)
    r = [0] * n
    for i, x in enumerate(a):
        if x:
            for j, y in enumerate(b):
                k = i + j
                if k < n:
                    r[k] += x * y
                else:
                    r[k - n] -= x * y
    return r


def adj(a):
    return [a[0]] + [-a[len(a) - i] for i in range(1, len(a))]


def _psi():
    # an element of order 1024 modulo q
    for g in range(2, Q):
        p = pow(g, (Q - 1) // 1024, Q)
        if pow(p, 512, Q) == Q - 1:
            return p
    raise AssertionError


def recover_big_g(f, g, big_f):
    """G with fG - gF = q, from the modular relation; verified over Z."""
    psi = _psi()
    pts = [pow(psi, 2 * j + 1, Q) for j in range(N)]

    def ev(p):
        out = []
        for x in pts:
            acc = 0
            for coef in reversed(p):
                acc = (acc * x + coef) % Q
            out.append(acc)
        return out

    ef, eg, eF = ev(f), ev(g), ev(big_f)
    eG = [eg[j] * eF[j] * pow(ef[j], Q - 2, Q) % Q for j in range(N)]
    ninv = pow(N, Q - 2, Q)
    G = []
    for i in range(N):
        acc = 0
        for j in range(N):
            acc += eG[j] * pow(pts[j], (2048 * 1024 - i) % 1024, Q)
        v = acc * ninv % Q
        G.append(v - Q if v > Q // 2 else v)
    lhs = [x - y for x, y in zip(negacyclic(f, G), negacyclic(g, big_f))]
    assert lhs == [Q] + [0] * (N - 1), "NTRU equation fails"
    return G


class Key:
    def __init__(self, sk):
        assert len(sk) == 1345 and sk[0] == 0x59
        self.f = decode_small(sk[1:385], 6)
        self.g = decode_small(sk[385:769], 6)
        self.F = decode_small(sk[769:1281], 8)
        assert len(self.f) == len(self.g) == len(self.F) == N
        self.G = recover_big_g(self.f, self.g, self.F)
        af, ag = adj(self.f), adj(self.g)
        gram = [x + y for x, y in zip(negacyclic(self.f, af), negacyclic(self.g, ag))]
        assert gram[0] <= 16822 and all(abs(v) <= 16822 for v in gram)
        self.gram = gram[:N // 2]
        self.cross = [x + y for x, y in zip(negacyclic(self.F, af), negacyclic(self.G, ag))]


def mulmod_centered(c, p):
    r = negacyclic(c, p)
    out = []
    for v in r:
        v %= Q
        out.append(v - Q if v > Q // 2 else v)
    return out
