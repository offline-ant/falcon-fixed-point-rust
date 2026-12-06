//! Degree-512 seeded key generation. C512-Q8-v1 post-solve acceptance;
//! scalar solver provenance in `src/keygen/PROVENANCE.md`.
mod fxp;
mod mp31;
pub(crate) mod mq;
mod ntru;
mod poly;
mod vect;
mod zint31;

use crate::{shake::Shake256, wire::encode_key};

const N: usize = 512;
const LOGN: u32 = 9;
const CDT: [u16; 17] = [
    29543, 23286, 17574, 12669, 8706, 5692, 3535, 2083, 1164,
    615, 308, 146, 65, 28, 11, 4, 1,
];

// Draw an odd-parity polynomial from the same SHAKE stream as C kgen_gauss.c.
// Only the last coefficient is retried when parity is wrong.
fn sample(rng: &mut Shake256, p: &mut [i8; N]) {
    let mut parity = 0;
    for (i, dst) in p.iter_mut().enumerate() {
        loop {
            let mut buf = [0; 2];
            rng.extract(&mut buf);
            let u = u16::from_le_bytes(buf);
            let v = u >> 1;
            let mag: i16 = CDT.iter().map(|&threshold| i16::from(v < threshold)).sum();
            let mask = -((u & 1) as i16);
            let z = ((mag ^ mask) - mask) as i8;
            if i + 1 == N && (parity ^ z) & 1 == 0 {
                continue;
            }
            *dst = z;
            parity ^= z;
            break;
        }
    }
}

/// Generate a key pair for the *experimental C512-Q8-v1* standard-mode
/// algorithm. `seed` is absorbed as-is (there is no RNG or implicit length
/// prefix); it must contain fresh private entropy in real use. Retry uses
/// the same SHAKE stream, including when a candidate f is not invertible and
/// no g has yet been drawn. The rejection loop has no fixed worst-case time.
/// The workspace is on the stack, not heap-allocated or guaranteed erased.
#[allow(non_snake_case)]
pub fn keygen(seed: &[u8], sk: &mut [u8; 1345], pk: &mut [u8; 897]) {
    let mut rng = Shake256::new();
    rng.inject(seed);
    rng.flip();
    let mut f = [0; N];
    let mut g = [0; N];
    let mut F = [0; N];
    let mut G = [0; N];
    let mut h = [0; N];
    let mut t16 = [0; N];
    let mut t32 = [0; 5 * N];
    let mut tx = [fxp::FXR::ZERO; 5 * N / 2];
    loop {
        sample(&mut rng, &mut f);
        if !mq::mqpoly_small_is_invertible(LOGN, &f, &mut t16) {
            continue;
        }
        sample(&mut rng, &mut g);
        // Both samplers yield [-17,17]: at most 2*512*17^2 fits in u32.
        let sn: u32 = f.iter().chain(&g).map(|&x| i32::from(x).pow(2) as u32).sum();
        if sn >= 16823 || !ntru::check_ortho_norm(LOGN, &f, &g, &mut tx) {
            continue;
        }
        if !ntru::solve_NTRU(LOGN, &f, &g, &mut F, &mut G, &mut t32, &mut tx) {
            continue;
        }
        if !crate::certificate::accepts([&f, &g, &F, &G]) {
            continue;
        }
        mq::mqpoly_div_small_nttx(LOGN, &f, &g, &mut h, &mut t16);
        encode_key(&f, &g, &F, &h, sk, pk);
        break;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_upstream_public_test_keypair() {
        let mut seed = [0; 32];
        let label = "lace-🖧/key/Q/falcon".as_bytes();
        crate::shake::hash(&[&[label.len() as u8], label, &[0; 32]], &mut seed);
        let expected = &include_bytes!("../tests/vectors/master00.kat")[32..2274];
        let mut sk = [0; 1345];
        let mut pk = [0; 897];
        keygen(&seed, &mut sk, &mut pk);
        assert_eq!(sk, expected[..1345]);
        assert_eq!(pk, expected[1345..]);
    }
}
