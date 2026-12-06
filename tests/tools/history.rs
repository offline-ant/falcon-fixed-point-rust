// Standalone native probe on public test data, compiled ONLY in a disposable
// copy of src/ (see scripts/history.sh). No observer exists in lib builds.
mod certificate;
mod core_sign;
mod keygen;
mod rx;
mod sampler;
mod shake;
mod wipe;
mod wire;
mod xpoly;
use rx::Rx;
use std::cell::RefCell;
use std::io::{self, Write};

#[derive(Default)]
struct Row {
    c: Vec<u8>,
    mu: Vec<u8>,
    isigma: Vec<u8>,
    z: Vec<u8>,
}
thread_local!(static ROW: RefCell<Row> = RefCell::default());

fn challenge(c: &[u16]) {
    ROW.with_borrow_mut(|r| {
        *r = Row::default(); // C trace emits only final (accepted) attempt
        for x in c {
            r.c.extend(x.to_le_bytes());
        }
    });
}
fn observe(mu: Rx, isigma: Rx, z: i32) {
    fn push(v: &mut Vec<u8>, x: Rx) {
        v.extend(x.frac().to_le_bytes());
        v.extend(x.floor().to_le_bytes());
    }
    ROW.with_borrow_mut(|r| {
        push(&mut r.mu, mu);
        push(&mut r.isigma, isigma);
        r.z.extend(z.to_le_bytes());
    });
}
fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    for i in 0..24 {
        let mut seed = [0; 32];
        seed[0] = i;
        let (mut sk, mut pk, mut sig) = ([0; 1345], [0; 897], [0; 666]);
        keygen::keygen(&seed, &mut sk, &mut pk);
        assert!(core_sign::sign(&sk, b"ref", b"stats", &seed, &mut sig));
        out.write_all(&sk)?;
        ROW.with_borrow(|r| {
            assert_eq!(r.c.len(), 1024);
            assert_eq!(r.mu.len(), 12288);
            assert_eq!(r.isigma.len(), 12288);
            assert_eq!(r.z.len(), 4096);
            for v in [&r.c, &r.mu, &r.isigma, &r.z] {
                out.write_all(v)?;
            }
            Ok::<(), io::Error>(())
        })?;
    }
    out.flush()
}
