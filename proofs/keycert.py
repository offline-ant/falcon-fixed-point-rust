#!/usr/bin/env python3
"""Per-key certificate: tree precision and an all-history center-error bound.

For ONE key (f, g, F, G) this evaluates the key-dependent part of the signer
(Gram and mixed FFTs, top inverse, both dynamic trees down to the inverse
sigmas) in the integer model and in exact-graph interval arithmetic, then
evaluates the error recursion of NUMERICS.md section 4. The result holds for
every message, challenge and sequence of sampled integers in which no range
guard trips; it does not rely on the key certificate or on NTRU identities.

What it does NOT show: that the exact graph is Falcon's ffSampling (see
NUMERICS.md, assumption A1), or anything uniform over keys.
"""
import struct
import sys
from fractions import Fraction as Fr
from multiprocessing import Pool

import graph as g
from graph import Dual
from iv import I, log2_up
from samplerz import ISIGMA_HI, ISIGMA_LO

U = g.U
u = Fr(1, U)
SQRT2_UP = I.of(2).sqrt().hif
RESID = 19  # |center - sampled integer| <= 19 for every proposal


def rt(x):
    """Rational upper bound of sqrt(x)."""
    return I.of(x).sqrt().hif


def cmod(re, im):
    """Upper bound of |re + i im| for intervals."""
    return rt(re.mag() ** 2 + im.mag() ** 2)


class Node:
    __slots__ = ("k", "c1", "c0", "lam", "lam_fx", "dlam", "bt", "isig", "init0",
                 "nbar", "tbar", "A", "B", "rho", "s0", "s1", "m", "mg")


def build(k, a, right, init0, leaves, guard):
    nd = Node()
    nd.k, nd.init0 = k, init0
    if k == 1:
        m = Dual.of(g.QQ).div_spec(a[0]) if right else a[0]
        guard["leaf_lo"] = min(guard["leaf_lo"], m.fx)
        guard["leaf_hi"] = max(guard["leaf_hi"], m.fx)
        nd.isig = m.sqrt_spec() * g.INV_SIGMA
        leaves.append(nd.isig)
        nd.c1 = nd.c0 = None
        return nd
    a0, b1 = g.split_selfadj(k, a)
    d, l = g.ldl(k - 1, a0, b1)
    for x in d + a0:
        guard["metric_lo"] = min(guard["metric_lo"], x.fx)
        guard["metric_hi"] = max(guard["metric_hi"], x.fx)
    if right:
        l = [-x for x in l]
        m1, m0 = a0, d
    else:
        m1, m0 = d, a0
    hn = 1 << (k - 2)
    lam = lam_fx = dlam = bt_sup = Fr(0)
    for i in range(hn):
        bt = (l[i] * g.C["THETA"][hn + i]).half()
        mu = g.C["MU"][hn + i]
        # L = bt (1 - i mu): modulus of exact, of fixed-point, of the difference
        lam = max(lam, cmod(bt.ex, bt.ex * mu.ex))
        btf, muf = Fr(bt.fx, U), Fr(mu.fx, U)
        lam_fx = max(lam_fx, rt(btf * btf * (1 + muf * muf)))
        dlam = max(dlam, cmod(I.of(btf) - bt.ex, I.of(btf * muf) - bt.ex * mu.ex))
        bt_sup = max(bt_sup, abs(btf))
    nd.lam, nd.lam_fx, nd.dlam, nd.bt = lam, lam_fx, dlam, bt_sup
    nd.c1 = build(k - 1, m1, right, init0, leaves, guard)
    nd.c0 = build(k - 1, m0, right, False, leaves, guard)
    return nd


def residual_norms(nd):
    """nbar >= nu(fixed-point residual returned by the node), any history."""
    if nd.k == 1:
        nd.nbar = RESID * SQRT2_UP
        nd.m = nd.mg = Fr(0)
        return
    residual_norms(nd.c1)
    residual_norms(nd.c0)
    nd.m = (nd.bt + 1) * u * SQRT2_UP / 2  # (bt+1) u / sqrt2, rounded up
    nd.mg = SQRT2_UP * u + u * nd.c1.nbar
    nd.nbar = rt((nd.c0.nbar + nd.lam_fx * nd.c1.nbar + nd.m) ** 2 + nd.c1.nbar ** 2) + nd.mg


