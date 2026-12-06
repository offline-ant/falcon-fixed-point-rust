//! Best-effort erasure of secret-dependent storage, in safe Rust.
//!
//! `scrub` overwrites a slice and passes it through `core::hint::black_box`
//! so that the stores are observable to the optimizer's model. This crate
//! forbids `unsafe`, so there is no volatile write: the language does not
//! guarantee the stores survive, and nothing here reaches copies the
//! compiler made in registers, spill slots or dead callee frames. Treat it
//! as hygiene that shortens the lifetime of long-lived buffers, not as a
//! guarantee. `evidence/wasm-frames.txt` records what one build emitted.

pub(crate) fn scrub<T: Copy + Default>(x: &mut [T]) {
    for v in x.iter_mut() {
        *v = T::default();
    }
    core::hint::black_box(x);
}
