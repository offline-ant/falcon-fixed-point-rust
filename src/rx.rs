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

impl Rx {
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
        Self::from_scaled(self.scaled() >> e)
    }

    #[inline]
    pub(crate) fn shl(self, e: u32) -> Self {
        // e <= 64. Split e = a+b so that even the boundary cases need
        // neither a shift by 64 nor a 128-bit variable-shift helper.
        let a = e >> 1;
        let b = e - a;
        let frac = self.frac();
        let lo = (frac << a) << b;
        // The carry into the integral word is frac >> (64-e), zero at e=0.
        let carry = (frac >> (32 - a)) >> (32 - b);
        let hi = ((u64::from(self.0[2]) << a) << b) | carry;
        let out = Self::words(lo as u32, (lo >> 32) as u32, hi as u32);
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
        // Each term is at most 96 bits; rounding of the fractional
        // product is the same even for a negative input (floor + frac).
        Self::fit((self.floor() as i128) * (b as i128) + ufmul(self.frac(), b) as i128)
    }

    // Precondition: b > 0 and the result does not overflow. C uses up to
    // three shifts with masked copies. For b >= 1 the initial right shift
    // already puts it in [1/2,1); for 0 < b < 1 that shift count is zero.
    // Once b is fractional, a left shift by clz64(frac(b)) has the same
    // low 96 bits as C's optional whole-word shift followed by its
    // sub-word shift. No discarded bit is ever restored.
    pub(crate) fn div_spec(self, b: Self) -> Self {
        let r = 32 - b.0[2].leading_zeros();
        let b = b.shr(r);
        let l = b.frac().leading_zeros();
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

impl Add for Rx {
    type Output = Self;
    #[inline]
    fn add(self, b: Self) -> Self {
        Self::fit(self.scaled() + b.scaled())
    }
}
impl Sub for Rx {
    type Output = Self;
    #[inline]
    fn sub(self, b: Self) -> Self {
        Self::fit(self.scaled() - b.scaled())
    }
}
impl Neg for Rx {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::fit(-self.scaled())
    }
}
impl Mul for Rx {
    type Output = Self;
    #[inline]
    fn mul(self, b: Self) -> Self {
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
        Self::fit(
            integral
                + (ah as i128) * (bl as i128)
                + (bh as i128) * (al as i128)
                + ufmul(al, bl) as i128,
        )
    }
}

// The C comments say "rounding toward -infinity", but the code adds
// 2^63 before dropping 64 bits: nearest, with ties toward +infinity.
// The greatest possible product is (2^64 - 1)^2, so the addition fits.
#[inline]
pub(crate) fn ufmul(a: u64, b: u64) -> u64 {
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
    fn left_shift_all_bits_and_counts() {
        for bit in 0..96 {
            for x in [1i128 << bit, !(1i128 << bit)] {
                let v = Rx::from_scaled(x);
                for e in 0..=64 {
                    assert_eq!(v.shl(e), Rx::from_scaled(v.scaled() << e));
                }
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
