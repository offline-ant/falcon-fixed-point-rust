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
