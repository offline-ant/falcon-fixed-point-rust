//! Run the existing public matrix as an external alloc-only consumer. The
//! separately linked reference backend splits squeezes inside Falcon reads.
extern crate self as falcon_fx512; // tests/tools/check.rs imports the three wrappers
use consumer::{KeygenScratch, Shake256, SignScratch};
use standalone::{ReferenceShake256, Shake256 as _};
struct H(ReferenceShake256);
impl Shake256 for H {
    fn new() -> Self {
        Self(ReferenceShake256::new())
    }
    fn absorb(&mut self, data: &[u8]) {
        self.0.absorb(data);
    }
    fn squeeze(&mut self, data: &mut [u8]) {
        for chunk in data.chunks_mut(13) {
            self.0.squeeze(chunk);
        }
    }
}
fn keygen(seed: &[u8], sk: &mut [u8; 1345], pk: &mut [u8; 897]) {
    consumer::keygen_with::<H>(&mut KeygenScratch::try_boxed().unwrap(), seed, sk, pk);
}
fn sign(sk: &[u8; 1345], ctx: &[u8], msg: &[u8], draw: &[u8], sig: &mut [u8; 666]) -> bool {
    consumer::try_sign_with::<H>(
        &mut SignScratch::try_boxed().unwrap(),
        sk,
        ctx,
        msg,
        draw,
        sig,
    )
    .is_ok()
}
fn verify(pk: &[u8; 897], ctx: &[u8], msg: &[u8], sig: &[u8; 666]) -> bool {
    consumer::verify_with::<H>(pk, ctx, msg, sig)
}
#[path = "../tests/tools/check.rs"]
mod check;
fn main() {
    let full: &[u8; 24 * check::KEY_RECORD] = include_bytes!(env!("FALCON_KAT"));
    check::edges(
        &full[..check::KEY_RECORD],
        include_bytes!("../tests/vectors/master00-edges.kat"),
    );
    for r in full.chunks_exact(check::KEY_RECORD) {
        check::key_record(r, |_| {}).unwrap();
    }
    println!("Injected SHAKE, alloc-only: 24 complete keypairs, 144 signatures and edges match");
}
