#![no_std]
#![deny(unsafe_code)]
//! Experimental integer-only, seeded standard-mode Falcon-512 (C512-Q8-v1).
//! Not deployment qualified; see README.md for precision, side-channel and
//! memory limits. Keygen and signing use caller-supplied seeds or draws.
#[cfg(feature = "alloc")]
extern crate alloc;
mod certificate;
mod core_sign;
mod keygen;
mod rx;
mod sampler;
mod shake;
#[allow(unsafe_code)] // Only volatile erasure and in-place scratch allocation.
mod wipe;
mod wire;
mod xpoly;

#[cfg(any(feature = "standalone", test))]
pub use core_sign::{sign, try_sign, verify};
pub use core_sign::{try_sign_with, verify_with, SignError, SignScratch};
#[cfg(any(feature = "standalone", test))]
pub use keygen::keygen;
pub use keygen::{keygen_with, KeygenScratch};
#[cfg(any(feature = "standalone", test))]
pub use shake::ReferenceShake256;
pub use shake::Shake256;
