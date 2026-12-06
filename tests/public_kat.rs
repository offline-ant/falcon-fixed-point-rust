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
