//! Whole-corpus throughput smoke test only; never time individual requests.
use falcon_fx512::{try_sign_with, ReferenceShake256, SignScratch};
use std::time::Instant;

const CORPUS: &[u8; 24 * 6702] = include_bytes!(env!("FALCON_KAT"));
const CTX: &[u8] = "lace-🖧/Q".as_bytes();

fn main() {
    let mut ws = SignScratch::new();
    let mut out = [[0; 666]; 144];
    let mut jobs = Vec::new();
    for key in CORPUS.chunks_exact(6702) {
        let sk = key[32..1377].try_into().unwrap();
        for row in key[2274..].chunks_exact(64 + 2 * 706) {
            for req in row[64..].chunks_exact(706) {
                jobs.push((sk, &row[..64], &req[..40], &req[40..]));
            }
        }
    }
    assert_eq!(jobs.len(), out.len());
    for pass in 0..6 {
        let start = Instant::now();
        for (&(sk, msg, draw, _), sig) in jobs.iter().zip(&mut out) {
            try_sign_with::<ReferenceShake256>(&mut ws, sk, CTX, msg, draw, sig).unwrap();
        }
        let elapsed = start.elapsed();
        for (&(_, _, _, expected), sig) in jobs.iter().zip(&out) {
            assert_eq!(sig, expected);
        }
        if pass != 0 {
            println!("144 checked public signatures in {elapsed:?}");
        }
    }
}
