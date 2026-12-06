//! Signed Q32.64 for the standard dynamic Falcon signer.
//!
//! Port of Thomas Pornin's public-domain `sign_inner.h` and `sign_rx.c`
//! (c-fn-dsa-fx32.64, 10e9c031bce4705965305bb7e5923f8cd8e286e5).
//! The three words are in order of increasing significance; we do not
//! reinterpret memory. Arithmetic results retain the low 96 bits. This
//! defines machine behavior on overflow, not a license to ignore the
//! signer's range preconditions. There are no tables indexed by secret
//! data in this module. Timing of widened multiplies, leading_zeros and
//! variable shifts (including backend helpers) needs target-specific
//! analysis. Defined arithmetic is not a constant-time claim.
//!
//! With the test-only cargo feature `audit`, every add, subtract, negate,
//! multiply and left shift panics if its mathematical result is outside
//! the signed 96-bit range, and `sqrt_spec` checks that each Newton
//! iterate is a fraction. The feature exists to observe the range
//! theorem of `NUMERICS.md` on test inputs; it must not be enabled in a
//! signer (it panics, and its checks are not constant-time).

use core::ops::{Add, Mul, Neg, Sub};

#[cfg_attr(test, derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Rx([u32; 3]);

// A column of at most five 32-bit terms and a small incoming carry.
// Accumulate the two half-columns separately: neither sum needs a carry
// instruction, even on a 32-bit machine with no carry flag.
#[inline(always)]
fn column<const N: usize>(terms: [u32; N], carry: u32) -> (u32, u32) {
    let mut lo = carry;
    let mut hi = 0;
    for t in terms {
        lo += t & 0xffff;
        hi += t >> 16;
    }
    hi += lo >> 16;
    ((lo & 0xffff) | (hi << 16), hi >> 16)
}

// Fold into 16 bits before subtracting one. Only zero sets bit 31.
#[inline]
fn zero_mask(x: u32) -> u32 {
    let folded = (x >> 16) | (x & 0xffff);
    ((folded.wrapping_sub(1) as i32) >> 31) as u32
}

// A nonzero bit-scan input needs no zero-case fixup from the backend.
#[inline]
fn clz(x: u32) -> u32 {
    (x | 1).leading_zeros() + (zero_mask(x) & 1)
}

// Split any normalization count 0..=64 into three counts <= 24. This
// avoids a variable wide shift or conditional move of a whole word.
#[inline]
fn subcounts(e: u32) -> [u32; 3] {
    let t = e >> 2;
    let u = (e - t) >> 1;
    [t, u, e - t - u]
}

impl Rx {
    // Audit uses the widened range check AND compares both implementations.
    const USE_COLUMNS: bool = cfg!(target_pointer_width = "32") && !cfg!(feature = "audit");
    pub(crate) const ZERO: Self = Self::of(0);

    pub(crate) const fn words(lo: u32, mid: u32, hi: u32) -> Self {
        Self([lo, mid, hi])
    }

    pub(crate) const fn of(x: i32) -> Self {
        Self::words(0, 0, x as u32)
    }

    pub(crate) const fn floor(self) -> i32 {
        self.0[2] as i32
    }

    pub(crate) const fn frac(self) -> u64 {
        (self.0[1] as u64) << 32 | self.0[0] as u64
    }

    // Sign-extended integer in units of 2^-64, always fits in i128.
    pub(crate) const fn scaled(self) -> i128 {
        ((self.floor() as i128) << 64) | self.frac() as i128
    }

    const fn from_scaled(x: i128) -> Self {
        Self::words(x as u32, (x >> 32) as u32, (x >> 64) as u32)
    }

    // Result of an operation whose mathematical value is `x`. All callers
    // keep |x| far below 2^127, so `x` itself is exact.
    #[inline]
    fn fit(x: i128) -> Self {
        #[cfg(feature = "audit")]
        assert!(
            (-(1i128 << 95)..(1i128 << 95)).contains(&x),
            "Q32.64 operation left the signed 96-bit range"
        );
        Self::from_scaled(x)
    }

    #[inline]
    pub(crate) fn half(self) -> Self {
        self.shr(1)
    }

