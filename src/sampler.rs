//! Dynamic-tree sampler for the ordinary degree-512 profile (n=512).
//!
//! Port of Thomas Pornin's `sign_sampler.c` at c-fn-dsa-fx32.64
//! 10e9c031bce4705965305bb7e5923f8cd8e286e5 (Unlicense). Preserve both
//! the ordered sequence of rounded operations and the SHAKE byte cursor.
//! No expanded-key tree.
//!
//! Additions to the port (none changes a value, rounding or stream byte on
//! the states the pinned C can validly reach):
//!
//! * Range guards. `NUMERICS.md` section 3 proves that if no guard trips
//!   then no Q32.64 operation of the walk overflows, every `div_spec` and
//!   `sqrt_spec` precondition holds, the Bernoulli argument reduction cannot
//!   wrap and each sampled integer fits its `i16` slot. The guards are the
//!   runtime hypotheses of that proof; a trip abandons the walk (fail
//!   closed) instead of continuing on undefined numerics.
//! * `proposal` isolates the accept/reject integer arithmetic as a pure
//!   function. `NUMERICS.md` section 2 bounds its exact law.
//!
//! Guards compare secret-dependent values. They are not taken on valid
//! states, but this module makes no constant-time claim (see README).

use crate::{rx::Rx, shake::Shake256, xpoly};

/// Why a tree walk was abandoned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fault {
    /// A key-only quantity (tree metric, leaf, inverse sigma) left the
    /// range for which the arithmetic is specified.
    Key,
    /// A center of this attempt would not fit the `i16` sample storage.
    Center,
}

/// Tree metrics (Gram values and Schur complements) admitted by the walk:
/// integer part in `[512, 2^18)`. Exact values of a certified key lie in
/// `[q/16, 16q] = [768.06, 196624]`.
const METRIC_MIN: i64 = 512;
const METRIC_MAX: i64 = (1 << 18) - 1;
/// Inverse-sigma domain of the sampler analysis, `[0.5716, 0.78257]` in
/// units of 2^-64 (`proofs/samplerz.py` reads these two lines). Exact
/// leaves of a certified key give `[0.571686, 0.782565]`.
pub(crate) const ISIGMA_LO: u64 = 10544158912532379703;
pub(crate) const ISIGMA_HI: u64 = 14435868509762883808;
/// |floor(center)| admitted at a leaf; a proposal adds at most 19.
const CENTER_MAX: i32 = 32747;

/// True iff every value has its integer part in the metric range.
/// Accumulates instead of stopping at the first (secret) index.
pub(crate) fn metric_ok(d: &[Rx]) -> bool {
    let mut bad = 0i64;
    for x in d {
        let f = i64::from(x.floor());
        bad |= (f - METRIC_MIN) | (METRIC_MAX - f);
    }
    bad >= 0
}

const IQ: Rx = Rx::words(3827689952, 349496, 0);
const INV_2SQRSIGMA0: Rx = Rx::words(125273110, 647960451, 0);
const INV_SIGMA: Rx = Rx::words(3863772309, 25914413, 0);
const SIGMA_MIN: Rx = Rx::words(4154935963, 1193286641, 1);
const LOG2: Rx = Rx::words(3520035244, 2977044471, 0);
const INV_LOG2: Rx = Rx::words(3090145655, 1901360722, 1);

// 79-bit thresholds split into 31, 24 and 24 bits, most significant first.
const GAUSS0: [[u32; 3]; 18] = [
    [1375468055, 6936092, 9176346],
    [711562636, 1023934, 15582455],
    [289335016, 4826132, 14746371],
    [90749601, 12313548, 10843417],
    [21676598, 5732767, 9419414],
    [3908963, 11171514, 6206010],
    [529006, 11146683, 11891888],
    [53503, 15610582, 11661180],
    [4032, 7095613, 11671091],
    [225, 16701698, 407118],
    [9, 6787688, 1638204],
    [0, 4870085, 8687822],
    [0, 111406, 13946073],
    [0, 1887, 12017202],
    [0, 23, 11452285],
    [0, 0, 3689579],
    [0, 0, 25354],
    [0, 0, 129],
];

