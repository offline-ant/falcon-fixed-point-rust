#!/usr/bin/env python3
"""Replay recorded public signing histories through the dual graph.

Input: target/history/rust.bin written by scripts/history.sh (24 public test
keys; per key sk, challenge, 1024 centers, 1024 inverse sigmas, 1024 sampled
integers, in sampling order). For each trace this script

  1. recomputes every center and inverse sigma with the integer model and
     requires all 96 bits to equal the Rust (= C) trace: this ties graph.py
     and fxmodel.py to the implementation on these inputs;
  2. evaluates the exact graph with the SAME sampled integers in interval
     arithmetic and reports enclosed center and sigma errors.

Item 2 is a measurement on 24 histories with rigorous error enclosures, not
a bound over all histories; keycert.py derives per-key bounds.
"""
import struct
import sys
from fractions import Fraction as Fr

import graph as g
from graph import Dual
from iv import I, log2_up


class Replay:
    def __init__(self, zs):
        self.zs = zs
        self.pos = 0
        self.centers = []
        self.isigmas = []

    def next_z(self, center, isigma):
        z = self.zs[self.pos]
        self.pos += 1
        self.centers.append(center)
        self.isigmas.append(isigma)
        return z


class Walk:
    def __init__(self, right, dz, src):
        self.right = right
        self.dz = dz
        self.off = 256
        self.src = src

    def leaf(self, t, a, init0, noout):
        m = Dual.of(g.QQ).div_spec(a[0]) if self.right else a[0]
        isigma = m.sqrt_spec() * g.INV_SIGMA
        self.off -= 1
        j = g.rev(self.off & 0xFF, 8)
        out = [None, None]
        for i, k in enumerate((j, j + 256)):
            c = Dual.of(self.dz[k]) * g.IQ
            if not init0:
                c = c + t[i]
            z = self.src.next_z(c, isigma)
            if not -32768 <= z <= 32767:
                raise g.RangeError("sampled integer does not fit i16")
            self.dz[k] = z
            out[i] = c - Dual.of(z)
        return None if noout else out

    def tree(self, k, t, a, init0, noout):
        if k == 1:
            return self.leaf(t, a, init0, noout)
        a0, b1 = g.split_selfadj(k, a)
        t0 = t1 = None
        if not init0:
            t0, t1 = g.split_fft(k, t)
        d, l = g.ldl(k - 1, a0, b1)
        if self.right:
            l = [-x for x in l]
            m1, m0 = a0, d
        else:
            m1, m0 = d, a0
        u1 = self.tree(k - 1, t1, m1, init0, False)
        delta = g.mul_ixadj(k - 1, u1, l)
        t0p = delta if init0 else [x + y for x, y in zip(t0, delta)]
        u0 = self.tree(k - 1, t0p, m0, False, noout)
        if noout:
            return None
        u0 = [x - y for x, y in zip(u0, delta)]
        return g.merge_fft(k, u0, u1)


def sign_path(key, challenge, src):
    cf = g.mulmod_centered(challenge, key.f)
    cF = g.mulmod_centered(challenge, key.F)
    z1 = list(cf)
    z0 = [-v for v in cF]
    D = g.fft_selfadj(9, key.gram)
    t = Walk(True, z1, src).tree(9, None, D, True, False)
    g.div_selfadj(9, t, D)
    B = g.fft_int32(9, key.cross)
    g.mul_fft(9, t, B)
    Walk(False, z0, src).tree(9, t, D, False, True)
    return z0, z1


def rd96(b):
    lo, hi = struct.unpack("<Qi", b)
    return (hi << 64) | lo


def main(path):
    data = open(path, "rb").read()
    rec = 1345 + 1024 + 12288 + 12288 + 4096
    assert len(data) % rec == 0
    n = len(data) // rec
    worst_c_rms = worst_s_rms = worst_c = worst_s = Fr(0)
    big_center = 0
    for i in range(n):
        row = data[i * rec:(i + 1) * rec]
        sk = row[:1345]
        ch = list(struct.unpack("<512H", row[1345:2369]))
        mu = [rd96(row[2369 + 12 * j:2381 + 12 * j]) for j in range(1024)]
        isg = [rd96(row[14657 + 12 * j:14669 + 12 * j]) for j in range(1024)]
        zs = list(struct.unpack("<1024i", row[26945:]))
        key = g.Key(sk)
        src = Replay(zs)
        g.Stats.peak = 0
        sign_path(key, ch, src)
        assert src.pos == 1024
        assert [c.fx for c in src.centers] == mu, "center mismatch with Rust trace"
        assert [s.fx for s in src.isigmas] == isg, "inverse sigma mismatch with Rust trace"
        ce = [c.err().mag() for c in src.centers]
        big_center = max(big_center, max(abs(c.fx) for c in src.centers))
        se = [(s.err() / s.ex).mag() for s in src.isigmas]
        c_rms = I.of(sum(x * x for x in ce) / 1024).sqrt().hif
        s_rms = I.of(sum(x * x for x in se) / 1024).sqrt().hif
        worst_c_rms, worst_s_rms = max(worst_c_rms, c_rms), max(worst_s_rms, s_rms)
        worst_c, worst_s = max(worst_c, max(ce)), max(worst_s, max(se))
        print("key %2d: bit-exact with trace; center err rms 2^%.2f max 2^%.2f; sigma rel err rms 2^%.2f max 2^%.2f; peak |value| 2^%.1f"
              % (i, log2_up(c_rms), log2_up(max(ce)), log2_up(s_rms), log2_up(max(se)),
                 log2_up(Fr(g.Stats.peak, g.U))))
        sys.stdout.flush()
    print("%d traces: worst per-key center rms 2^%.2f, sigma rms 2^%.2f; largest single center error 2^%.2f, sigma 2^%.2f"
          % (n, log2_up(worst_c_rms), log2_up(worst_s_rms), log2_up(worst_c), log2_up(worst_s)))
    print("largest |center| in these traces: %.1f (guard G5 admits 32747)" % (big_center / g.U))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else str(g.ROOT / "target/history/rust.bin"))
