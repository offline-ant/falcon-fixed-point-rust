//! Dynamic-tree sampler for the ordinary degree-512 profile (n=512).
//!
//! Port of Thomas Pornin's `sign_sampler.c` at c-fn-dsa-fx32.64
//! 10e9c031bce4705965305bb7e5923f8cd8e286e5 (Unlicense). Preserve both
//! the ordered sequence of rounded operations and the SHAKE byte cursor.
//! No expanded-key tree. This is not a bound on the Gaussian error.

use crate::{rx::Rx, shake::Shake256, xpoly};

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
        y = p.wrapping_sub(mulhi(x, y));
    }
    mulhi(ccs, y)
}

fn ber_threshold(x: Rx, ccs: u64) -> u64 {
    let si = (x * INV_LOG2).floor();
    let r = x - Rx::of(si) * LOG2;
    let s = si as u32;
    let shift = (s | (63u32.wrapping_sub(s) >> 26)) & 63;
    (expm_p63(r.frac(), ccs) << 1).wrapping_sub(1) >> shift
}

fn lazy_lt(mut next_byte: impl FnMut() -> u8, threshold: u64) -> bool {
    for t in threshold.to_be_bytes() {
        let x = next_byte();
        if x != t {
            return x < t;
        }
    }
    false
}

fn next(rng: &mut Shake256, mu: Rx, isigma: Rx) -> i32 {
    let s = mu.floor();
    let r = mu - Rx::of(s);
    let dss = (isigma * isigma).half();
    let ccs = (isigma * SIGMA_MIN).frac();
    loop {
        let mut bytes = [0; 10];
        rng.extract(&mut bytes);
        let lo = u64::from_le_bytes(bytes[..8].try_into().unwrap());
        let hi = u16::from_le_bytes([bytes[8], bytes[9]]);
        let b = (lo & 1) as i32;
        let z0 = gaussian0(lo, hi);
        let z = b + (2 * b - 1) * z0;
        let d = Rx::of(z) - r;
        let x = (d * d) * dss - Rx::of(z0 * z0) * INV_2SQRSIGMA0;
        let threshold = ber_threshold(x, ccs);
        if lazy_lt(
            || {
                let mut b = [0];
                rng.extract(&mut b);
                b[0]
            },
            threshold,
        ) {
            return s.wrapping_add(z);
        }
    }
}

struct Walk<'a> {
    rng: &'a mut Shake256,
    dz: &'a mut [i16; 512],
    off: u16,
    right: bool,
}

impl Walk<'_> {
    fn leaf(&mut self, tmp: &mut [Rx], init0: bool, noout: bool) {
        // Symplectic subtree has reciprocal leaf, scaled by q^2.
        let a = if self.right {
            Rx::of(151019521).div_spec(tmp[2])
        } else {
            tmp[2]
        };
        let isigma = a.sqrt_spec() * INV_SIGMA;
        self.off -= 1;
        // Reverse the low 8 bits (256 leaf pairs visited in reverse order).
        let j = (self.off as u8).reverse_bits() as usize;
        for (i, k) in [j, j + 256].into_iter().enumerate() {
            let mut t = Rx::of(self.dz[k] as i32) * IQ;
            if !init0 {
                t = t + tmp[i];
            }
            let z = next(self.rng, t, isigma);
            self.dz[k] = z as i16;
            if !noout {
                tmp[i] = t - Rx::of(z);
            }
        }
    }

    // tmp: target t[n], self-adjoint metric a[n/2], scratch[n/2].
    // Returns u=t-z in tmp[..n] unless noout; always updates dz at leaves.
    fn tree(&mut self, k: u32, tmp: &mut [Rx], init0: bool, noout: bool) {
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
            let (saved, l) = here[h..].split_at_mut(q);
            if self.right {
                xpoly::LDL_fft(k - 1, saved, l, a0, b1);
                for x in l {
                    *x = -*x;
                }
            } else {
                saved.copy_from_slice(a0);
                xpoly::LDL_fft(k - 1, a0, l, saved, b1);
            }
        }
        self.tree(k - 1, child, init0, false);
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
        self.tree(k - 1, child, false, noout);
        if !noout {
            let (u0, other) = child.split_at_mut(h);
            for (u, &d) in u0.iter_mut().zip(delta.iter()) {
                *u = *u - d;
            }
            other.copy_from_slice(u1);
            xpoly::merge_fft(k, here, u0, other);
        }
    }
}

