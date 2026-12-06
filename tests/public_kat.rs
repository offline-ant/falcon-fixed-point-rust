#[path = "tools/check.rs"]
mod check;

#[test]
fn master00_c_transcript() {
    const ROW: &[u8; check::KEY_RECORD] = include_bytes!("vectors/master00.kat");
    check::key_record(ROW, |_| {}).unwrap();
}
