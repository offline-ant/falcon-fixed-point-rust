#![cfg(feature = "standalone")]

//! Range observation on public test keys. Meaningful with
//! `--features audit`, where every Q32.64 operation of the signer panics on
//! leaving the signed 96-bit range and the sampler asserts the analysed
//! domain of its Bernoulli argument. Without the feature it is a plain
//! sign/verify regression. An observation on these inputs, not a bound.
use falcon_fx512::{keygen, try_sign, verify};

#[test]
fn many_signatures_stay_in_range() {
    for (row, n) in [
        (&include_bytes!("vectors/master00.kat")[..], 96u32),
        (&include_bytes!("vectors/corrected-master02.kat")[..], 96),
    ] {
        let sk: &[u8; 1345] = row[32..1377].try_into().unwrap();
        let pk: &[u8; 897] = row[1377..2274].try_into().unwrap();
        for i in 0..n {
            let msg = i.to_le_bytes();
            let mut sig = [0; 666];
            assert_eq!(
                try_sign(sk, b"audit", &msg, b"public draw", &mut sig),
                Ok(())
            );
            assert!(verify(pk, b"audit", &msg, &sig));
        }
    }
}

#[test]
fn fresh_public_keys_stay_in_range() {
    for i in 0..4u8 {
        let (mut sk, mut pk, mut sig) = ([0; 1345], [0; 897], [0; 666]);
        keygen(&[0xa5, i], &mut sk, &mut pk);
        assert_eq!(try_sign(&sk, b"", b"m", &[i], &mut sig), Ok(()));
        assert!(verify(&pk, b"", b"m", &sig));
    }
}