    // Normalization counts are at most 64 (including clz(0)). Larger
    // intermediate high bits shifted out on the left are not part of
    // the low 96-bit result. No native word size is assumed.
    #[inline]
    pub(crate) fn shr(self, e: u32) -> Self {
        // The cross-word contribution is zero for a zero count, without a shift by 32.
        subcounts(e).into_iter().fold(self, |v, s| {
            let cross = |x: u32| (x << (31 - s)) << 1;
            Self::words(
                (v.0[0] >> s) | cross(v.0[1]),
                (v.0[1] >> s) | cross(v.0[2]),
                (v.floor() >> s) as u32,
            )
        })
    }

    #[inline]
    pub(crate) fn shl(self, e: u32) -> Self {
        let out = subcounts(e).into_iter().fold(self, |v, s| {
            let cross = |x: u32| (x >> (31 - s)) >> 1;
            Self::words(
                v.0[0] << s,
                (v.0[1] << s) | cross(v.0[0]),
                (v.0[2] << s) | cross(v.0[1]),
            )
        });
        #[cfg(feature = "audit")]
        {
            let shifted = self.scaled() << e;
            assert_eq!(shifted >> e, self.scaled(), "audit shift lost high bits");
            assert_eq!(out.scaled(), Self::fit(shifted).scaled());
        }
        out
    }

    #[inline]
    pub(crate) fn ufmul(self, b: u64) -> Self {
        self * Self::words(b as u32, (b >> 32) as u32, 0)
    }

    // Precondition: b > 0 and the result does not overflow. C uses up to
    // three shifts with masked copies. For b >= 1 the initial right shift
    // already puts it in [1/2,1); for 0 < b < 1 that shift count is zero.
    // Once b is fractional, a left shift by clz64(frac(b)) has the same
    // low 96 bits as C's optional whole-word shift followed by its
    // sub-word shift. No discarded bit is ever restored.
    pub(crate) fn div_spec(self, b: Self) -> Self {
        let r = 32 - clz(b.0[2]);
        let b = b.shr(r);
        let mid = b.0[1];
        let low_mask = zero_mask(mid);
        let l = (low_mask & 32) + clz(mid | (b.0[0] & low_mask));
        let a = self.shr(r).shl(l);
        let bf = b.shl(l).frac();
        #[cfg(feature = "audit")]
        assert!(
            b.floor() == 0 && bf >> 63 == 1,
            "div_spec divisor not positive"
        );

        const C32_17: Rx = Rx::words(3789677026, 3789677025, 1);
        const C48_17: Rx = Rx::words(3537031891, 3537031890, 2);
        let mut x = C48_17 - C32_17.ufmul(bf);
        for _ in 0..5 {
            x = x + (Self::of(1) - x.ufmul(bf)) * x;
        }
        a * x
    }

    // Upstream precondition: 6327 < self < 16823. Iterate on a
    // fractional reciprocal square root. In particular the final RIGHT
    // SHIFT of xf discards six bits before the last multiplication.
    pub(crate) fn sqrt_spec(self) -> Self {
        // C shifts the 96-bit encoding logically here (the operand is
        // assumed positive). Preserve that operation literally.
        let bits = self.scaled() as u128 & ((1u128 << 96) - 1);
        let b = Self::from_scaled((bits >> 12) as i128);
        let mut xf = 11805916207174113034u64;
        for _ in 0..8 {
            let y = (Self::of(3) - b.ufmul(ufmul(xf, xf))).half();
            let x = y.ufmul(xf);
            #[cfg(feature = "audit")]
            assert!(x.floor() == 0, "sqrt_spec iterate is not a fraction");
            xf = x.frac();
        }
        self.ufmul(xf >> 6)
    }
}

impl Rx {
    // Adding the complement with carry-in 1 implements subtraction.
    #[inline]
    fn add_words(self, rhs: Self, complement: u32) -> Self {
        let b = rhs.0.map(|x| x ^ complement);
        let (lo, c) = column([self.0[0], b[0]], complement & 1);
        let (mid, c) = column([self.0[1], b[1]], c);
        Self::words(lo, mid, self.0[2].wrapping_add(b[2]).wrapping_add(c))
    }