def target_norms(nd, t):
    """tbar >= nu(fixed-point target handed to the node, without offsets)."""
    nd.tbar = t
    if nd.k == 1:
        return
    if nd.init0:
        nd.s0 = nd.s1 = Fr(0)
        t1 = Fr(0)
        t0 = nd.lam_fx * nd.c1.nbar + nd.m
    else:
        nd.s0 = u
        t1 = (t + SQRT2_UP * u) / (1 - u)
        nd.s1 = SQRT2_UP * u + u * t1
        t0 = t + nd.s0 + nd.lam_fx * nd.c1.nbar + nd.m
    target_norms(nd.c1, t1)
    target_norms(nd.c0, t0)


def error_bounds(nd, omega):
    """(A, B, rho): leaf error l2 <= A nu(E) + B; residual error = E + rho."""
    if nd.k == 1:
        nd.A, nd.B, nd.rho = Fr(1), SQRT2_UP * omega, SQRT2_UP * omega
        return
    error_bounds(nd.c1, omega)
    error_bounds(nd.c0, omega)
    c1, c0 = nd.c1, nd.c0
    kappa = nd.s0 + nd.lam * (nd.s1 + c1.rho) + c1.nbar * nd.dlam + nd.m
    b1 = c1.A * nd.s1 + c1.B
    b0 = c0.A * kappa + c0.B
    # spectral norm of [[A1, 0], [A0 lam, A0]]
    tr = c1.A ** 2 + c0.A ** 2 * (1 + nd.lam ** 2)
    det = (c1.A * c0.A) ** 2
    nd.A = rt((tr + rt(tr * tr - 4 * det)) / 2)
    nd.B = rt(b1 * b1 + b0 * b0)
    nd.rho = rt((nd.s0 + c0.rho) ** 2 + (nd.s1 + c1.rho) ** 2) + nd.mg


def max_center(nd, acc=Fr(0)):
    if nd.k == 1:
        return nd.tbar
    return max(max_center(nd.c1), max_center(nd.c0))


def certify(sk):
    key = g.Key(sk)
    g.Stats.peak = 0
    D = g.fft_selfadj(9, key.gram)
    B = g.fft_int32(9, key.cross)
    rs = [Dual.of(1).div_spec(x) for x in D]
    guard = {"metric_lo": min(x.fx for x in D), "metric_hi": max(x.fx for x in D),
             "leaf_lo": 1 << 95, "leaf_hi": 0}
    gam = gam_fx = dgam = Fr(0)
    rtop2 = Fr(0)
    ratio = Fr(0)
    for i in range(256):
        rf = Fr(rs[i].fx, U)
        bre, bim = Fr(B[i].fx, U), Fr(B[i + 256].fx, U)
        inv = 1 / D[i].ex
        mre, mim = B[i].ex * inv, B[i + 256].ex * inv
        gam = max(gam, cmod(mre, mim))
        bmod = rt(bre * bre + bim * bim)
        gam_fx = max(gam_fx, rf * bmod)
        dgam = max(dgam, cmod(I.of(rf * bre) - mre, I.of(rf * bim) - mim))
        e = u * bmod * SQRT2_UP / 2 + Fr(1804, 1000) * u  # |rho1 B| + |rho2|
        rtop2 += e * e
        ratio = max(ratio, max(abs(bre), abs(bim)) / Fr(D[i].fx, U))
    rtop = rt(rtop2 / 256)

    leaves_r, leaves_l = [], []
    right = build(9, D, True, True, leaves_r, guard)
    left = build(9, D, False, False, leaves_l, guard)
    omega = 6144 * g.IQ.err().mag()
    residual_norms(right)
    residual_norms(left)
    target_norms(right, Fr(0))
    target_norms(left, gam_fx * right.nbar + rtop)
    error_bounds(right, omega)
    error_bounds(left, omega)
    a_left = gam * right.rho + right.nbar * dgam + rtop
    s_right = right.B
    s_left = left.A * a_left + left.B
    total = rt(s_right ** 2 + s_left ** 2)
    isig = leaves_r + leaves_l
    rel = [(s.err() / s.ex).mag() for s in isig]
    # The key-only run-time guards of the Rust signer hold for this key.
    if not (512 * U <= guard["metric_lo"] and guard["metric_hi"] < (1 << 18) * U):
        raise g.RangeError("guard G1/G2: tree metric outside [512, 2^18)")
    if ratio > 32:
        raise g.RangeError("guard G3: mixed term above 32 D")
    if not (6328 * U <= guard["leaf_lo"] and guard["leaf_hi"] < 16823 * U):
        raise g.RangeError("guard G4: leaf outside the sqrt domain")
    if not all(ISIGMA_LO <= s.fx <= ISIGMA_HI for s in isig):
        raise g.RangeError("guard G4: inverse sigma outside the sampler domain")
    lam_all = []

    def collect(nd):
        if nd.k > 1:
            lam_all.append((nd.lam, nd.lam_fx, nd.dlam))
            collect(nd.c1)
            collect(nd.c0)
    collect(right)
    collect(left)
    return {
        "dt_l2": total,
        "dt_rms": total / 32,
        "dsig_max": max(rel),
        "dsig_rms": rt(sum(x * x for x in rel) / len(rel)),
        "isig_lo": min(s.fx for s in isig),
        "isig_hi": max(s.fx for s in isig),
        "lam": max(x[0] for x in lam_all),
        "lam_fx": max(x[1] for x in lam_all),
        "dlam": max(x[2] for x in lam_all),
        "gamma": gam,
        "dgamma": dgam,
        "ratio": ratio,
        "rtop": rtop,
        "amp_left": left.A,
        "nbar": max(right.nbar, left.nbar),
        "center": Fr(1, 2) + max(max_center(right), max_center(left)),
        "metric_lo": Fr(guard["metric_lo"], U),
        "metric_hi": Fr(guard["metric_hi"], U),
        "leaf_lo": Fr(guard["leaf_lo"], U),
        "leaf_hi": Fr(guard["leaf_hi"], U),
        "peak": Fr(g.Stats.peak, U),
    }


