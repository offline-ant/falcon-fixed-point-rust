//! Observe only the test thread's scratch allocation, before System frees it.
#![cfg(feature = "alloc")]
use falcon_fx512::{KeygenScratch, SignScratch};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Allocator;
#[global_allocator]
static ALLOC: Allocator = Allocator;
thread_local! {
    static REFUSE: Cell<bool> = const { Cell::new(false) };
    static OBSERVE: Cell<*mut u8> = const { Cell::new(std::ptr::null_mut()) };
    static CLEAN: Cell<Option<bool>> = const { Cell::new(None) };
}

// SAFETY: forward allocations unchanged to System unless returning null;
// inspect only an identified allocation before forwarding its deallocation.
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if REFUSE.replace(false) {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ptr == OBSERVE.get() {
            OBSERVE.set(std::ptr::null_mut());
            // SAFETY: the test initialized the entire live allocation and
            // never moved its contents. Drop has just scrubbed it in place.
            let bytes = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
            CLEAN.set(Some(bytes.iter().all(|&b| b == 0)));
        }
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[test]
fn null_is_recoverable_and_drop_scrubs_every_byte() {
    macro_rules! check {
        ($scratch:ty) => {{
            REFUSE.set(true);
            assert!(<$scratch>::try_boxed().is_none());
            let mut s = <$scratch>::try_boxed().unwrap();
            let ptr = std::ptr::from_mut(s.as_mut()).cast::<u8>();
            // SAFETY: these two scratch layouts contain only integer arrays.
            // Mark *every* byte, including padding, without moving the value.
            unsafe { ptr.write_bytes(0xa5, size_of::<$scratch>()) };
            OBSERVE.set(ptr);
            drop(s);
            assert_eq!(CLEAN.take(), Some(true));
        }};
    }
    check!(KeygenScratch);
    check!(SignScratch);
}

#[cfg(feature = "standalone")]
#[test]
fn operation_scrubs_reusable_storage_before_releasing_the_borrow() {
    use falcon_fx512::{keygen_with, try_sign_with, ReferenceShake256, Shake256, SignError};

    // SAFETY: called only with scratch at its original alloc_zeroed address,
    // after the library wrote every byte of the allocation (including padding).
    unsafe fn cleared<T>(s: &T) -> bool {
        let bytes = unsafe {
            std::slice::from_raw_parts(std::ptr::from_ref(s).cast::<u8>(), size_of::<T>())
        };
        bytes.iter().all(|&b| b == 0)
    }

    struct Interrupt;
    impl Shake256 for Interrupt {
        fn new() -> Self {
            Self
        }
        fn absorb(&mut self, _: &[u8]) {}
        fn squeeze(&mut self, _: &mut [u8]) {
            panic!("interrupted with decoded key in scratch");
        }
    }
    let row = include_bytes!("vectors/master00.kat");
    let (mut sk, mut pk, mut sig) = ([0; 1345], [0; 897], [0xa5; 666]);
    let mut kg = KeygenScratch::try_boxed().unwrap();
    keygen_with::<ReferenceShake256>(&mut kg, &row[..32], &mut sk, &mut pk);
    assert!(unsafe { cleared(&*kg) });
    let (ctx, msg, draw) = ("lace-🖧/Q".as_bytes(), &row[2274..2338], &row[2338..2378]);
    let mut ws = SignScratch::try_boxed().unwrap();
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        try_sign_with::<Interrupt>(&mut ws, &sk, ctx, msg, draw, &mut sig)
    }))
    .is_err());
    assert!(unsafe { cleared(&*ws) });
    let rejected = include_bytes!("vectors/upstream-master02.kat")[32..1377]
        .try_into()
        .unwrap();
    assert_eq!(
        try_sign_with::<ReferenceShake256>(&mut ws, rejected, ctx, msg, draw, &mut sig),
        Err(SignError::Key)
    );
    assert!(unsafe { cleared(&*ws) } && sig == [0xa5; 666]);
    try_sign_with::<ReferenceShake256>(&mut ws, &sk, ctx, msg, draw, &mut sig).unwrap();
    assert!(unsafe { cleared(&*ws) } && sig == row[2378..3044]);
}