fn gaussian0(lo: u64, hi: u16) -> i32 {
    // lo's least significant bit is reserved for the bimodal sign.
    let a = ((lo >> 1) as u32) & 0x00ff_ffff;
    let b = ((lo >> 25) as u32) & 0x00ff_ffff;
    let c = (lo >> 49) as u32 | ((hi as u32) << 15);
    let mut z = 0;
    for [t2, t1, t0] in GAUSS0 {
        let carry = a.wrapping_sub(t0) >> 31;
        let carry = b.wrapping_sub(t1 + carry) >> 31;
        z += (c.wrapping_sub(t2 + carry) >> 31) as i32;
    }
    z
}

// Unlike Rx multiplication, the FACCT polynomial takes the *truncated*
// upper half of the unsigned 128-bit product at every step.
#[inline]
fn mulhi(x: u64, y: u64) -> u64 {
    let (a, b) = (x & 0xffff_ffff, x >> 32);
    let (c, d) = (y & 0xffff_ffff, y >> 32);
    let ad = a * d + ((a * c) >> 32);
    let bc = b * c;
    b * d + (ad >> 32) + (bc >> 32) + (((ad & 0xffff_ffff) + (bc & 0xffff_ffff)) >> 32)
}

fn expm_p63(x: u64, ccs: u64) -> u64 {
    // Coefficients from the FACCT implementation via sign_sampler.c.
    // Scale = 2^63 (x and ccs have scale 2^64).
    const P: [u64; 13] = [
        0x00000004741183A3,
        0x00000036548CFC06,
        0x0000024FDCBF140A,
        0x0000171D939DE045,
        0x0000D00CF58F6F84,
        0x000680681CF796E3,
        0x002D82D8305B0FEA,
        0x011111110E066FD0,
        0x0555555555070F00,
        0x155555555581FF00,
        0x400000000002B400,
        0x7FFFFFFFFFFF4800,
        0x8000000000000000,
    ];
    let mut y = P[0];
    for &p in &P[1..] {
        let t = mulhi(x, y);
        #[cfg(feature = "audit")]
        assert!(t <= p, "FACCT Horner step wrapped");
        y = p.wrapping_sub(t);
    }
    mulhi(ccs, y)
}

// For 0 <= x < 62 (all the sampler produces on its guarded domain) the
// reduction gives 0 <= r <= LOG2 + 2 ulp, so `r.frac()` is r itself, and
// the scaled exponential is at least 1, so the subtraction cannot wrap
// (NUMERICS.md 2.2-2.4). Outside that domain the result is unspecified.
fn ber_threshold(x: Rx, ccs: u64) -> u64 {
    let si = (x * INV_LOG2).floor();
    let r = x - Rx::of(si) * LOG2;
    let s = si as u32;
    let shift = (s | (63u32.wrapping_sub(s) >> 26)) & 63;
    let y = expm_p63(r.frac(), ccs);
    #[cfg(feature = "audit")]
    assert!(
        (0..=89).contains(&si) && r.floor() == 0 && r.frac() <= LOG2.frac() + 2 && y >= 1,
        "Bernoulli argument outside its analysed domain"
    );
    (y << 1).wrapping_sub(1) >> shift
}

// A proposal sees 10 CDT bytes followed by a big-endian comparison word.
// A mismatch in byte j (0-based) commits only j+1 comparison bytes;
// forcing the bottom bit in the XOR handles equality without a special case.
fn compare_word(x: u64, threshold: u64) -> (bool, usize) {
    let used = 1 + (((x ^ threshold) | 1).leading_zeros() / 8) as usize;
    (x < threshold, used)
}

const BLOCK: usize = 136; // one SHAKE256 rate
const WINDOW: usize = 18;
// Two separately reduced cursor components (each < BLOCK at a read).
const BUFFER: usize = 2 * BLOCK + WINDOW - 2;

/// The *logical* cursor across both walks. The underlying XOF is read ahead;
/// never resume it directly after a walk. Each retry starts a new XOF.
/// Neither addresses within this window nor refill timing are public.
pub(crate) struct Stream<'a, H: Shake256> {
    xof: &'a mut H,
    buf: [u8; BUFFER],
    // Minimum commitment: 10 proposal bytes and one comparison byte.
    pos: usize,
    // Additional committed comparison bytes, NOT discarded or padded.
    extra: usize,
}