def _one(sk):
    try:
        return certify(sk)
    except g.RangeError as e:
        return str(e)


def load(path):
    data = open(path, "rb").read()
    for rec, off in ((31041, 0), (6702, 32), (2274, 32)):
        if len(data) % rec == 0 and data[off] == 0x59:
            return [data[i * rec + off:i * rec + off + 1345] for i in range(len(data) // rec)]
    raise SystemExit("unrecognized key file")


def main(argv):
    path = argv[1] if len(argv) > 1 else str(g.ROOT / "target/history/rust.bin")
    limit = int(argv[2]) if len(argv) > 2 else None
    keys = load(path)[:limit]
    with Pool() as pool:
        res = pool.map(_one, keys, chunksize=1)
    bad = [i for i, r in enumerate(res) if isinstance(r, str)]
    for i in bad:
        print("key %d: NOT CERTIFIED: %s" % (i, res[i]))
    ok = [r for r in res if not isinstance(r, str)]
    lg = lambda x: "2^%.2f" % log2_up(x)
    worst = lambda f: max(r[f] for r in ok)
    least = lambda f: min(r[f] for r in ok)
    for i, r in enumerate(ok[:4]):
        print("example %d: all-history center error rms <= %s (l2 %s); sigma rel err max %s rms %s; "
              "amplification %.3f; worst residual norm %.1f; worst |center| %.1f"
              % (i, lg(r["dt_rms"]), lg(r["dt_l2"]), lg(r["dsig_max"]), lg(r["dsig_rms"]),
                 float(r["amp_left"]), float(r["nbar"]), float(r["center"])))
    print("%d keys certified, %d failed (%s)" % (len(ok), len(bad), path))
    if not ok:
        return 1
    print("  all-history center error: rms <= %s, l2 (hence every single center) <= %s" % (lg(worst("dt_rms")), lg(worst("dt_l2"))))
    print("  relative sigma error: max <= %s, per-key rms <= %s" % (lg(worst("dsig_max")), lg(worst("dsig_rms"))))
    print("  inverse sigma in [%.9f, %.9f]; leaf metric in [%.3f, %.3f]"
          % (least("isig_lo") / U, worst("isig_hi") / U, float(least("leaf_lo")), float(worst("leaf_hi"))))
    print("  tree metric in [%.3f, %.3f]; sup|L| exact %.6f fixed %.6f; sup|L_fx - L| <= %s"
          % (float(least("metric_lo")), float(worst("metric_hi")), float(worst("lam")), float(worst("lam_fx")), lg(worst("dlam"))))
    print("  top multiplier sup|B/D| %.4f, error <= %s; max |B component|/D %.4f; top rounding nu <= %s"
          % (float(worst("gamma")), lg(worst("dgamma")), float(worst("ratio")), lg(worst("rtop"))))
    print("  worst-case (any history) residual norm <= %.1f, |center| <= %.1f; left-tree amplification <= %.3f"
          % (float(worst("nbar")), float(worst("center")), float(worst("amp_left"))))
    print("  key-only fixed-point peak |value| %s" % lg(worst("peak")))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
