//! Volatile erasure covers the specified storage only, not copies in
//! registers, spill slots or other frames, or termination without Drop.
use core::sync::atomic::{compiler_fence, Ordering};

pub(crate) fn scrub<T: Copy + Default>(x: &mut [T]) {
    for v in x {
        // SAFETY: v is exclusively borrowed; T is Copy and Default is valid.
        unsafe { core::ptr::write_volatile(v, T::default()) };
    }
    compiler_fence(Ordering::SeqCst);
}

// SAFETY (both invocations): all fields are arrays of integers or of
// integer-only aggregates (Basis, Rx, FXR). Zero bits are valid for every
// field and mean fresh scratch. No field owns a resource. Review these
// premises on any layout change; a SHAKE backend is never stored in scratch.
macro_rules! scratch_storage {
    ($t:ty) => {
        impl $t {
            /// Allocate zeroed scratch at its final address. Returns `None`
            /// on allocation failure, without constructing scratch on stack.
            #[cfg(feature = "alloc")]
            pub fn try_boxed() -> Option<alloc::boxed::Box<Self>> {
                let layout = core::alloc::Layout::new::<Self>();
                // SAFETY: nonzero layout; see the scratch validity proof above.
                let ptr = unsafe { alloc::alloc::alloc_zeroed(layout) }.cast::<Self>();
                core::ptr::NonNull::new(ptr).map(|p| {
                    // SAFETY: initialized, uniquely owned global allocation of Self.
                    unsafe { alloc::boxed::Box::from_raw(p.as_ptr()) }
                })
            }

            // Caller-owned scratch can outlive a panic in an injected backend.
            pub(crate) fn with_wipe<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R {
                struct Guard<'a>(&'a mut $t);
                impl Drop for Guard<'_> {
                    fn drop(&mut self) {
                        self.0.wipe();
                    }
                }
                run(Guard(self).0)
            }

            fn wipe(&mut self) {
                let p = core::ptr::from_mut(self).cast::<u8>();
                for i in 0..core::mem::size_of::<Self>() {
                    // SAFETY: every byte (including padding) is writable; no
                    // reads of padding. All-zero is valid for this scratch.
                    unsafe { p.add(i).write_volatile(0) };
                }
                compiler_fence(Ordering::SeqCst);
            }
        }
        impl Drop for $t {
            fn drop(&mut self) {
                self.wipe();
            }
        }
    };
}
scratch_storage!(crate::keygen::KeygenScratch);
scratch_storage!(crate::core_sign::SignScratch);
