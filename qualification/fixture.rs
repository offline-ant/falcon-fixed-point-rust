//! Standalone host/board gate. All keys, seeds and draws are public C vectors.
#[cfg(target_os = "espidf")]
use esp_idf_sys as sys;
use falcon_fx512::{
    keygen_with, try_sign_with, verify_with, KeygenScratch, ReferenceShake256 as H, SignScratch,
};
use std::{hint::black_box, time::Instant};
#[cfg(target_os = "espidf")]
#[path = "../tests/tools/check.rs"]
mod check;
const ROWS: [&[u8; 6702]; 2] = [
    include_bytes!("../tests/vectors/master00.kat"),
    include_bytes!("../tests/vectors/corrected-master02.kat"),
];
const CTX: &[u8] = "lace-🖧/Q".as_bytes();
const STACK: usize = 32768;
fn keygen() {
    for r in ROWS {
        let (mut sk, mut pk) = ([0; 1345], [0; 897]);
        let mut ws = KeygenScratch::try_boxed().unwrap();
        keygen_with::<H>(&mut ws, &r[..32], &mut sk, &mut pk);
        assert!(sk == r[32..1377] && pk == r[1377..2274]);
    }
}
fn requests(mut f: impl FnMut(&[u8; 1345], &[u8; 897], &[u8], &[u8], &[u8; 666])) {
    for r in ROWS {
        for row in r[2274..].chunks_exact(64 + 2 * 706) {
            for req in row[64..].chunks_exact(706) {
                f(
                    r[32..1377].try_into().unwrap(),
                    r[1377..2274].try_into().unwrap(),
                    &row[..64],
                    &req[..40],
                    req[40..].try_into().unwrap(),
                );
            }
        }
    }
}
fn sign() {
    requests(|sk, _, m, d, expected| {
        let mut sig = [0; 666];
        let mut ws = SignScratch::try_boxed().unwrap();
        try_sign_with::<H>(&mut ws, sk, CTX, m, d, &mut sig).unwrap();
        assert!(&sig == expected);
    });
}
fn verify() {
    requests(|_, pk, m, _, sig| assert!(verify_with::<H>(pk, CTX, m, black_box(sig))));
}
fn edges() {
    let r = ROWS[0];
    let mut draw: [u8; 40] = core::array::from_fn(|i| (17 * i + 1) as u8);
    draw[..4].copy_from_slice(&654u32.to_le_bytes());
    let ctx: [u8; 255] = core::array::from_fn(|i| i as u8);
    let msg: [u8; 137] = core::array::from_fn(|i| (3 * i + 1) as u8);
    let mut ws = SignScratch::try_boxed().unwrap();
    let mut sig = [0; 666];
    let sk = r[32..1377].try_into().unwrap();
    let pk = r[1377..2274].try_into().unwrap();
    try_sign_with::<H>(&mut ws, sk, &ctx, &msg, &draw, &mut sig).unwrap();
    assert!(sig == include_bytes!("../tests/vectors/master00-edges.kat")[666..]);
    assert!(verify_with::<H>(pk, &ctx, &msg, &sig));
    assert!(!verify_with::<H>(pk, &ctx, &[], &sig));
    sig[0] ^= 1;
    assert!(!verify_with::<H>(pk, &ctx, &msg, &sig));
    let before = sig;
    assert!(
        try_sign_with::<H>(&mut ws, sk, &[0; 256], &msg, &draw, &mut sig).is_err() && sig == before
    );
}
fn measure(name: &'static str, calls: usize, work: fn()) {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            #[cfg(target_os = "espidf")]
            let baseline = unsafe {
                assert_eq!(sys::heap_caps_monitor_local_minimum_free_size_start(), 0);
                [sys::MALLOC_CAP_INTERNAL, sys::MALLOC_CAP_SPIRAM]
                    .map(|cap| sys::heap_caps_get_free_size(cap))
            };
            let start = Instant::now();
            for _ in 0..2 {
                work();
            }
            let elapsed = start.elapsed().as_micros();
            #[cfg(target_os = "espidf")]
            unsafe {
                let [internal, psram] = [sys::MALLOC_CAP_INTERNAL, sys::MALLOC_CAP_SPIRAM]
                    .map(|cap| sys::heap_caps_get_minimum_free_size(cap));
                let free = sys::uxTaskGetStackHighWaterMark(std::ptr::null_mut());
                assert_eq!(sys::heap_caps_monitor_local_minimum_free_size_stop(), 0);
                println!(
                    "{name} stack_used={} heap_peak_internal={} heap_peak_psram={}",
                    STACK - free as usize,
                    baseline[0] - internal,
                    baseline[1] - psram
                );
            }
            println!("{name} calls={} total_us={elapsed}", 2 * calls);
        })
        .unwrap()
        .join()
        .unwrap();
}
// esp-pq paints a fresh pthread stack, joins the worker, then scans it.
#[cfg(not(target_os = "espidf"))]
fn host_resources() {
    use std::ffi::c_void;
    unsafe extern "C" {
        fn plat_run_measured(f: extern "C" fn(*mut c_void), arg: *mut c_void) -> usize;
        fn plat_heap_start();
        fn plat_heap_peak() -> usize;
    }
    struct Job {
        op: fn(),
        peak: usize,
    }
    extern "C" fn run(p: *mut c_void) {
        // Exclusive borrow until plat_run_measured joins this worker.
        unsafe {
            let job = &mut *p.cast::<Job>();
            plat_heap_start();
            (job.op)();
            job.peak = plat_heap_peak();
        }
    }
    for (name, op) in [
        ("empty", (|| {}) as fn()),
        ("keygen", keygen),
        ("sign", sign),
        ("verify", verify),
    ] {
        let mut job = Job { op, peak: 0 };
        let used = unsafe { plat_run_measured(run, std::ptr::from_mut(&mut job).cast()) };
        println!("{name} stack_used={used} heap_peak={}", job.peak);
    }
}
fn main() {
    #[cfg(target_os = "espidf")]
    sys::link_patches();
    println!(
        "FALCON_FIXTURE_START scratch_bytes={},{} stack={STACK}",
        size_of::<KeygenScratch>(),
        size_of::<SignScratch>()
    );
    measure("keygen", 2, keygen);
    measure("sign", 12, sign);
    measure("verify", 12, verify);
    edges();
    #[cfg(target_os = "espidf")]
    std::thread::Builder::new()
        .stack_size(80 * 1024)
        .spawn(|| {
            // Exercise standalone stack wrappers too. They are NOT the measured
            // boxed scratch path above. Complete C oracle and context/retry gates.
            const ALL: &[u8; 24 * check::KEY_RECORD] = include_bytes!(env!("FALCON_KAT"));
            for r in ALL.chunks_exact(check::KEY_RECORD) {
                check::key_record(r, |_| {}).unwrap();
            }
            check::edges(
                ROWS[0],
                include_bytes!("../tests/vectors/master00-edges.kat"),
            );
            println!("FALCON_FULL_MATCH keys=24 signatures=144");
        })
        .unwrap()
        .join()
        .unwrap();
    #[cfg(not(target_os = "espidf"))]
    host_resources();
    println!("I|exit|ok");
}
