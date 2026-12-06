#![no_std]
#![forbid(unsafe_code)]
//! Experimental integer-only, seeded standard-mode Falcon-512 (C512-Q8-v1).
//! Not deployment qualified; see README.md for precision, side-channel and
//! memory limits. The only public operations are [`keygen`], [`sign`] and
//! [`verify`]; no system randomness, heap, expanded keys or recovery modes.
mod certificate;
mod core_sign;
mod keygen;
mod rx;
mod sampler;
mod shake;
mod wipe;
mod wire;
mod xpoly;

pub use core_sign::{sign, try_sign, try_sign_with, verify, SignError, SignScratch};
pub use keygen::{keygen, keygen_with, KeygenScratch};