pub(crate) fn sample(right: bool, rng: &mut Shake256, dz: &mut [i16; 512], tmp: &mut [Rx; 1024]) {
    Walk {
        rng,
        dz,
        off: 256,
        right,
    }
    .tree(9, tmp, right, !right);
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn expm_and_lazy_boundary() {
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
        assert_eq!(ber_threshold(Rx::of(64), u64::MAX), 1);
        let t = 0x123456789abcdef0u64;
        for n in 0..8 {
            for diff in [-1, 0, 1] {
                let mut bytes = t.to_be_bytes();
                bytes[n] = (bytes[n] as i32 + diff) as u8;
                let mut k = 0;
                assert_eq!(
                    lazy_lt(
                        || {
                            let b = bytes[k];
                            k += 1;
                            b
                        },
                        t
                    ),
                    diff < 0
                );
                assert_eq!(k, if diff == 0 { 8 } else { n + 1 });
            }
        }
    }

    #[test]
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
            let mut rng = Shake256::new();
            rng.inject(b"sampler tree/512");
            rng.flip();
            let mut dz = [0; 512];
            let mut tmp = [Rx::ZERO; 1024];
            for i in 0..512 {
                dz[i] = (73 * i % 12289) as i16 - 6144;
                tmp[i] = Rx::words(0x12345678, 0xabcdef01, ((i % 7) as i32 - 3) as u32);
            }
            for i in 0..256 {
                tmp[512 + i] = Rx::words(0x90807060, 0x50403020, 12000 + (37 * i % 1500) as u32);
            }
            sample(right, &mut rng, &mut dz, &mut tmp);
            let mut d = Shake256::new();
            for z in dz {
                d.inject(&z.to_le_bytes());
            }
            if right {
                for x in &tmp[..512] {
                    d.inject(&x.frac().to_le_bytes());
                    d.inject(&x.floor().to_le_bytes());
                }
            }
            let mut buf = [0; 32];
            rng.extract(&mut buf);
            d.inject(&buf);
            d.flip();
            d.extract(&mut buf);
            assert_eq!(buf, DIGEST[right as usize]);
        }
    }
    #[test]
    fn upstream_sampler_sequence() {
        // First sixteen KAT_SAMPLER_512_{MU,INVSIGMA,OUT} tuples from
        // test_fndsa.c, with FPR mantissas and scaling shifts converted
        // directly into fixed-point (64 + binary exponent). Public seed.
        let mut rng = Shake256::new();
        rng.inject(&[
            0x97, 0xE0, 0xA2, 0x37, 0x71, 0x24, 0x1D, 0x1D, 0x67, 0xD3, 0x20, 0xDC, 0x78, 0xB9,
            0x67, 0x13, 0xD6, 0xD2, 0x2A, 0x12, 0x13, 0xBB, 0xD7, 0x27, 0x1D, 0xA7, 0x89, 0x61,
            0xF4, 0x95, 0xD9, 0x7E, 0xFC, 0xDF, 0x61, 0x24, 0x83, 0x1C, 0x6F, 0xBD, 0x00,
        ]);
        rng.flip();
        let mut nonce = [0; 40];
        rng.extract(&mut nonce);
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
        for (m, em, v, ev, z) in kat {
            assert_eq!(next(&mut rng, real(m, em), real(v, ev)), z);
        }
    }
}
