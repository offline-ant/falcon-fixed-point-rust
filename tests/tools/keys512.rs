// Built as a separate test, never a library RNG or provisioner. Include only
// the synthetic C fixture produced by oracle's --keys512 mode.
use falcon_fx512::keygen;
const ROW: usize = 32 + 1345 + 897;
const C: &[u8; 512 * ROW] = include_bytes!(env!("PUBLIC_KEY_KAT"));
fn main() {
    for (i, row) in C.chunks_exact(ROW).enumerate() {
        let (mut sk, mut pk) = ([0; 1345], [0; 897]);
        keygen(&row[..32], &mut sk, &mut pk);
        assert!(
            sk[..] == row[32..1377] && pk[..] == row[1377..],
            "public master {i}"
        );
    }
    println!("512 complete corrected secret/public keypairs match");
}
