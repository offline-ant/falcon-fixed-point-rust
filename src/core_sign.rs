//! Degree-512 standard-mode signing and verification. Port of Thomas Pornin's
//! c-fn-dsa-fx32.64 (`10e9c03`, Unlicense), principally sign.c, sign_core.c,
//! util.c and vrfy.c. No expanded keys, external mu, embedded messages or RNG.
//!
//! We retain separate typed arrays instead of overlaying private data on the
//! output. The q' products of small polynomials use integer convolution rather
//! than a second NTT; below, their range bounds show why the *inputs to the
//! fixed-point operations* are unchanged. No approximation is exchanged for a
//! different approximation. This is not a low-stack Cortex-M implementation.
//!
//! No allocator or system entropy is used. At the source level the decoded
//! basis occupies 6656 bytes, in addition to the 12 KiB sampler workspace,
//! projection arrays, recursive frames and compiler temporaries. Stack high
//! water and volatile erasure of keys, SHAKE state and samples are not
//! guaranteed. Rejection, variable stream consumption and candidate encoding
//! are data-dependent. This source is not evidence of constant execution
//! time, nor of side-channel resistance on any CPU.

use crate::{
    keygen::mq,
    rx::Rx,
    sampler,
    shake::{hash, Shake256},
    wire, xpoly,
};

const N: usize = 512;
const L: u32 = 9;
const Q: i32 = 12289;
const Q2: i32 = 18433; // q' (not q squared)
type Small = [i8; N];
type Signed = [i16; N];
type ModQ = [u16; N];

fn small_ntt(x: &Small) -> ModQ {
    let mut y = [0; N];
    mq::mqpoly_small_to_int(L, x, &mut y);
    mq::mqpoly_int_to_NTT(L, &mut y);
    y
}

/// One coefficient of a negacyclic product. Only called for b small or in
/// [-9216,9216]; even 512*127*9216 < 2^30. k and all indices are public.
fn coeff<T: Copy + Into<i32>>(a: &Small, b: &[T; N], k: usize) -> i32 {
    let mut t = 0;
    for i in 0..=k {
        t += i32::from(a[i]) * b[k - i].into();
    }
    for i in k + 1..N {
        t -= i32::from(a[i]) * b[N + k - i].into();
    }
    t
}

fn adj(a: &Small) -> Small {
    // adj(X^i) = -X^(N-i) for nonzero i. No i8::MIN is admitted.
    core::array::from_fn(|i| if i == 0 { a[0] } else { -a[N - i] })
}

struct Basis {
    f: Small,
    big_f: Small,
    f_ntt: ModQ,
    big_f_ntt: ModQ,
    h_ntt: ModQ,
    // Only the first N/2 coefficients are stored for the self-adjoint term.
    gram: [i16; N / 2],
    cross: [i32; N],
}

impl Basis {
    fn decode(sk: &[u8; 1345]) -> Option<Self> {
        if sk[0] != 0x59 {
            return None;
        }
        let mut f = [0; N];
        let mut g = [0; N];
        let mut big_f = [0; N];
        wire::trim_i8_decode(&sk[1..385], &mut f, 6)?;
        wire::trim_i8_decode(&sk[385..769], &mut g, 6)?;
        wire::trim_i8_decode(&sk[769..1281], &mut big_f, 8)?;
        let norm: i32 = f.iter().chain(&g).map(|&v| i32::from(v).pow(2)).sum();
        if norm > 16822 {
            return None;
        }

        let f_ntt = small_ntt(&f);
        let big_f_ntt = small_ntt(&big_f);
        let mut h_ntt = small_ntt(&g);
        if !mq::mqpoly_div_ntt(L, &mut h_ntt, &f_ntt) {
            return None;
        }
        let mut w = h_ntt;
        mq::mqpoly_int_to_ext(L, &mut w);
        let mut pk = [0; 897];
        pk[0] = 9;
        wire::modq_encode(&w, &mut pk[1..]);
        let mut hpk = [0; 64];
        hash(&[&pk], &mut hpk);
        if sk[1281..] != hpk {
            return None;
        }

        // For a genuine key G is the unique small lift of hF mod q. Check
        // fG-gF = q in Z[X]/(X^512+1), not just modulo q, before sampling.
        w = h_ntt;
        mq::mqpoly_mul_ntt(L, &mut w, &big_f_ntt);
        mq::mqpoly_NTT_to_int(L, &mut w);
        let mut big_g = [0; N];
        if !mq::mqpoly_int_to_small(L, &w, &mut big_g) {
            return None;
        }
        for k in 0..N {
            if coeff(&f, &big_g, k) - coeff(&g, &big_f, k) != if k == 0 { Q } else { 0 } {
                return None;
            }
        }

        // An encoded key is not a trusted capability: enforce the degree-512
        // profile before entering the variable-duration Gaussian loop. This
        // does not change arithmetic or consume a draw on accepted keys.
        if !crate::certificate::accepts([&f, &g, &big_f, &big_g]) {
            return None;
        }

        let af = adj(&f);
        let ag = adj(&g);
        // Cauchy-Schwarz bounds each gram coefficient by norm <= 16822;
        // hence direct convolution returns exactly C's q/q' adjusted value.
        let gram = core::array::from_fn(|k| (coeff(&f, &af, k) + coeff(&g, &ag, k)) as i16);
        // 2*N*127*31 < q*q'/2, so the centered CRT lift of C is unique.
        let cross = core::array::from_fn(|k| coeff(&big_f, &af, k) + coeff(&big_g, &ag, k));
        Some(Self {
            f,
            big_f,
            f_ntt,
            big_f_ntt,
            h_ntt,
            gram,
            cross,
        })
    }
}

