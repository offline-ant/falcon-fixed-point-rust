//! Public synthetic intermediates, not signing keys. Serialized outputs from
//! unmodified sign_xpoly.c at the pinned revision, compared at all supported
//! depths (including split, special degree-4 merge, LDL, reciprocal paths).
use super::*;
use crate::shake::{ReferenceShake256, Shake256};

fn emit(hash: &mut ReferenceShake256, a: &[Rx]) {
    for &v in a {
        hash.absorb(&v.frac().to_le_bytes());
        hash.absorb(&v.floor().to_le_bytes());
    }
}

#[test]
fn pinned_intermediates() {
    let mut hash = ReferenceShake256::new();
    for k in 1..=9 {
        let n = 1 << k;
        let h = n / 2;
        let q = (n / 4).max(1);
        let ints: [i32; 512] = core::array::from_fn(|i| (i as i32 * 7919 % 10007) - 5777);
        let shorts: [i16; 256] = core::array::from_fn(|i| ((i * 97 % 1009) as i16) - 331);
        let mut t = [Rx::ZERO; 512];
        let mut u = t;
        let mut w = t;
        let mut z = t;
        FFT_int32(k, &mut t, &ints);
        emit(&mut hash, &t[..n]);
        if k == 9 {
            FFT_int16_selfadj(k, &mut w, &shorts);
            emit(&mut hash, &w[..h]);
        }
        split_fft(k, &mut t, &mut u);
        emit(&mut hash, &t[..h]);
        emit(&mut hash, &u[..h]);
        merge_fft(k, &mut w, &t, &u);
        emit(&mut hash, &w[..n]);
        let x: [Rx; 512] = core::array::from_fn(|i| {
            let i = i as u32;
            Rx::words(
                i.wrapping_mul(0x12345679),
                (i + 1).wrapping_mul(0xfebdc987),
                (i % 31).wrapping_sub(15),
            )
        });
        let y: [Rx; 512] = core::array::from_fn(|i| {
            let i = i as u32;
            Rx::words(
                (i + 3).wrapping_mul(0x83268769),
                (i + 17).wrapping_mul(0x21334193),
                i % 89 + 11000,
            )
        });
        mul_fft(k, &mut w, &x);
        emit(&mut hash, &w[..n]);
        div_selfadj_spec_fft(k, &mut w, &y);
        emit(&mut hash, &w[..n]);
        split_selfadj_fft(k, &mut t, &mut u, &x);
        emit(&mut hash, &t[..q]);
        emit(&mut hash, &u[..q]);
        if k <= 8 {
            LDL_fft(k, &mut w, &mut z, &y, &x);
            emit(&mut hash, &w[..h]);
            emit(&mut hash, &z[..h]);
            mul_iXadj_fft(k, &mut w, &x, &z);
            emit(&mut hash, &w[..n]);
        }
    }

    let mut out = [0; 32];
    hash.squeeze(&mut out);
    assert_eq!(out, EXPECTED);
}
const EXPECTED: [u8; 32] = [
    234, 0, 65, 60, 98, 2, 100, 253, 49, 248, 254, 219, 145, 215, 4, 204, 40, 201, 169, 78, 71, 8,
    211, 187, 64, 113, 37, 19, 87, 36, 31, 21,
];