    // Columns of the product in radix 2^32. Only the top digit of
    // each operand is signed. Keep columns 2..4 after rounding column 1.
    #[inline(always)]
    fn mul_words(self, b: Self) -> Self {
        let [x, y, z] = self.0;
        let [u, v, w] = b.0;
        let uu = |x: u32, y: u32| u64::from(x) * u64::from(y);
        let su = |x: u32, y: u32| (i64::from(x as i32) * i64::from(y)) as u64;
        let high = |p: u64| (p >> 32) as u32;
        let (xv, yu, yv) = (uu(x, v), uu(y, u), uu(y, v));
        let (wx, zu, wy, zv) = (su(w, x), su(z, u), su(w, y), su(z, v));
        let (_, c) = column([high(uu(x, u)), xv as u32, yu as u32, 1 << 31], 0);
        let (lo, c) = column([high(xv), high(yu), yv as u32, wx as u32, zu as u32], c);
        let (mid, c) = column([high(yv), high(wx), high(zu), wy as u32, zv as u32], c);
        // wx and zu start in column 2; sign-extend them into column 4.
        let hi = z
            .wrapping_mul(w)
            .wrapping_add(c)
            .wrapping_add(high(wy))
            .wrapping_add(high(zv))
            .wrapping_sub((wx >> 63) as u32)
            .wrapping_sub((zu >> 63) as u32);
        Self::words(lo, mid, hi)
    }
}
impl Add for Rx {
    type Output = Self;
    #[inline]
    fn add(self, b: Self) -> Self {
        if Self::USE_COLUMNS {
            self.add_words(b, 0)
        } else {
            let out = Self::fit(self.scaled() + b.scaled());
            #[cfg(feature = "audit")]
            assert_eq!(out.0, self.add_words(b, 0).0);
            out
        }
    }
}
impl Sub for Rx {
    type Output = Self;
    #[inline]
    fn sub(self, b: Self) -> Self {
        if Self::USE_COLUMNS {
            self.add_words(b, u32::MAX)
        } else {
            let out = Self::fit(self.scaled() - b.scaled());
            #[cfg(feature = "audit")]
            assert_eq!(out.0, self.add_words(b, u32::MAX).0);
            out
        }
    }
}
impl Neg for Rx {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::ZERO - self
    }
}
impl Mul for Rx {
    type Output = Self;
    #[inline]
    fn mul(self, b: Self) -> Self {
        if Self::USE_COLUMNS {
            return self.mul_words(b);
        }
        // a = ah + al/2^64. Only al*bl loses bits on rescaling.
        // Reduce the integral term mod 2^32 before combining it with
        // the cross terms; the sum then fits comfortably in i128.
        let (ah, al) = (self.floor(), self.frac());
        let (bh, bl) = (b.floor(), b.frac());
        #[cfg(not(feature = "audit"))]
        let integral = (ah.wrapping_mul(bh) as i128) << 64;
        // |ah*bh| <= 2^62: the unreduced sum still fits an i128.
        #[cfg(feature = "audit")]
        let integral = (i128::from(ah) * i128::from(bh)) << 64;
        let out = Self::fit(
            integral
                + (ah as i128) * (bl as i128)
                + (bh as i128) * (al as i128)
                + wide_ufmul(al, bl) as i128,
        );
        #[cfg(feature = "audit")]
        assert_eq!(out.0, self.mul_words(b).0);
        out
    }
}

#[inline]
fn ufmul(a: u64, b: u64) -> u64 {
    Rx::words(a as u32, (a >> 32) as u32, 0).ufmul(b).frac()
}

