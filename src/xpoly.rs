//! Polynomial operations for the ordinary 512 signer, ported from Pornin's
//! c-fn-dsa-fx32.64 `sign_xpoly.c` at 10e9c031bce4705965305bb7e5923f8cd8e286e5
//! (Unlicense). Complex FFTs use split real/imaginary halves. A self-adjoint
//! FFT contains only its real half. The LDL and iXadj operations work on
//! children of the degree-512 root (degree at most 256).
#![allow(non_snake_case)]

use crate::rx::Rx;
mod tables;
use tables::{IRNJ, MU, RNJ, SIN, THETA};

/// First half-degree coefficients of a self-adjoint input have already been
/// converted to *integral* Rx values in `d`. The initial butterflies are only
/// adds and doubles: moving the integer-to-Rx conversion ahead of them is
/// exact, including the low 32 bits of the integer part in case of overflow.
/// In particular, we do not shift any signed C value or type-pun scratch.
fn integer_selfadj(logn: u32, d: &mut [Rx]) {
    if logn == 1 {
        return;
    }
    let hn = 1 << (logn - 1);
    let qn = hn / 2;
    // Interleaved splits; multiply each odd half by X+1.
    for lk in 0..logn - 2 {
        let k = 1 << lk;
        let dk = 2 * k;
        for i in (dk..hn).step_by(dk).rev() {
            for j in i..i + k {
                d[j + k] = d[j + k] + d[j - k];
            }
        }
        for x in &mut d[k..dk] {
            *x = *x + *x;
        }
    }
    // Last split and first merge are one product (not two rounded ops).
    const SQRT2: Rx = Rx::words(4089235721, 1779033703, 1);
    for j in 0..qn {
        let xz = d[j + qn] * SQRT2;
        d[j + qn] = d[j] - xz;
        d[j] = d[j] + xz;
    }
    for lm in 1..logn - 1 {
        let k = 1 << (logn - 2 - lm);
        let m = 1 << lm;
        for j in 0..m {
            let start = 2 * j * k;
            for i in start..start + k {
                let xz = d[i + k] * RNJ[m + j];
                d[i + k] = d[i] - xz;
                d[i] = d[i] + xz;
            }
        }
    }
}

pub(crate) fn FFT_int16_selfadj(logn: u32, d: &mut [Rx], a: &[i16]) {
    for j in 0..1 << (logn - 1) {
        d[j] = Rx::of(i32::from(a[j]));
    }
    integer_selfadj(logn, d);
}

pub(crate) fn FFT_int32(logn: u32, d: &mut [Rx], c: &[i32]) {
    let n = 1 << logn;
    let hn = n / 2;
    // Real and imaginary self-adjoint halves of 2*c. Explicit wrapping
    // uses two's-complement arithmetic, as in the pinned SIMD paths.
    d[0] = Rx::of(c[0].wrapping_mul(2));
    d[hn] = Rx::of(c[hn].wrapping_mul(2));
    for j in 1..hn {
        d[j] = Rx::of(c[j].wrapping_sub(c[n - j]));
        d[hn + j] = Rx::of(c[hn + j].wrapping_add(c[hn - j]));
    }
    let (a, b) = d[..n].split_at_mut(hn);
    integer_selfadj(logn, a);
    integer_selfadj(logn, b);
    for x in &mut d[..n] {
        *x = x.half();
    }
}

pub(crate) fn add(logn: u32, a: &mut [Rx], b: &[Rx]) {
    for i in 0..1 << logn {
        a[i] = a[i] + b[i];
    }
}
pub(crate) fn sub(logn: u32, a: &mut [Rx], b: &[Rx]) {
    for i in 0..1 << logn {
        a[i] = a[i] - b[i];
    }
}
pub(crate) fn neg(logn: u32, a: &mut [Rx]) {
    for x in &mut a[..1 << logn] {
        *x = -*x;
    }
}

pub(crate) fn mul_fft(logn: u32, a: &mut [Rx], b: &[Rx]) {
    let hn = 1 << (logn - 1);
    for i in 0..hn {
        let (ar, ai, br, bi) = (a[i], a[i + hn], b[i], b[i + hn]);
        // RXC_MUL: three products, not a four-product complex multiply.
        let z = (ar + ai) * (br + bi);
        let u = ar * br;
        let v = ai * bi;
        a[i] = u - v;
        a[i + hn] = (z - u) - v;
    }
}

