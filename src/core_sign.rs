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
//! The main secret-dependent arrays of a signing call live in [`SignScratch`]
//! (about 35 KiB), which the caller may place in static memory. It is
//! scrubbed, best effort, before every return and on drop (`wipe.rs`).
//! Copies in registers, spill slots and the frames of leaf functions are
//! not reached. The Gram FFT is key-only and is computed once per call
//! instead of three times per attempt; the values are identical.
//!
//! Range guards (`sampler.rs`, `top_guard` below) are the runtime hypotheses
//! of the no-overflow theorem in `NUMERICS.md` section 3. A key-only guard
//! failure ends the call with [`SignError::Range`]; it cannot occur for a
//! key whose trees satisfy the bounds the certificate is meant to imply.
//!
//! Rejection, variable stream consumption and candidate encoding are
//! data-dependent. This source is not evidence of constant execution time,
//! nor of side-channel resistance on any CPU.

use crate::{
    keygen::mq,
    rx::Rx,
    sampler::{self, Fault},
    shake::{hash, Shake256},
    wipe::scrub,
    wire, xpoly,
};

const N: usize = 512;
const L: u32 = 9;
const Q: i32 = 12289;
const Q2: i32 = 18433; // q' (not q squared)
type Small = [i8; N];
type Signed = [i16; N];
type ModQ = [u16; N];

/// Why [`try_sign`] produced no signature. In every case `out` is untouched.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignError {
    /// The context is longer than 255 bytes.
    Context,
    /// The key is not a canonical, self-consistent C512-Q8-v1 signing key
    /// (encoding, norm, public-key hash, exact NTRU equation, certificate).
    Key,
    /// A key-only numerical quantity left the range for which the
    /// fixed-point signer is specified (see `NUMERICS.md` section 3).
    /// Not reachable with the keys this crate's analysis covers; the
    /// call is abandoned rather than continued on undefined arithmetic.
    Range,
    /// All 27 attempts were rejected (norm, encoding length, or a center
    /// outside the 16-bit sample range).
    Rejected,
}

