// All inputs to this module are public fixtures, never provisioned keys.
use falcon_fx512::{keygen, sign, verify};

pub const KEY_RECORD: usize = 6702;
const CTX: &[u8] = "lace-🖧/Q".as_bytes();

// Diagnostics: 100*message + 10*draw + stage. Never print a key/draw.
// Sink receives the public historical verifier transcript, made from actual
// Rust output, not copied from the C reference. wasm checks each byte inline.
pub fn key_record(input: &[u8], mut emit: impl FnMut(&[u8])) -> Result<(), u32> {
    let mut pos = input;
    fn take<'a>(pos: &mut &'a [u8], len: usize) -> &'a [u8] {
        let (a, b) = pos.split_at(len);
        *pos = b;
        a
    }
    let seed = take(&mut pos, 32);
    let (mut sk, mut pk) = ([0; 1345], [0; 897]);
    keygen(seed, &mut sk, &mut pk);
    if sk != take(&mut pos, sk.len()) {
        return Err(1);
    }
    if pk != take(&mut pos, pk.len()) {
        return Err(2);
    }
    for j in 0..3 {
        let msg = take(&mut pos, 64);
        let mut wrong_msg = [0; 64];
        wrong_msg.copy_from_slice(msg);
        wrong_msg[63] ^= 1;
        emit(&pk);
        emit(msg);
        let mut nonce = [0; 40];
        for a in 0..2 {
            let base = j * 100 + a * 10;
            let draw = take(&mut pos, 40);
            let expected = take(&mut pos, 666);
            let mut sig = [0xff; 666];
            if !sign(&sk, CTX, msg, draw, &mut sig) {
                return Err(base + 3);
            }
            if sig != expected {
                return Err(base + 4);
            }
            if a == 0 {
                nonce.copy_from_slice(&sig[1..41]);
            } else if sig[1..41] == nonce {
                return Err(base + 5);
            }
            if !verify(&pk, CTX, msg, &sig) {
                return Err(base + 6);
            }
            if verify(&pk, b"other", msg, &sig) || verify(&pk, CTX, &wrong_msg, &sig) {
                return Err(base + 7);
            }
            emit(&sig);
        }
    }
    assert!(pos.is_empty());
    Ok(())
}

pub fn edges(row: &[u8], edges: &[u8; 1332]) {
    let sk: &[u8; 1345] = row[32..1377].try_into().unwrap();
    let pk: &[u8; 897] = row[1377..2274].try_into().unwrap();
    let ctx: [u8; 255] = core::array::from_fn(|i| i as u8);
    let msg: [u8; 137] = core::array::from_fn(|i| (3 * i + 1) as u8);
    let mut draw: [u8; 40] = core::array::from_fn(|i| (17 * i + 1) as u8);
    draw[..4].copy_from_slice(&654u32.to_le_bytes());
    for (i, (c, m)) in [(&ctx[..0], &msg[..0]), (&ctx[..], &msg[..])]
        .into_iter()
        .enumerate()
    {
        let mut sig = [0; 666];
        assert!(sign(sk, c, m, &draw, &mut sig));
        assert_eq!(sig[..], edges[666 * i..666 * (i + 1)]);
        assert!(verify(pk, c, m, &sig));
        sig[0] = 0x3a;
        assert!(!verify(pk, c, m, &sig));
    }
    let mut untouched = [0xff; 666];
    assert!(!sign(sk, &[0; 256], &msg, &draw, &mut untouched));
    assert_eq!(untouched, [0xff; 666]);
    let sig = edges[666..].try_into().unwrap();
    assert!(!verify(pk, &[0; 256], &msg, sig));
}
