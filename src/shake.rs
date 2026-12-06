/// An independent FIPS 202 SHAKE256 stream. `new` starts with empty input.
/// `absorb` appends unframed bytes. The first `squeeze` finalizes that input;
/// later squeezes continue at the next byte, without alignment or restart.
/// Falcon never absorbs after squeezing. Streams may coexist (e.g. nonce and
/// challenge); each backend must erase its own state on drop.
pub trait Shake256 {
    fn new() -> Self;
    fn absorb(&mut self, input: &[u8]);
    fn squeeze(&mut self, output: &mut [u8]);
}

pub(crate) fn hash<H: Shake256>(parts: &[&[u8]], out: &mut [u8]) {
    let mut x = H::new();
    for p in parts {
        x.absorb(p);
    }
    x.squeeze(out);
}

#[cfg(any(feature = "standalone", test))]
mod reference;
#[cfg(any(feature = "standalone", test))]
pub use reference::ReferenceShake256;