/// Raw message representative. Caller has already checked ctx.len() <= 255.
fn mu(hpk: &[u8], ctx: &[u8], msg: &[u8]) -> [u8; 64] {
    let mut out = [0; 64];
    hash(&[hpk, &[0, ctx.len() as u8], ctx, msg], &mut out);
    out
}

fn stream(parts: &[&[u8]]) -> Shake256 {
    let mut x = Shake256::new();
    for p in parts {
        x.inject(p);
    }
    x.flip();
    x
}

/// Return H(nonce||mu) mapped to the ring, converted to internal NTT.
fn challenge(nonce: &[u8], mu: &[u8; 64]) -> ModQ {
    let mut x = stream(&[nonce, mu]);
    let mut c = [0; N];
    for v in &mut c {
        loop {
            let mut pair = [0; 2];
            x.extract(&mut pair);
            let w = u16::from_le_bytes(pair);
            if w < 61445 {
                *v = w % (Q as u16);
                break;
            }
        }
    }
    mq::mqpoly_ext_to_int(L, &mut c);
    mq::mqpoly_int_to_NTT(L, &mut c);
    c
}

fn centered_product(a: &ModQ, b: &ModQ) -> Signed {
    let mut w = *a;
    mq::mqpoly_mul_ntt(L, &mut w, b);
    mq::mqpoly_NTT_to_int(L, &mut w);
    w.map(|v| {
        let v = i32::from(v);
        (v - Q * i32::from(v > Q / 2)) as i16
    })
}

/// Reduce to [-9216,9216]; caller bounds x well away from i32::MAX/MIN.
fn centered_q2(x: i32) -> i16 {
    ((x + Q2 / 2).rem_euclid(Q2) - Q2 / 2) as i16
}

/// Combined squared L2 norm and individual L-infinity limits. Inputs are
/// c and h in internal NTT form, and a centered putative s1 modulo q'.
fn acceptable(c: &ModQ, h: &ModQ, s1: &Signed) -> bool {
    // Accumulate the range violation instead of stopping at its secret index.
    let range = s1.iter().fold(0i32, |acc, &v| {
        acc | (wire::B_INF - i32::from(v)) | (wire::B_INF + i32::from(v))
    });
    if range < 0 {
        return false;
    }
    let mut w = [0; N];
    mq::mqpoly_signed_to_ext(L, s1, &mut w);
    mq::mqpoly_ext_to_int(L, &mut w);
    mq::mqpoly_int_to_NTT(L, &mut w);
    mq::mqpoly_mul_ntt(L, &mut w, h);
    let mut s0 = *c;
    mq::mqpoly_sub_int(L, &mut s0, &w);
    mq::mqpoly_NTT_to_int(L, &mut s0);
    mq::mqpoly_int_to_ext(L, &mut s0);
    let n0 = mq::mqpoly_sqnorm_binf(L, &s0);
    n0.saturating_add(mq::signed_poly_sqnorm(L, s1)) <= mq::SQBETA[L as usize]
}

/// Verify a canonical standard-mode Falcon-512 signature over a raw message.
/// Context length must fit one octet. Public key coefficients are in NTT order.
pub fn verify(pk: &[u8; 897], ctx: &[u8], msg: &[u8], sig: &[u8; 666]) -> bool {
    if ctx.len() > 255 || pk[0] != 9 || sig[0] != 0x39 {
        return false;
    }
    let mut h = [0; N];
    let mut s1 = [0; N];
    if wire::modq_decode(&pk[1..], &mut h).is_none() || !wire::comp_decode(&sig[41..], &mut s1) {
        return false;
    }
    mq::mqpoly_ext_to_int(L, &mut h);
    let mut hpk = [0; 64];
    hash(&[pk], &mut hpk);
    acceptable(&challenge(&sig[1..41], &mu(&hpk, ctx, msg)), &h, &s1)
}