impl<'a, H: Shake256> Stream<'a, H> {
    pub(crate) fn new(xof: &'a mut H) -> Self {
        Self {
            xof,
            buf: [0; BUFFER],
            // Fill in place on first use, not in a populated return temporary.
            pos: 2 * BLOCK,
            extra: 0,
        }
    }

    fn refill(&mut self) {
        self.buf.copy_within(BLOCK.., 0);
        self.xof.squeeze(&mut self.buf[BUFFER - BLOCK..]);
    }

    fn window(&mut self) -> &[u8; WINDOW] {
        // Schedule normal refills by proposal count, not the location of
        // the first mismatch. A whole block of extra commitments needs a
        // catch-up refill, never a shortage/retry. Both can be due at once.
        if self.pos >= BLOCK {
            if self.pos == 2 * BLOCK {
                self.xof.squeeze(&mut self.buf);
                self.pos = 0;
            } else {
                self.refill();
                self.pos -= BLOCK;
            }
        }
        if self.extra >= BLOCK {
            self.refill();
            self.extra -= BLOCK;
        }
        let start = self.pos + self.extra;
        self.buf[start..start + WINDOW].try_into().unwrap()
    }

    fn commit(&mut self, used: usize) {
        self.pos += 11;
        self.extra += used - 1;
    }
}

impl<H: Shake256> Drop for Stream<'_, H> {
    fn drop(&mut self) {
        crate::wipe::scrub(&mut self.buf);
        crate::wipe::scrub(core::slice::from_mut(&mut self.pos));
        crate::wipe::scrub(core::slice::from_mut(&mut self.extra));
    }
}

/// Per-leaf constants of the rejection step: `isigma^2/2` and
/// `ccs = sigma_min * isigma` (a fraction: the guard keeps it below 1).
#[derive(Clone, Copy)]
struct Scale {
    dss: Rx,
    ccs: u64,
}

impl Scale {
    fn new(isigma: Rx) -> Self {
        let c = isigma * SIGMA_MIN;
        #[cfg(feature = "audit")]
        assert!(c.floor() == 0, "ccs is not a fraction");
        Self {
            dss: (isigma * isigma).half(),
            ccs: c.frac(),
        }
    }
}

/// One proposal: sign bit `b`, half-Gaussian magnitude `z0` in 0..=18 and
/// the fractional center `r` in [0,1). Returns the candidate offset `z`
/// and the acceptance threshold `T`: the caller accepts iff a uniform
/// 64-bit integer is below `T`, i.e. with probability exactly `T/2^64`.
/// The operation order and each rounding are those of the pinned source.
fn proposal(b: i32, z0: i32, r: Rx, sc: Scale) -> (i32, u64) {
    let z = b + (2 * b - 1) * z0;
    let d = Rx::of(z) - r;
    let x = (d * d) * sc.dss - Rx::of(z0 * z0) * INV_2SQRSIGMA0;
    (z, ber_threshold(x, sc.ccs))
}

// Caller guarantees |floor(mu)| <= CENTER_MAX and isigma in the guarded
// domain. The loop has no deterministic iteration bound.
fn next(rng: &mut Stream<'_, impl Shake256>, mu: Rx, isigma: Rx) -> i32 {
    let s = mu.floor();
    let r = mu - Rx::of(s);
    let sc = Scale::new(isigma);
    loop {
        let bytes = rng.window();
        let lo = u64::from_le_bytes(bytes[..8].try_into().unwrap());
        let hi = u16::from_le_bytes([bytes[8], bytes[9]]);
        let x = u64::from_be_bytes(bytes[10..].try_into().unwrap());
        let (z, threshold) = proposal((lo & 1) as i32, gaussian0(lo, hi), r, sc);
        let (accept, used) = compare_word(x, threshold);
        rng.commit(used);
        if accept {
            return s.wrapping_add(z);
        }
    }
}

struct Walk<'a, 'x, H: Shake256> {
    rng: &'a mut Stream<'x, H>,
    dz: &'a mut [i16; 512],
    off: u16,
    right: bool,
    // False only in the synthetic-input differential test below.
    guard: bool,
}

