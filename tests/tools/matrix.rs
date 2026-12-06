// Standalone test crate, not compiled into the library artifact.
#![cfg_attr(target_arch = "wasm32", no_std)]
mod check;
use check::{key_record, KEY_RECORD};
const CORPUS: &[u8; 24 * KEY_RECORD] = include_bytes!(env!("FALCON_KAT"));

fn check_edges() {
    check::edges(
        &CORPUS[..KEY_RECORD],
        include_bytes!(env!("FALCON_EDGE_KAT")),
    );
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use std::io::Write;
    check_edges();
    let mut out = std::io::stdout().lock();
    for (i, record) in CORPUS.chunks_exact(KEY_RECORD).enumerate() {
        key_record(record, |p| out.write_all(p).unwrap())
            .unwrap_or_else(|e| panic!("key {i}, failure code {e}"));
    }
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn check_key(i: u32) -> u32 {
    assert!(i < 24);
    if i == 0 {
        check_edges();
    }
    let start = i as usize * KEY_RECORD;
    key_record(&CORPUS[start..start + KEY_RECORD], |_| {})
        .err()
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}