fn small_ntt(x: &Small, y: &mut ModQ) {
    mq::mqpoly_small_to_int(L, x, y);
    mq::mqpoly_int_to_NTT(L, y);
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

fn adj(a: &Small, out: &mut Small) {
    // adj(X^i) = -X^(N-i) for nonzero i. No i8::MIN is admitted.
    out[0] = a[0];
    for i in 1..N {
        out[i] = -a[N - i];
    }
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

/// Caller-provided working memory for [`try_sign_with`]. Holds the main
/// signing arrays (the short-lived sampler window is separate); it carries no state between
/// calls and is scrubbed (best effort) before each return and when dropped.
pub struct SignScratch {
    basis: Basis,
    // Decoding temporaries: g, G, adj(f), adj(g) and an NTT/encoding buffer.
    g: Small,
    big_g: Small,
    af: Small,
    ag: Small,
    w: ModQ,
    pk: [u8; 897],
    hpk: [u8; 64],
    // Per call.
    mu: [u8; 64],
    hfg: [u8; 40],
    seed: [u8; 40],
    gram_fft: [Rx; N / 2],
    // Per attempt.
    rng: Shake256,
    candidate: [u8; 666],
    c: ModQ,
    cf: Signed,
    c_big_f: Signed,
    z0: Signed,
    z1: Signed,
    s1: Signed,
    tmp: [Rx; 2 * N],
}

impl SignScratch {
    /// Zero-initialized scratch (usable in a `static`).
    pub const fn new() -> Self {
        Self {
            basis: Basis {
                f: [0; N],
                big_f: [0; N],
                f_ntt: [0; N],
                big_f_ntt: [0; N],
                h_ntt: [0; N],
                gram: [0; N / 2],
                cross: [0; N],
            },
            g: [0; N],
            big_g: [0; N],
            af: [0; N],
            ag: [0; N],
            w: [0; N],
            pk: [0; 897],
            hpk: [0; 64],
            mu: [0; 64],
            hfg: [0; 40],
            seed: [0; 40],
            gram_fft: [Rx::ZERO; N / 2],
            rng: Shake256::new(),
            candidate: [0; 666],
            c: [0; N],
            cf: [0; N],
            c_big_f: [0; N],
            z0: [0; N],
            z1: [0; N],
            s1: [0; N],
            tmp: [Rx::ZERO; 2 * N],
        }
    }

    fn wipe(&mut self) {
        scrub(&mut self.basis.f);
        scrub(&mut self.basis.big_f);
        scrub(&mut self.basis.f_ntt);
        scrub(&mut self.basis.big_f_ntt);
        scrub(&mut self.basis.h_ntt);
        scrub(&mut self.basis.gram);
        scrub(&mut self.basis.cross);
        scrub(&mut self.g);
        scrub(&mut self.big_g);
        scrub(&mut self.af);
        scrub(&mut self.ag);
        scrub(&mut self.w);
        scrub(&mut self.pk);
        scrub(&mut self.hpk);
        scrub(&mut self.mu);
        scrub(&mut self.hfg);
        scrub(&mut self.seed);
        scrub(&mut self.gram_fft);
        self.rng.restart();
        scrub(&mut self.candidate);
        scrub(&mut self.c);
        scrub(&mut self.cf);
        scrub(&mut self.c_big_f);
        scrub(&mut self.z0);
        scrub(&mut self.z1);
        scrub(&mut self.s1);
        scrub(&mut self.tmp);
    }

    /// Decode and validate `sk` into `self.basis`. False on any defect.
    fn decode(&mut self, sk: &[u8; 1345]) -> bool {
        let b = &mut self.basis;
        if sk[0] != 0x59
            || wire::trim_i8_decode(&sk[1..385], &mut b.f, 6).is_none()
            || wire::trim_i8_decode(&sk[385..769], &mut self.g, 6).is_none()
            || wire::trim_i8_decode(&sk[769..1281], &mut b.big_f, 8).is_none()
        {
            return false;
        }
        let norm: i32 =
            b.f.iter()
                .chain(&self.g)
                .map(|&v| i32::from(v).pow(2))
                .sum();
        if norm > 16822 {
            return false;
        }

        small_ntt(&b.f, &mut b.f_ntt);
        small_ntt(&b.big_f, &mut b.big_f_ntt);
        small_ntt(&self.g, &mut b.h_ntt);
        if !mq::mqpoly_div_ntt(L, &mut b.h_ntt, &b.f_ntt) {
            return false;
        }
        self.w = b.h_ntt;
        mq::mqpoly_int_to_ext(L, &mut self.w);
        self.pk[0] = 9;
        wire::modq_encode(&self.w, &mut self.pk[1..]);
        hash(&[&self.pk], &mut self.hpk);
        if !equal_bytes(&self.hpk, sk[1281..].try_into().unwrap()) {
            return false;
        }

        // For a genuine key G is the unique small lift of hF mod q. Check
        // fG-gF = q in Z[X]/(X^512+1), not just modulo q, before sampling.
        self.w = b.h_ntt;
        mq::mqpoly_mul_ntt(L, &mut self.w, &b.big_f_ntt);
        mq::mqpoly_NTT_to_int(L, &mut self.w);
        if !mq::mqpoly_int_to_small(L, &self.w, &mut self.big_g) {
            return false;
        }
        let mut ntru = true;
        for k in 0..N {
            let want = if k == 0 { Q } else { 0 };
            ntru &= coeff(&b.f, &self.big_g, k) - coeff(&self.g, &b.big_f, k) == want;
        }
        if !ntru {
            return false;
        }

        // An encoded key is not a trusted capability: enforce the degree-512
        // profile before entering the variable-duration Gaussian loop. This
        // does not change arithmetic or consume a draw on accepted keys.
        if !crate::certificate::accepts([&b.f, &self.g, &b.big_f, &self.big_g]) {
            return false;
        }

        adj(&b.f, &mut self.af);
        adj(&self.g, &mut self.ag);
        // Cauchy-Schwarz bounds each gram coefficient by norm <= 16822;
        // hence direct convolution returns exactly C's q/q' adjusted value.
        for k in 0..N / 2 {
            b.gram[k] = (coeff(&b.f, &self.af, k) + coeff(&self.g, &self.ag, k)) as i16;
        }
        // 2*N*127*31 < q*q'/2, so the centered CRT lift of C is unique. By
        // Cauchy-Schwarz each coefficient is at most sqrt(16822*1024)*127
        // < 527102 in magnitude: the bound used for FFT_int32 in NUMERICS.md.
        for k in 0..N {
            b.cross[k] = coeff(&b.big_f, &self.af, k) + coeff(&self.big_g, &self.ag, k);
        }
        true
    }
}

impl Default for SignScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SignScratch {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// Reduce differences at every public index; do not delegate to slice PartialEq
/// (which may stop at the first difference). Request the entire difference
/// byte before reducing to a boolean. Inspect optimized code on each target.
fn equal_bytes<const N: usize>(a: &[u8; N], b: &[u8; N]) -> bool {
    let mut differences = 0;
    for i in 0..N {
        differences |= a[i] ^ b[i];
    }
    core::hint::black_box(differences) == 0
}

/// Raw message representative. Caller has already checked ctx.len() <= 255.
fn mu(hpk: &[u8], ctx: &[u8], msg: &[u8], out: &mut [u8; 64]) {
    hash(&[hpk, &[0, ctx.len() as u8], ctx, msg], out);
}

// Exact for every 16-bit word. With R=ceil(2^32/q), w*R/2^32 exceeds
// w/q by less than 65536/2^32 < 1/q (or is equal at w=0). This cannot
// cross the next integer, so subtracting q times its floor gives w mod q.
fn word_mod_q(w: u16) -> u16 {
    const R: u64 = (1u64 << 32).div_ceil(Q as u64);
    let quo = ((u64::from(w) * R) >> 32) as u16;
    w - quo * Q as u16
}

/// H(nonce||mu) mapped to the ring, converted to internal NTT.
/// Only an accepted nonce becomes public; rejected attempts are private.
fn challenge(nonce: &[u8], mu: &[u8; 64], c: &mut ModQ) {
    let mut x = Shake256::new();
    x.inject(nonce);
    x.inject(mu);
    x.flip();
    for v in c.iter_mut() {
        loop {
            let mut pair = [0; 2];
            x.extract(&mut pair);
            let w = u16::from_le_bytes(pair);
            if w < 61445 {
                *v = word_mod_q(w);
                break;
            }
        }
    }
    mq::mqpoly_ext_to_int(L, c);
    mq::mqpoly_int_to_NTT(L, c);
}

/// out = centered(a*b mod q), via the scratch NTT buffer `w`.
fn centered_product(a: &ModQ, b: &ModQ, w: &mut ModQ, out: &mut Signed) {
    *w = *a;
    mq::mqpoly_mul_ntt(L, w, b);
    mq::mqpoly_NTT_to_int(L, w);
    for (o, &v) in out.iter_mut().zip(w.iter()) {
        let v = i32::from(v);
        *o = (v - Q * i32::from(v > Q / 2)) as i16;
    }
}

/// Reduce to [-9216,9216] without a signed remainder on a private operand.
/// Subtract the nearest multiple of Q2. Rounding the reciprocal perturbs
/// x/Q2 by at most 2^31 / 2^47 = 2^-16, less than its minimum distance
/// 1/(2*Q2) from a half-integer (Q2 is odd). Thus rounding the approximate
/// quotient gives exactly the same integer. Even at |x|=2^31 the product
/// plus the rounding constant fits i64 (~8.20e18).
fn centered_q2(x: i32) -> i16 {
    const RECIP: i64 = ((1 << 46) + Q2 as i64 / 2) / Q2 as i64;
    let x = i64::from(x);
    let nearest = (x * RECIP + (1 << 45)) >> 46;
    (x - nearest * i64::from(Q2)) as i16
}

// One sign bit, seven low bits, (|v| >> 7) zeros and a terminator.
// Check limits before packing: no discarded candidate enters the variable
// length encoder. This scan does not reveal the first non-fitting index.
fn candidate_shape(s1: &Signed) -> (bool, u64) {
    let (mut range, mut bits, mut norm) = (0, 9 * N as u32, 0u64);
    for &v in s1 {
        let v = i32::from(v);
        range |= (wire::B_INF - v) | (wire::B_INF + v);
        bits += v.unsigned_abs() >> 7;
        norm += (v * v) as u64;
    }
    ((range >= 0) & (bits <= 625 * 8), norm)
}

/// Check size and both norms. Inputs are c and h in internal NTT form,
/// and a centered putative s1 modulo q' (decoded s1 on verification).
fn acceptable(c: &mut ModQ, h: &ModQ, s1: &Signed, w: &mut ModQ) -> bool {
    let (fits, n1) = candidate_shape(s1);
    // Consume this attempt's challenge in place. A retry regenerates it;
    // signing already owns both buffers and wipes them on exit.
    mq::mqpoly_signed_to_ext(L, s1, w);
    mq::mqpoly_ext_to_int(L, w);
    mq::mqpoly_int_to_NTT(L, w);
    mq::mqpoly_mul_ntt(L, w, h);
    mq::mqpoly_sub_int(L, c, w);
    mq::mqpoly_NTT_to_int(L, c);
    mq::mqpoly_int_to_ext(L, c);
    let n0 = mq::mqpoly_sqnorm_binf(L, c);
    fits & (u64::from(n0) + n1 <= u64::from(mq::SQBETA[L as usize]))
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
    let mut m = [0; 64];
    mu(&hpk, ctx, msg, &mut m);
    let mut c = [0; N];
    challenge(&sig[1..41], &m, &mut c);
    acceptable(&mut c, &h, &s1, &mut [0; N])
}

/// Key-only hypothesis of the range theorem at the top of the tree: each
/// component of the mixed term is at most 32 times the Gram value at the
/// same root (certified keys satisfy |B| <= 24 D). `d` is already known to
/// be in the metric range, so `32*d` is below 2^23.
fn top_guard(d: &[Rx], b: &[Rx]) -> bool {
    let mut bad = 0i128;
    for i in 0..N / 2 {
        // 0 < lim < 2^23, so both limits are exact.
        let lim = d[i].shl(5).scaled();
        for v in [b[i], b[i + N / 2]] {
            // Differences of signed 96-bit words fit i128. A negative
            // difference on either side sets the common sign bit.
            bad |= (lim + v.scaled()) | (lim - v.scaled());
        }
    }
    bad >= 0
}

/// Generate a standard-mode signature (experimental, **not qualified**).
/// Supply a generated signing key and a private random or securely derived
/// draw as seed; never reuse operator keys between experimental signers.
/// Checks canonical encoding, norm, embedded public-key hash and exact NTRU
/// equation, and enforces C512-Q8-v1. That is not a general certificate of
/// sampler precision. Returns false on any [`SignError`], leaving `out`
/// unchanged. Inner Gaussian rejection has no deterministic time bound.
pub fn sign(sk: &[u8; 1345], ctx: &[u8], msg: &[u8], seed: &[u8], out: &mut [u8; 666]) -> bool {
    try_sign(sk, ctx, msg, seed, out).is_ok()
}

/// [`sign`] with the reason for a refusal. Uses about 35 KiB of stack for
/// the scratch; see [`try_sign_with`] to place it elsewhere.
pub fn try_sign(
    sk: &[u8; 1345],
    ctx: &[u8],
    msg: &[u8],
    seed: &[u8],
    out: &mut [u8; 666],
) -> Result<(), SignError> {
    let mut scratch = SignScratch::new();
    try_sign_with(&mut scratch, sk, ctx, msg, seed, out)
}

/// [`try_sign`] with caller-provided working memory, scrubbed before return.
pub fn try_sign_with(
    scratch: &mut SignScratch,
    sk: &[u8; 1345],
    ctx: &[u8],
    msg: &[u8],
    seed: &[u8],
    out: &mut [u8; 666],
) -> Result<(), SignError> {
    let r = attempt_all(scratch, sk, ctx, msg, seed);
    if r.is_ok() {
        *out = scratch.candidate;
    }
    scratch.wipe();
    r
}

/// On `Ok` the signature is in `ws.candidate`.
fn attempt_all(
    ws: &mut SignScratch,
    sk: &[u8; 1345],
    ctx: &[u8],
    msg: &[u8],
    seed: &[u8],
) -> Result<(), SignError> {
    if ctx.len() > 255 {
        return Err(SignError::Context);
    }
    if !ws.decode(sk) {
        return Err(SignError::Key);
    }
    mu(&sk[1281..], ctx, msg, &mut ws.mu);
    hash(&[&sk[1..769]], &mut ws.hfg);
    hash(&[b"20261006", &ws.hfg, &ws.mu, seed], &mut ws.seed);
    // Key-only: FFT of the Gram polynomial, the root metric of both trees.
    xpoly::FFT_int16_selfadj(L, &mut ws.gram_fft, &ws.basis.gram);
    if !sampler::metric_ok(&ws.gram_fft) {
        return Err(SignError::Range);
    }
    for counter in 0u8..27 {
        ws.rng.restart();
        ws.rng.inject(&ws.seed);
        ws.rng.inject(&[counter]);
        ws.rng.flip();
        ws.candidate[0] = 0x39;
        ws.rng.extract(&mut ws.candidate[1..41]);
        challenge(&ws.candidate[1..41], &ws.mu, &mut ws.c);
        centered_product(&ws.c, &ws.basis.f_ntt, &mut ws.w, &mut ws.cf);
        centered_product(&ws.c, &ws.basis.big_f_ntt, &mut ws.w, &mut ws.c_big_f);
        ws.z1 = ws.cf;
        for (z, &v) in ws.z0.iter_mut().zip(ws.c_big_f.iter()) {
            *z = -v;
        }

        ws.tmp[N..N + N / 2].copy_from_slice(&ws.gram_fft);
        let mut stream = sampler::Stream::new(&mut ws.rng);
        match sampler::sample(true, &mut stream, &mut ws.z1, &mut ws.tmp) {
            Ok(()) => {}
            Err(Fault::Key) => return Err(SignError::Range),
            Err(Fault::Center) => continue,
        }
        // t1-z1 is in tmp[..N]. As in C, divide first, then multiply: this
        // order and the precision/rounding of each operation are significant.
        let (t, a) = ws.tmp.split_at_mut(N);
        xpoly::div_selfadj_spec_fft(L, t, &ws.gram_fft);
        xpoly::FFT_int32(L, a, &ws.basis.cross);
        if !top_guard(&ws.gram_fft, a) {
            return Err(SignError::Range);
        }
        xpoly::mul_fft(L, t, a);
        a[..N / 2].copy_from_slice(&ws.gram_fft);
        match sampler::sample(false, &mut stream, &mut ws.z0, &mut ws.tmp) {
            Ok(()) => {}
            Err(Fault::Key) => return Err(SignError::Range),
            Err(Fault::Center) => continue,
        }

        // Reconstruct s1 modulo q' exactly as C; 1/q mod q' = 3. Use
        // centered operands before convolution (sum bound N*158*9216).
        for i in 0..N {
            ws.z0[i] = centered_q2(i32::from(ws.z0[i]) + 3 * i32::from(ws.c_big_f[i]));
            ws.z1[i] = centered_q2(i32::from(ws.z1[i]) - 3 * i32::from(ws.cf[i]));
        }
        for k in 0..N {
            ws.s1[k] =
                centered_q2(coeff(&ws.basis.f, &ws.z0, k) + coeff(&ws.basis.big_f, &ws.z1, k));
        }
        if acceptable(&mut ws.c, &ws.basis.h_ntt, &ws.s1, &mut ws.w)
            && wire::comp_encode(&ws.s1, &mut ws.candidate[41..])
        {
            return Ok(());
        }
    }
    Err(SignError::Rejected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_shape_matches_encoder() {
        let mut s1 = [0; N];
        // Straddle the last bit of the last byte, at both signs.
        for n in [391, 392, 393] {
            for sign in [-1, 1] {
                s1.fill(0);
                s1[..n].fill(sign * 128);
                assert_eq!(candidate_shape(&s1), (n <= 392, n as u64 * 128 * 128));
                assert_eq!(wire::comp_encode(&s1, &mut [0; 625]), n <= 392);
            }
        }
        s1.fill(0);
        for x in [-9216i16, -841, -840, -127, 0, 127, 840, 841, 9216] {
            s1[N - 1] = x;
            let (ok, norm) = candidate_shape(&s1);
            assert_eq!(ok, wire::comp_encode(&s1, &mut [0; 625]));
            assert_eq!(norm, i64::from(x).pow(2) as u64);
        }
        s1.fill(9216);
        assert_eq!(candidate_shape(&s1), (false, N as u64 * 9216 * 9216));
    }

    #[test]
    fn challenge_word_reduction() {
        for w in 0..=u16::MAX {
            assert_eq!(word_mod_q(w), w % Q as u16);
        }
    }

    #[test]
    fn digest_comparison() {
        let a = core::array::from_fn::<_, 64, _>(|i| (i * 3) as u8);
        assert!(equal_bytes(&a, &a));
        for i in 0..a.len() {
            let mut b = a;
            b[i] ^= 1 << (i % 8);
            assert!(!equal_bytes(&a, &b));
        }
    }

    #[test]
    fn centered_representative_boundaries() {
        let q = i64::from(Q2);
        let check = |x: i32| {
            let want = (i64::from(x) + q / 2).rem_euclid(q) - q / 2;
            assert_eq!(i64::from(centered_q2(x)), want);
        };
        check(i32::MIN);
        check(i32::MAX);
        // Straddle every nearest-quotient transition in the entire i32 range.
        for k in (i64::from(i32::MIN) / q - 1)..=(i64::from(i32::MAX) / q + 1) {
            for x in [k * q, k * q + q / 2, k * q + q / 2 + 1] {
                if let Ok(x) = i32::try_from(x) {
                    check(x);
                }
            }
        }
    }

    #[test]
    fn top_guard_inclusive_fractional_limits() {
        let d = [Rx::words(1, 0, 512); N / 2];
        let lim = d[0].shl(5);
        let ulp = Rx::words(1, 0, 0);
        for (v, ok) in [
            (-lim - ulp, false),
            (-lim, true),
            (lim, true),
            (lim + ulp, false),
            (Rx::of(i32::MIN), false),
        ] {
            for j in [0, N / 2, N - 1] {
                let mut b = [Rx::ZERO; N];
                b[j] = v;
                assert_eq!(top_guard(&d, &b), ok);
            }
        }
    }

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
        assert!(!SignScratch::new().decode(&bad));
        assert_eq!(
            try_sign(&bad, b"", b"", b"public draw", &mut sig),
            Err(SignError::Key)
        );
        assert_eq!(
            try_sign(&sk, &[0; 256], b"", b"public draw", &mut sig),
            Err(SignError::Context)
        );
        assert!(sig.iter().all(|&b| b == 0xa5));
    }
    #[test]
    fn scratch_is_reusable_and_scrubbed() {
        let key = &include_bytes!("../tests/vectors/master00.kat")[32..2274];
        let sk: &[u8; 1345] = key[..1345].try_into().unwrap();
        let mut ws = SignScratch::new();
        let (mut a, mut b, mut c) = ([0; 666], [1; 666], [2; 666]);
        assert_eq!(
            try_sign_with(&mut ws, sk, b"ctx", b"one", b"draw", &mut a),
            Ok(())
        );
        // No state survives a call: every byte the call wrote is zero again.
        let clean = |ws: &SignScratch| {
            ws.basis.f.iter().all(|&v| v == 0)
                && ws.basis.big_f.iter().all(|&v| v == 0)
                && ws.basis.f_ntt.iter().all(|&v| v == 0)
                && ws.basis.big_f_ntt.iter().all(|&v| v == 0)
                && ws.basis.h_ntt.iter().all(|&v| v == 0)
                && ws.basis.gram.iter().all(|&v| v == 0)
                && ws.basis.cross.iter().all(|&v| v == 0)
                && ws
                    .g
                    .iter()
                    .chain(&ws.big_g)
                    .chain(&ws.af)
                    .chain(&ws.ag)
                    .all(|&v| v == 0)
                && ws.w.iter().chain(&ws.c).all(|&v| v == 0)
                && (ws.cf.iter().chain(&ws.c_big_f).chain(&ws.z0).chain(&ws.z1))
                    .chain(&ws.s1)
                    .all(|&v| v == 0)
                && ws.pk.iter().chain(&ws.hpk).chain(&ws.mu).all(|&v| v == 0)
                && ws
                    .hfg
                    .iter()
                    .chain(&ws.seed)
                    .chain(&ws.candidate)
                    .all(|&v| v == 0)
                && ws.gram_fft.iter().chain(&ws.tmp).all(|&v| v == Rx::ZERO)
        };
        assert!(clean(&ws));
        // Refuse after decode has populated the basis, NTT and digest.
        let mut bad = *sk;
        bad[1281] ^= 0x80;
        assert_eq!(
            try_sign_with(&mut ws, &bad, b"", b"x", b"draw", &mut b),
            Err(SignError::Key)
        );
        assert!(clean(&ws) && b == [1; 666]);
        // A refused call in between leaves neither output nor residue.
        assert_eq!(
            try_sign_with(&mut ws, sk, &[0; 256], b"x", b"draw", &mut b),
            Err(SignError::Context)
        );
        assert!(clean(&ws) && b == [1; 666]);
        assert_eq!(
            try_sign_with(&mut ws, sk, b"ctx", b"one", b"draw", &mut b),
            Ok(())
        );
        assert!(try_sign(sk, b"ctx", b"one", b"draw", &mut c).is_ok());
        assert!(a == b && b == c && clean(&ws));
        let pk: &[u8; 897] = key[1345..].try_into().unwrap();
        assert!(verify(pk, b"ctx", b"one", &a));
    }
}