impl<H: Shake256> Walk<'_, '_, H> {
    // Keep leaf arithmetic spills out of every level of the recursive walk.
    #[inline(never)]
    fn leaf(&mut self, tmp: &mut [Rx], init0: bool, noout: bool) -> Result<(), Fault> {
        // Symplectic subtree has reciprocal leaf, scaled by q^2. tmp[2] is
        // a guarded metric, hence a positive divisor with quotient < 2^19.
        let a = if self.right {
            Rx::of(151019521).div_spec(tmp[2])
        } else {
            tmp[2]
        };
        // sqrt_spec is specified on (6327, 16823) only.
        if self.guard && !(6328..=16822).contains(&a.floor()) {
            return Err(Fault::Key);
        }
        let isigma = a.sqrt_spec() * INV_SIGMA;
        if self.guard && (isigma.floor() != 0 || !(ISIGMA_LO..=ISIGMA_HI).contains(&isigma.frac()))
        {
            return Err(Fault::Key);
        }
        self.off -= 1;
        // Reverse the low 8 bits (256 leaf pairs visited in reverse order).
        let j = (self.off as u8).reverse_bits() as usize;
        for (i, k) in [j, j + 256].into_iter().enumerate() {
            let mut t = Rx::of(self.dz[k] as i32) * IQ;
            if !init0 {
                t = t + tmp[i];
            }
            // The integer returned is floor(t) + z with -18 <= z <= 19:
            // inside the guard it fits i16 and the i32 sum cannot wrap.
            if self.guard && !(-CENTER_MAX..=CENTER_MAX).contains(&t.floor()) {
                return Err(Fault::Center);
            }
            let z = next(self.rng, t, isigma);
            self.dz[k] = z as i16;
            if !noout {
                tmp[i] = t - Rx::of(z);
            }
        }
        Ok(())
    }

    // tmp: target t[n], self-adjoint metric a[n/2], scratch[n/2].
    // Returns u=t-z in tmp[..n] unless noout; always updates dz at leaves.
    // Precondition (guarded by the caller at the root, here for children):
    // every metric value is in the metric range.
    fn tree(&mut self, k: u32, tmp: &mut [Rx], init0: bool, noout: bool) -> Result<(), Fault> {
        if k == 1 {
            return self.leaf(tmp, init0, noout);
        }
        let n = 1usize << k;
        let h = n / 2;
        let q = h / 2;
        let (here, child) = tmp.split_at_mut(n);
        {
            let (a, tails) = child.split_at_mut(h);
            let (a0, b1) = tails.split_at_mut(q);
            xpoly::split_selfadj_fft(k, a0, b1, a);
            if !init0 {
                xpoly::split_fft(k, here, a);
            }
            // First child needs the Schur complement on the left tree,
            // the original a0 on the right. Save the other for child 2.
            // a0 is a mean of two guarded metrics; the Schur complement is
            // the only new metric and is guarded before any use.
            let (saved, l) = here[h..].split_at_mut(q);
            let schur_ok = if self.right {
                xpoly::LDL_fft(k - 1, saved, l, a0, b1);
                for x in l {
                    *x = -*x;
                }
                metric_ok(saved)
            } else {
                saved.copy_from_slice(a0);
                xpoly::LDL_fft(k - 1, a0, l, saved, b1);
                metric_ok(a0)
            };
            if self.guard && !schur_ok {
                return Err(Fault::Key);
            }
        }
        self.tree(k - 1, child, init0, false)?;
        let (delta, u1) = here.split_at_mut(h);
        {
            let (t, ab) = child.split_at_mut(h);
            ab.copy_from_slice(u1); // saved metric and L
            u1.copy_from_slice(t); // first child's residual
            if !init0 {
                t.copy_from_slice(delta);
            }
            xpoly::mul_iXadj_fft(k - 1, delta, u1, &ab[q..]);
            // delta = u1 * L. Update t0' = t0 + delta.
            if init0 {
                t.copy_from_slice(delta);
            } else {
                for (t, &d) in t.iter_mut().zip(delta.iter()) {
                    *t = *t + d;
                }
            }
        }
        self.tree(k - 1, child, false, noout)?;
        if !noout {
            let (u0, other) = child.split_at_mut(h);
            for (u, &d) in u0.iter_mut().zip(delta.iter()) {
                *u = *u - d;
            }
            other.copy_from_slice(u1);
            xpoly::merge_fft(k, here, u0, other);
        }
        Ok(())
    }
}