/// Generate a standard-mode signature (experimental, **not qualified**).
/// Supply a generated signing key and a private random or securely derived
/// draw as seed; never reuse operator keys between experimental signers.
/// Checks canonical encoding, norm, embedded public-key hash and exact NTRU
/// equation, and enforces C512-Q8-v1. That is not a general certificate of sampler precision. Returns
/// false if one of these checks fails or after 27 rejected attempts, leaving `out`
/// unchanged. Inner Gaussian rejection has no deterministic time bound.
pub fn sign(sk: &[u8; 1345], ctx: &[u8], msg: &[u8], seed: &[u8], out: &mut [u8; 666]) -> bool {
    if ctx.len() > 255 {
        return false;
    }
    let Some(basis) = Basis::decode(sk) else {
        return false;
    };
    let mu = mu(&sk[1281..], ctx, msg);
    let mut hfg = [0; 40];
    hash(&[&sk[1..769]], &mut hfg);
    let mut h = [0; 40];
    hash(&[b"20261006", &hfg, &mu, seed], &mut h);
    for counter in 0u8..27 {
        let mut rng = stream(&[&h, &[counter]]);
        let mut candidate = [0; 666];
        candidate[0] = 0x39;
        rng.extract(&mut candidate[1..41]);
        let c = challenge(&candidate[1..41], &mu);
        let cf = centered_product(&c, &basis.f_ntt);
        let c_big_f = centered_product(&c, &basis.big_f_ntt);
        let mut z1 = cf;
        let mut z0 = c_big_f.map(|v| -v);

        let mut tmp = [Rx::ZERO; 2 * N];
        xpoly::FFT_int16_selfadj(L, &mut tmp[N..N + N / 2], &basis.gram);
        sampler::sample(true, &mut rng, &mut z1, &mut tmp);
        // t1-z1 is in tmp[..N]. As in C, divide first, then multiply: this
        // order and the precision/rounding of each operation are significant.
        let (t, a) = tmp.split_at_mut(N);
        xpoly::FFT_int16_selfadj(L, &mut a[..N / 2], &basis.gram);
        xpoly::div_selfadj_spec_fft(L, t, &a[..N / 2]);
        xpoly::FFT_int32(L, a, &basis.cross);
        xpoly::mul_fft(L, t, a);
        xpoly::FFT_int16_selfadj(L, &mut a[..N / 2], &basis.gram);
        sampler::sample(false, &mut rng, &mut z0, &mut tmp);

        // Reconstruct s1 modulo q' exactly as C; 1/q mod q' = 3. Use
        // centered operands before convolution (sum bound N*158*9216).
        for i in 0..N {
            z0[i] = centered_q2(i32::from(z0[i]) + 3 * i32::from(c_big_f[i]));
            z1[i] = centered_q2(i32::from(z1[i]) - 3 * i32::from(cf[i]));
        }
        let s1 = core::array::from_fn(|k| {
            centered_q2(coeff(&basis.f, &z0, k) + coeff(&basis.big_f, &z1, k))
        });
        if acceptable(&c, &basis.h_ntt, &s1) && wire::comp_encode(&s1, &mut candidate[41..]) {
            *out = candidate;
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_known_draw() {
        // Public master 00 sk||pk from the pinned-C fixture. With ctx/msg
        // below and draw=34 LE32, attempt zero fails; attempt one succeeds.
        // Expected bytes are SHAKE256(C signature)[0..32]. Obtained from
        // the pinned fndsa_sign_seeded with HASH_ID_RAW, not from this port.
        let key = &include_bytes!("../tests/vectors/master00.kat")[32..2274];
        let sk: &[u8; 1345] = key[..1345].try_into().unwrap();
        let mut sig = [0; 666];
        assert!(sign(
            sk,
            b"retry",
            b"public coefficient encoding/rejection test",
            &34u32.to_le_bytes(),
            &mut sig
        ));
        let mut d = [0; 32];
        hash(&[&sig], &mut d);
        assert_eq!(
            d,
            [
                0x27, 0xfb, 0x90, 0xb9, 0x64, 0x3c, 0xeb, 0x3e, 0xbf, 0x3d, 0x8d, 0x24, 0xa6, 0x7b,
                0x43, 0xf7, 0x48, 0xcb, 0xbe, 0xcc, 0x93, 0x83, 0x09, 0x18, 0x51, 0x2f, 0x79, 0x77,
                0x5a, 0x5a, 0xc9, 0xbc
            ]
        );
    }

    #[test]
    fn rejects_damaged_or_non_ntru_key_before_sampling() {
        let key = &include_bytes!("../tests/vectors/master00.kat")[32..2274];
        let sk: [u8; 1345] = key[..1345].try_into().unwrap();
        let mut sig = [0xa5; 666];
        for (i, v) in [
            (0, 0x5a),
            (1, (sk[1] & 0xc0) | 0x20),
            (769, 0x80),
            (1344, sk[1344] ^ 1),
        ] {
            let mut bad = sk;
            bad[i] = v;
            assert!(!sign(&bad, b"", b"", b"public draw", &mut sig));
            assert!(sig.iter().all(|&b| b == 0xa5));
        }
        // f=g=1, F=0, reconstructed G=0. Encoding, hash, invertibility,
        // coefficient range and (f,g) norm are all valid, but fG-gF=0 != q.
        let mut one = [0i8; N];
        one[0] = 1;
        let mut bad = [0; 1345];
        let mut pk = [0; 897];
        wire::encode_key(&one, &one, &[0; N], &[1; N], &mut bad, &mut pk);
        assert!(Basis::decode(&bad).is_none());
        assert!(!sign(&sk, &[0; 256], b"", b"public draw", &mut sig));
    }
}