pub(crate) fn div_selfadj_spec_fft(logn: u32, a: &mut [Rx], b: &[Rx]) {
    let hn = 1 << (logn - 1);
    for i in 0..hn {
        let r = Rx::of(1).div_spec(b[i]);
        a[i] = a[i] * r;
        a[i + hn] = a[i + hn] * r;
    }
}

pub(crate) fn mul_iXadj_fft(logn: u32, d: &mut [Rx], a: &[Rx], b: &[Rx]) {
    let hn = 1 << (logn - 1);
    for i in 0..hn {
        let bt = (b[i] * THETA[hn + i]).half();
        let m = MU[hn + i];
        d[i] = bt * (a[i + hn] * m + a[i]);
        d[i + hn] = bt * (a[i + hn] - a[i] * m);
    }
}

pub(crate) fn LDL_fft(logn: u32, d: &mut [Rx], e: &mut [Rx], a0: &[Rx], b1: &[Rx]) {
    let hn = 1 << (logn - 1);
    for i in 0..hn {
        // At degree 2 divide first and halve the rounded quotient.
        e[i] = if logn == 1 {
            b1[i].div_spec(a0[i]).half()
        } else {
            b1[i].div_spec(THETA[hn + i] * a0[i])
        };
        d[i] = a0[i] - e[i] * b1[i];
    }
}

pub(crate) fn split_fft(logn: u32, f: &mut [Rx], f1: &mut [Rx]) {
    if logn == 1 {
        f1[0] = f[1];
        return;
    }
    let hn = 1 << (logn - 1);
    let qn = hn / 2;
    for i in 0..qn {
        let j = 2 * i;
        let re = f[j] - f[j + 1];
        let im = f[j + hn] - f[j + hn + 1];
        f[j] = (f[j] + f[j + 1]).half();
        f[j + hn] = (f[j + hn] + f[j + hn + 1]).half();
        let c = SIN[hn - 1 - (i >> 1)];
        let s = SIN[qn + (i >> 1)];
        // Apply the twiddle to the odd half. Negations must follow the
        // rounded products: moving them into ufmul changes halfway ties.
        let (u, v) = if i & 1 == 0 {
            (re.ufmul(c) + im.ufmul(s), im.ufmul(c) - re.ufmul(s))
        } else {
            (im.ufmul(c) - re.ufmul(s), -(re.ufmul(c) + im.ufmul(s)))
        };
        f1[i] = u.half();
        f1[qn + i] = v.half();
    }
    // Remove the holes between even-half elements.
    for i in 1..hn {
        f[i] = f[2 * i];
    }
}

pub(crate) fn split_selfadj_fft(logn: u32, a0: &mut [Rx], b1: &mut [Rx], a: &[Rx]) {
    if logn == 1 {
        a0[0] = a[0];
        b1[0] = Rx::ZERO;
        return;
    }
    let qn = 1 << (logn - 2);
    for i in 0..qn {
        let (x, y) = (a[2 * i], a[2 * i + 1]);
        a0[i] = (x + y).half();
        b1[i] = (if i & 1 == 0 { x - y } else { y - x }).ufmul(IRNJ[qn + i]);
    }
}

pub(crate) fn merge_fft(logn: u32, f: &mut [Rx], f0: &[Rx], f1: &[Rx]) {
    if logn == 1 {
        f[0] = f0[0];
        f[1] = f1[0];
        return;
    }
    let hn = 1 << (logn - 1);
    let qn = hn / 2;
    for i in 0..qn {
        let (re, im) = (f1[i], f1[qn + i]);
        let c = SIN[hn - 1 - (i >> 1)];
        let s = SIN[qn + (i >> 1)];
        let (br, bi) = if logn == 2 {
            // Special butterfly: sum first to round the product just once.
            ((re - im).ufmul(s), (re + im).ufmul(s))
        } else if i & 1 == 0 {
            (re.ufmul(c) - im.ufmul(s), re.ufmul(s) + im.ufmul(c))
        } else {
            (-(re.ufmul(s) + im.ufmul(c)), re.ufmul(c) - im.ufmul(s))
        };
        let j = 2 * i;
        f[j] = f0[i] + br;
        f[j + 1] = f0[i] - br;
        f[j + hn] = f0[qn + i] + bi;
        f[j + hn + 1] = f0[qn + i] - bi;
    }
}

#[cfg(test)]
mod tests;