/// Sample one half of the basis. `tmp[512..768]` holds the root metric
/// (FFT of the Gram polynomial); for the left half `tmp[..512]` holds the
/// target. On `Err` the contents of `dz` and `tmp` are unspecified and the
/// attempt must not produce a signature.
pub(crate) fn sample(
    right: bool,
    rng: &mut Stream<'_, impl Shake256>,
    dz: &mut [i16; 512],
    tmp: &mut [Rx; 1024],
) -> Result<(), Fault> {
    if !metric_ok(&tmp[512..768]) {
        return Err(Fault::Key);
    }
    Walk {
        rng,
        dz,
        off: 256,
        right,
        guard: true,
    }
    .tree(9, tmp, right, !right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shake::ReferenceShake256;

    #[test]
    fn gaussian_strict_boundaries() {
        let z = |v: u128, b: u64| gaussian0((v as u64) << 1 | b, (v >> 63) as u16);
        assert_eq!(z(0, 0), 18);
        assert_eq!(z((1u128 << 79) - 1, 0), 0);
        for (i, [a, b, c]) in GAUSS0.into_iter().enumerate() {
            let t = (a as u128) << 48 | (b as u128) << 24 | c as u128;
            for bit in [0, 1] {
                assert_eq!(z(t - 1, bit), i as i32 + 1);
                assert_eq!(z(t, bit), i as i32);
                assert_eq!(z(t + 1, bit), i as i32);
            }
        }
    }

    #[test]
    fn expm_boundary() {
        // Truncation (not Rx rounding) in products and FACCT endpoints.
        for a in [
            0,
            1,
            1 << 31,
            (1 << 32) - 1,
            1 << 32,
            1 << 63,
            u64::MAX - 1,
            u64::MAX,
        ] {
            for b in [0, 1, (1 << 32) - 1, 1 << 63, u64::MAX] {
                assert_eq!(mulhi(a, b), (((a as u128) * (b as u128)) >> 64) as u64);
            }
        }
        assert_eq!(expm_p63(0, u64::MAX), (1 << 63) - 1);
        assert_eq!(expm_p63(0, 0), 0);
        assert_eq!(
            expm_p63(LOG2.frac() - 1, 0xc19fe3e6a3a29b24),
            0x3067f8f9a8e8ab99
        );
        // x = 64 is outside the sampler domain (x < 62): capped shift only.
        #[cfg(not(feature = "audit"))]
        assert_eq!(ber_threshold(Rx::of(64), u64::MAX), 1);
    }

    #[test]
    fn window_matches_lazy_reader() {
        // Force every mismatch position and equality at every refill offset.
        // Compare both the decision and the following logical proposal bytes.
        for start in 0..=2 * BLOCK {
            let mut reference = ReferenceShake256::new();

            let mut data = [0; 2 * BLOCK + 2 * WINDOW];
            reference.squeeze(&mut data);
            for k in 0..=8 {
                for bit in [1, 128] {
                    let mut xof = ReferenceShake256::new();

                    let mut rng = Stream::new(&mut xof);
                    for _ in 0..start {
                        rng.window();
                        rng.pos += 1;
                    }
                    let bytes = *rng.window();
                    assert_eq!(bytes, data[start..start + WINDOW]);
                    let x = u64::from_be_bytes(bytes[10..].try_into().unwrap());
                    let mut t = x.to_be_bytes();
                    if k < 8 {
                        t[k] ^= bit;
                    }
                    let mut n = 0;
                    let expected = t
                        .iter()
                        .find_map(|&t| {
                            let b = data[start + 10 + n];
                            n += 1;
                            (b != t).then_some(b < t)
                        })
                        .unwrap_or(false);
                    let (ok, used) = compare_word(x, u64::from_be_bytes(t));
                    assert_eq!((ok, used), (expected, n));
                    rng.commit(used);
                    assert_eq!(
                        &rng.window()[..],
                        &data[start + 10 + n..start + 10 + n + WINDOW]
                    );
                }
            }
        }
    }

    #[test]
    fn scheduled_and_catch_up_refills() {
        // Maximal commitments force repeated catch-ups; interleave small
        // ones. Compare every window, including when both counters wrap.
        let mut xof = ReferenceShake256::new();

        let mut expected = [0; 18 * 512];
        xof.squeeze(&mut expected);
        let mut xof = ReferenceShake256::new();

        let mut stream = Stream::new(&mut xof);
        let mut offset = 0;
        let mut both = false;
        for j in 0..512 {
            both |= stream.pos >= BLOCK && stream.extra >= BLOCK;
            assert_eq!(stream.window(), &expected[offset..offset + WINDOW]);
            let blocks = (11 * j) / BLOCK + (offset - 11 * j) / BLOCK;
            let base = blocks * BLOCK;
            assert_eq!(stream.buf, expected[base..base + BUFFER]);
            let used = if j % 3 == 0 { 1 } else { 8 };
            stream.commit(used);
            offset += 10 + used;
        }
        assert!(both);
    }

    #[test]
    fn proposal_matches_model() {
        // Same public inputs and digest as proofs/vectors.py: the integer
        // model analysed in NUMERICS.md section 2 and this code agree on
        // every threshold (4104 scales x 38 proposals, domain corners
        // included). With `--features audit` the reduction and FACCT
        // range assertions run on all of them.
        let mut stream = ReferenceShake256::new();
        stream.absorb(b"falcon-fx512/sampler-model/v1");

        let mut digest = ReferenceShake256::new();
        let mut one = |r: u64, s: u64| {
            let sc = Scale::new(Rx::words(s as u32, (s >> 32) as u32, 0));
            let r = Rx::words(r as u32, (r >> 32) as u32, 0);
            for b in 0..2 {
                for z0 in 0..19 {
                    let (z, t) = proposal(b, z0, r, sc);
                    digest.absorb(&z.to_le_bytes());
                    digest.absorb(&t.to_le_bytes());
                }
            }
        };
        for _ in 0..4096 {
            let mut buf = [0; 16];
            stream.squeeze(&mut buf);
            let r = u64::from_le_bytes(buf[..8].try_into().unwrap());
            let s = u64::from_le_bytes(buf[8..].try_into().unwrap());
            one(r, ISIGMA_LO + s % (ISIGMA_HI - ISIGMA_LO + 1));
        }
        for s in [ISIGMA_LO, ISIGMA_HI] {
            for r in [0, 1, 1 << 63, u64::MAX] {
                one(r, s);
            }
        }

        let mut out = [0; 32];
        digest.squeeze(&mut out);
        assert_eq!(
            out,
            [
                0x5b, 0x04, 0xd6, 0x61, 0xd6, 0xa0, 0x70, 0x33, 0x1f, 0xf7, 0x99, 0xff, 0xfd, 0xf2,
                0xe1, 0x54, 0x42, 0xde, 0x85, 0x83, 0x5f, 0xf8, 0x36, 0x03, 0x0d, 0x6a, 0x82, 0xd0,
                0xbd, 0x2b, 0x2e, 0xdc
            ]
        );
    }

    #[test]
    fn reduction_never_wraps_near_multiples_of_log2() {
        // NUMERICS.md 2.2: for 0 <= x < 62 the reduced argument is in
        // [0, LOG2 + 2 ulp]. Probe every multiple of the stored LOG2 and
        // its neighbours; a negative remainder would wrap `frac()`.
        let ulp = Rx::words(1, 0, 0);
        for k in 0..90 {
            let base = Rx::of(k) * LOG2;
            for d in -3i32..=3 {
                let mut x = base;
                for _ in 0..d.abs() {
                    x = if d < 0 { x - ulp } else { x + ulp };
                }
                if x.floor() < 0 {
                    continue;
                }
                let si = (x * INV_LOG2).floor();
                let r = x - Rx::of(si) * LOG2;
                assert!((0..=89).contains(&si));
                assert!(r.floor() == 0 && r.frac() <= LOG2.frac() + 2, "k={k} d={d}");
            }
        }
    }

    #[test]
    fn guards_fail_closed() {
        let lo = Rx::of(512);
        let hi = Rx::words(u32::MAX, u32::MAX, (1 << 18) - 1);
        assert!(metric_ok(&[lo, hi, Rx::of(12289)]));
        for bad in [
            Rx::words(u32::MAX, u32::MAX, 511),
            Rx::of(1 << 18),
            Rx::ZERO,
            Rx::of(-1),
            Rx::of(i32::MIN),
            Rx::of(i32::MAX),
        ] {
            assert!(!metric_ok(&[lo, bad, hi]));
        }
        // A root metric outside the range is refused before any draw.
        let mut rng = ReferenceShake256::new();

        let mut rng = Stream::new(&mut rng);
        let mut dz = [0; 512];
        let mut tmp = [Rx::ZERO; 1024];
        assert_eq!(sample(true, &mut rng, &mut dz, &mut tmp), Err(Fault::Key));
        // In-range metrics whose leaves are outside the sqrt domain: a
        // flat Gram value of 600 gives left leaves of 600.
        for x in &mut tmp[512..768] {
            *x = Rx::of(600);
        }
        assert_eq!(sample(false, &mut rng, &mut dz, &mut tmp), Err(Fault::Key));
        // Flat q: every leaf is q and sigma is in the domain; a target far
        // outside the i16 range trips the center guard instead.
        let mut tmp = [Rx::ZERO; 1024];
        for x in &mut tmp[512..768] {
            *x = Rx::of(12289);
        }
        for x in &mut tmp[..256] {
            *x = Rx::of(40000);
        }
        assert_eq!(
            sample(false, &mut rng, &mut dz, &mut tmp),
            Err(Fault::Center)
        );
        // The same tree with a zero target samples normally.
        let mut tmp = [Rx::ZERO; 1024];
        for x in &mut tmp[512..768] {
            *x = Rx::of(12289);
        }
        assert_eq!(sample(false, &mut rng, &mut dz, &mut tmp), Ok(()));
        assert!(dz.iter().all(|&z| (-19..=19).contains(&z)));
    }

    #[test]
    #[cfg(not(feature = "audit"))]
    fn both_subtree_transcripts() {
        // Direct differential vectors for x_ffsamp_fft_{left,right} on
        // synthetic FFT inputs. Pinned C logs LE16(dz), then LE96(u) iff
        // right, then the next 32 stream bytes; hash this with SHAKE256.
        const DIGEST: [[u8; 32]; 2] = [
            [
                0x5a, 0x2d, 0x9e, 0x8c, 0x4b, 0x3b, 0x4b, 0xcc, 0x57, 0x76, 0x0e, 0x94, 0x4f, 0xeb,
                0xed, 0x66, 0x94, 0x5b, 0x76, 0x4c, 0xfb, 0xeb, 0x0b, 0x9f, 0x5e, 0x38, 0x12, 0xba,
                0x04, 0xcc, 0xde, 0xcb,
            ],
            [
                0x1c, 0x71, 0xfc, 0x8c, 0x54, 0x20, 0x93, 0xb6, 0x8d, 0x98, 0xef, 0x52, 0xb1, 0xe7,
                0xed, 0x92, 0x42, 0x9f, 0xbd, 0x25, 0xb6, 0xe2, 0xa6, 0x6d, 0x9e, 0xd5, 0xc9, 0x67,
                0xf8, 0x89, 0xeb, 0xd0,
            ],
        ];
        for right in [false, true] {
            let mut rng = ReferenceShake256::new();
            rng.absorb(b"sampler tree/512");

            let mut rng = Stream::new(&mut rng);
            let mut dz = [0; 512];
            let mut tmp = [Rx::ZERO; 1024];
            for i in 0..512 {
                dz[i] = (73 * i % 12289) as i16 - 6144;
                tmp[i] = Rx::words(0x12345678, 0xabcdef01, ((i % 7) as i32 - 3) as u32);
            }
            for i in 0..256 {
                tmp[512 + i] = Rx::words(0x90807060, 0x50403020, 12000 + (37 * i % 1500) as u32);
            }
            // Synthetic metrics are outside the certified ranges: the
            // guards are bypassed to keep this C differential vector.
            Walk {
                rng: &mut rng,
                dz: &mut dz,
                off: 256,
                right,
                guard: false,
            }
            .tree(9, &mut tmp, right, !right)
            .unwrap();
            let mut d = ReferenceShake256::new();
            for z in dz {
                d.absorb(&z.to_le_bytes());
            }
            if right {
                for x in &tmp[..512] {
                    d.absorb(&x.frac().to_le_bytes());
                    d.absorb(&x.floor().to_le_bytes());
                }
            }
            let mut buf = [0; 32];
            for b in &mut buf {
                *b = rng.window()[0];
                rng.pos += 1;
            }
            d.absorb(&buf);

            d.squeeze(&mut buf);
            assert_eq!(buf, DIGEST[right as usize]);
        }
    }
    #[test]
    fn upstream_sampler_sequence() {
        // First sixteen KAT_SAMPLER_512_{MU,INVSIGMA,OUT} tuples from
        // test_fndsa.c, with FPR mantissas and scaling shifts converted
        // directly into fixed-point (64 + binary exponent). Public seed.
        let mut rng = ReferenceShake256::new();
        rng.absorb(&[
            0x97, 0xE0, 0xA2, 0x37, 0x71, 0x24, 0x1D, 0x1D, 0x67, 0xD3, 0x20, 0xDC, 0x78, 0xB9,
            0x67, 0x13, 0xD6, 0xD2, 0x2A, 0x12, 0x13, 0xBB, 0xD7, 0x27, 0x1D, 0xA7, 0x89, 0x61,
            0xF4, 0x95, 0xD9, 0x7E, 0xFC, 0xDF, 0x61, 0x24, 0x83, 0x1C, 0x6F, 0xBD, 0x00,
        ]);

        let mut nonce = [0; 40];
        rng.squeeze(&mut nonce);
        assert_eq!(
            nonce,
            [
                0x21, 0x58, 0x62, 0xEC, 0x78, 0xDD, 0x57, 0xF2, 0xCC, 0x86, 0xDC, 0xE0, 0x2E, 0xCE,
                0x34, 0x34, 0xA8, 0x80, 0x15, 0x36, 0x0E, 0x05, 0x5A, 0x5A, 0x04, 0xC4, 0xEF, 0xD7,
                0x40, 0x2D, 0x87, 0x04, 0xE2, 0x8E, 0x35, 0xA8, 0x72, 0xC6, 0x0D, 0xAA
            ]
        );
        let real = |mantissa: i64, shift: u32| {
            let raw = (mantissa as i128) << shift;
            Rx::words(raw as u32, (raw >> 32) as u32, (raw >> 64) as u32)
        };
        let kat: [(i64, u32, i64, u32, i32); 16] = [
            (-0x139db0b6fc3017, 18, 0x127f10740babfa, 11, -78),
            (0x10109a521e4a04, 16, 0x127f10740babfa, 11, 13),
            (-0x15f5a07b9b45df, 17, 0x1285d7f985f6e6, 11, -42),
            (-0x19117f49fce7d3, 17, 0x1285d7f985f6e6, 11, -51),
            (-0x155b465dc24834, 16, 0x127f34feb7fe33, 11, -23),
            (-0x197455a314ccea, 16, 0x127f34feb7fe33, 11, -29),
            (-0x1b6f11c5a76c3c, 17, 0x1285f9bfe98e7c, 11, -57),
            (-0x11e94a2fbd2da8, 17, 0x1285f9bfe98e7c, 11, -37),
            (-0x1939f4bab36296, 16, 0x1291d41ab5cf91, 11, -25),
            (0x1e6911aa441350, 14, 0x1291d41ab5cf91, 11, 7),
            (-0x1947649ab1ad3f, 17, 0x12982aeee900c5, 11, -51),
            (-0x169af4e2c27dec, 18, 0x12982aeee900c5, 11, -90),
            (-0x1aa8a14dbdafe0, 17, 0x129202c964043f, 11, -53),
            (-0x1d5ed6a9a8cb86, 18, 0x129202c964043f, 11, -117),
            (-0x12e0fe0ac1d4fc, 17, 0x1298568b3b4bf3, 11, -39),
            (-0x1ff60d193577b1, 12, 0x1298568b3b4bf3, 11, -5),
        ];
        let mut rng = Stream::new(&mut rng);
        for (m, em, v, ev, z) in kat {
            assert_eq!(next(&mut rng, real(m, em), real(v, ev)), z);
        }
    }
}
