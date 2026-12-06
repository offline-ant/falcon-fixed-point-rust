#![cfg(feature = "standalone")]

#[path = "tools/check.rs"]
mod check;

#[test]
fn master00_c_transcript() {
    const ROW: &[u8; check::KEY_RECORD] = include_bytes!("vectors/master00.kat");
    check::key_record(ROW, |_| {}).unwrap();
}

#[test]
fn raw_context_boundaries_and_signature_retry() {
    check::edges(
        include_bytes!("vectors/master00.kat"),
        include_bytes!("vectors/master00-edges.kat"),
    );
}

// A changed seed-to-key mapping: first solved upstream key fails the
// certificate. Fixed-point arithmetic/verification of public signatures do
// not change. Only certified keys are allowed into this signer's sampler.
#[test]
fn postsolve_rejection_and_old_wire() {
    const NEW: &[u8; check::KEY_RECORD] = include_bytes!("vectors/corrected-master02.kat");
    const OLD: &[u8; check::KEY_RECORD] = include_bytes!("vectors/upstream-master02.kat");
    assert_eq!(NEW[..32], OLD[..32]);
    assert_ne!(NEW[32..1377], OLD[32..1377]);
    check::key_record(NEW, |_| {}).unwrap();
    let (sk, pk) = (
        OLD[32..1377].try_into().unwrap(),
        OLD[1377..2274].try_into().unwrap(),
    );
    let (ctx, msg, draw) = ("lace-🖧/Q".as_bytes(), &OLD[2274..2338], &OLD[2338..2378]);
    let sig = OLD[2378..3044].try_into().unwrap();
    assert!(falcon_fx512::verify(pk, ctx, msg, sig));
    let mut out = [0x55; 666];
    assert!(!falcon_fx512::sign(sk, ctx, msg, draw, &mut out));
    assert_eq!(out, [0x55; 666]);
}

#[test]
fn reusable_scratch_matches_c_after_retry() {
    let row = include_bytes!("vectors/master00.kat");
    let sk = row[32..1377].try_into().unwrap();
    let edges = include_bytes!("vectors/master00-edges.kat");
    let ctx: [u8; 255] = core::array::from_fn(|i| i as u8);
    let msg: [u8; 137] = core::array::from_fn(|i| (3 * i + 1) as u8);
    let mut draw: [u8; 40] = core::array::from_fn(|i| (17 * i + 1) as u8);
    draw[..4].copy_from_slice(&654u32.to_le_bytes());
    let mut scratch = falcon_fx512::SignScratch::new();
    let mut sig = [0xff; 666];
    for (c, m, expected) in [
        (&ctx[..], &msg[..], &edges[666..]),
        (&[][..], &[][..], &edges[..666]),
    ] {
        falcon_fx512::try_sign_with::<falcon_fx512::ReferenceShake256>(
            &mut scratch,
            sk,
            c,
            m,
            &draw,
            &mut sig,
        )
        .unwrap();
        assert_eq!(sig.as_slice(), expected);
    }
}