// Add half before dropping 64 bits: nearest, ties toward +infinity.
// The greatest possible product is (2^64 - 1)^2, so the addition fits.
#[inline]
fn wide_ufmul(a: u64, b: u64) -> u64 {
    (((a as u128) * (b as u128) + (1u128 << 63)) >> 64) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(feature = "audit"))]
    fn rounding_and_overflow_edges() {
        let epsilon = Rx::words(1, 0, 0);
        let min = Rx::of(i32::MIN);
        let max = Rx::words(u32::MAX, u32::MAX, i32::MAX as u32);
        assert_eq!((max + epsilon).0, min.0);
        assert_eq!((min - epsilon).0, max.0);
        assert_eq!((-min).0, min.0);
        assert_eq!((-epsilon).floor(), -1);
        assert_eq!((-epsilon).half().0, (-epsilon).0);
        assert_eq!(epsilon.half().0, Rx::ZERO.0);
        assert_eq!(ufmul(u64::MAX, u64::MAX), u64::MAX - 1);
        assert_eq!(ufmul(1, 1 << 63), 1);
        assert_eq!(ufmul(1, (1 << 63) - 1), 0);
    }

    #[test]
    #[cfg(not(feature = "audit"))]
    fn shift_all_bits_and_counts() {
        for bit in 0..96 {
            for x in [1i128 << bit, !(1i128 << bit)] {
                let v = Rx::from_scaled(x);
                for e in 0..=64 {
                    assert_eq!(v.shr(e), Rx::from_scaled(v.scaled() >> e));
                    assert_eq!(v.shl(e), Rx::from_scaled(v.scaled() << e));
                }
            }
        }
    }

    #[test]
    fn columns_match_widened_arithmetic() {
        // Include both signs, extreme carries, half-word boundaries and
        // low zeros next to negative high words (sign extension of zero).
        let digits = [0, 1, 0xffff, 0x10000, 0x7fff_ffff, 0x8000_0000, u32::MAX];
        let words = || {
            digits.into_iter().flat_map(|x| {
                digits
                    .into_iter()
                    .flat_map(move |y| digits.into_iter().map(move |z| Rx::words(x, y, z)))
            })
        };
        for a in words() {
            for b in words() {
                let (ah, bh) = (a.floor() as i128, b.floor() as i128);
                let (al, bl) = (a.frac(), b.frac());
                let product = ((ah * bh) << 64)
                    + ah * bl as i128
                    + bh * al as i128
                    + i128::from(wide_ufmul(al, bl));
                assert_eq!(a.mul_words(b), Rx::from_scaled(product));
                assert_eq!(a.add_words(b, 0), Rx::from_scaled(a.scaled() + b.scaled()));
                assert_eq!(
                    a.add_words(b, u32::MAX),
                    Rx::from_scaled(a.scaled() - b.scaled())
                );
            }
        }
    }

    #[test]
    #[cfg(feature = "audit")]
    #[should_panic(expected = "audit shift lost high bits")]
    fn audit_shift_checks_before_narrowing() {
        Rx::of(1).shl(64); // would become zero in i128
    }

    // Public, synthetic inputs. Reference values were computed by an
    // offline C program including sign_inner.h and linking sign_rx.c
    // from the pin above (native Clang -O2 -fno-strict-aliasing). Each
    // hex literal is exactly one rx, printed high word first. For each
    // row apply rx_mul(c,a,b), rx_div_spec(c,a,b) or rx_sqrt_spec(c,a)
    // respectively and compare all three output words. All division and
    // root probes are inside the documented domains. This checks exact
    // operation/rounding agreement, not a worst-case precision bound.
    #[test]
    #[cfg(not(feature = "audit"))]
    fn pinned_mul() {
        #[rustfmt::skip]
        let vectors: &[(i128,i128,i128)] = &[
            (0x00000000_00000000_00000000, 0x00000000_00000000_00000000, 0x00000000_00000000_00000000),
            (0xffffffff_ffffffff_ffffffff, 0x00000000_80000000_00000000, 0x00000000_00000000_00000000),
            (0x00000000_00000000_00000001, 0x00000000_80000000_00000000, 0x00000000_00000000_00000001),
            (0xffffffff_ffffffff_ffffffff, 0x00000000_80000000_00000001, 0xffffffff_ffffffff_ffffffff),
            (0x00000000_00000000_00000001, 0x00000000_7fffffff_ffffffff, 0x00000000_00000000_00000000),
            (0x00000000_ffffffff_ffffffff, 0x00000000_ffffffff_ffffffff, 0x00000000_ffffffff_fffffffe),
            (0xa0761d64_78bd642f_50928e41, 0xe7037ed1_a0b428db_e14a48f1, 0x6f4ef40f_3347e876_3558c36e),
            (0x80000000_00000000_00000000, 0xffffffff_00000000_00000000, 0x80000000_00000000_00000000),
            (0x7fffffff_ffffffff_ffffffff, 0x7fffffff_ffffffff_ffffffff, 0xffffffff_ffffffff_00000000),
            (0x80000000_00000000_00000001, 0x80000000_00000000_00000001, 0xffffffff_ffffffff_00000000),
            (0x7fffffff_ffffffff_ffffffff, 0x80000000_00000000_00000001, 0x00000000_00000001_00000000),
            (0xfffffffe_ffffffff_ffffffff, 0xfffffffe_ffffffff_ffffffff, 0x00000001_00000000_00000002),
            (0xffffffff_fffffffe_ffffffff, 0x00000000_00000001_00000001, 0xffffffff_ffffffff_ffffffff),
        ];
        for &(a, b, c) in vectors {
            let a = Rx::from_scaled(a);
            let b = Rx::from_scaled(b);
            assert_eq!((a * b).0, Rx::from_scaled(c).0);
            assert_eq!(
                a.ufmul(b.frac()).0,
                (a * Rx::from_scaled(b.frac() as i128)).0
            );
        }
    }
    #[test]
    #[cfg(not(feature = "audit"))]
    fn pinned_division() {
        #[rustfmt::skip]
        let vectors: &[(i128,i128,i128)] = &[
            (0x00000000_00000000_00000001, 0x00000000_00000000_00000001, 0x00000001_00000000_00000000),
            (0xffffffff_ffffffff_ffffffff, 0x00000000_00000000_00000001, 0xffffffff_00000000_00000000),
            (0xffffffff_ffffffff_fffffffd, 0x00000000_00000000_00000002, 0xfffffffe_80000000_00000000),
            (0x00000000_00000000_00000004, 0x00000000_00000000_00000003, 0x00000001_55555555_55555555),
            (0xffffffff_ffffffff_c0000000, 0x00000000_00000000_80000001, 0xffffffff_80000000_fffffffe),
            (0xffffffff_e0000000_00000001, 0x00000000_00000000_ffffffff, 0xdfffffff_e0000000_e0000001),
            (0x00000000_ffffffff_ffffffff, 0x00000000_7fffffff_ffffffff, 0x00000002_00000000_00000002),
            (0x00000001_00000000_00000001, 0x00000000_80000000_00000000, 0x00000002_00000000_00000002),
            (0x00000000_80000000_00000000, 0x00000000_80000000_00000001, 0x00000000_ffffffff_fffffffe),
            (0x00000005_66666666_66666666, 0x00000000_ffffffff_ffffffff, 0x00000005_66666666_6666666b),
            (0xffffffff_cccccccc_cccccccd, 0x00000001_00000000_00000000, 0xffffffff_cccccccc_cccccccc),
            (0x00000000_ffffffff_ffffffff, 0x00000001_00000000_00000001, 0x00000000_ffffffff_fffffffe),
            (0x000004d2_00000000_00000001, 0x0000162e_00000000_00000013, 0x00000000_37a2f11f_1c0b2e70),
            (0xffff10bd_00000000_000000b9, 0x00020621_00000000_000003e8, 0xffffffff_89c8c442_91ff983e),
            (0x80000000_00000000_00000003, 0x7fffffff_ffffffff_ffffffff, 0xfffffffe_ffffffff_ffffffff),
        ];
        for &(a, b, c) in vectors {
            let a = Rx::from_scaled(a);
            let b = Rx::from_scaled(b);
            assert_eq!((a.div_spec(b)).0, Rx::from_scaled(c).0);
        }
    }
    #[test]
    fn pinned_sqrt() {
        #[rustfmt::skip]
        let vectors: &[(i128,i128)] = &[
            (0x000018b7_00000000_00000001, 0x0000004f_8add723c_6867df9e),
            (0x00001fff_ffffffff_ffffffff, 0x0000005a_827999fc_ef324000),
            (0x00002000_00000000_00000000, 0x0000005a_827999fc_ef324000),
            (0x00002710_00000000_00000000, 0x00000063_ffffffff_fffff9c0),
            (0x00003039_55555555_55555555, 0x0000006f_1c0bd509_702a3121),
            (0x000041b6_ffffffff_ffffffff, 0x00000081_b4191a7b_55b511db),
        ];
        for &(a, c) in vectors {
            let a = Rx::from_scaled(a);
            assert_eq!((a.sqrt_spec()).0, Rx::from_scaled(c).0);
        }
    }
}
