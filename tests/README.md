# End-to-end differential (public data only)

`tests/tools/oracle.c` reproduces the public input schedule in
`esp-pq/qualification/falcon_transcript.c`. This C **test executable** is
separately built against the chosen C checkout; Rust never loads or links it.
The pinned baseline is Thomas Pornin's c-fn-dsa-fx32.64 at
`10e9c031bce4705965305bb7e5923f8cd8e286e5` (Unlicense). Do not use any of
the test keys or draw derivations for signing real data.

Each `full.kat` contains 24 records, one per master (`[i; 32]`, i=0..23).
A record is `kg[32] || sk[1345] || pk[897]` then, three times,
`msg[64] || draw[40] || sig[666] || alt_draw[40] || alt_sig[666]`.
`tests/vectors/master00.kat` is the first 6702-byte record (identical for
both C keygens). `cargo test --release --offline --test public_kat` checks it.
Seeded Rust keygen is checked against every signing and verifying key byte;
Rust signs with its generated private key, and tests both draws against the
entire expected signature. All signatures must verify; changed context and
message must not. The historical verifier sees the *Rust-generated* public
transcript, not the full fixture. wasm32 runs the same comparison in a
no_std, zero-import cdylib; there is no host callback for crypto or entropy.
No test harness or fixture is included in the shipped library.

`master00-edges.kat` has two additional 666-byte signatures: empty raw
message and context; then a 255-byte context with a 137-byte raw message.
In the latter case the first attempt fails. The selected public draw (index
654) gives a signature containing attempt **1**'s nonce. `oracle.sh` checks
this independently with Python hashlib, without inspecting internal Rust or
C sampler state. Cross-target tests compare both complete signatures and
reject a 256-byte context. This demonstrates one actual retry; it is not
coverage of all 27-attempt histories.

Run from rust/. With the Rust **upstream-only milestone** (`upstream-exact`) checked out, using the scripts at that tag:

```sh
scripts/oracle.sh
scripts/matrix.sh target/oracle
```

With the corrected Rust keygen (same public API):

```sh
scripts/oracle.sh ../c target/corrected
scripts/matrix.sh target/corrected
```

The optional second matrix argument selects `native`, `arm64` (static musl +
QEMU), or `wasm` (Node). Each differential execution is limited to 55 seconds.
Everything writes under `target/`; no installs or edits to reference source.
The historical verifier script assumes the qualification checkout and Cargo
cache already exist. Build-time tools: clang, Python stdlib, cargo/rustc,
node, qemu-aarch64, aarch64-linux-musl-gcc.

Observed with rustc 1.100.0 on the upstream Rust milestone: **all three
platforms** passed for all 24 full key pairs and 144 signatures; fn-dsa 0.4.0
accepted all 144 and rejected wrong messages/contexts. Public transcript:
165096 bytes, SHA-256 `f039ab7e87ea3301f280a6168da796fb8aed96c7f402d8f35f2e7606fcbbbcc9`
(matches the prior qualification); enriched C fixture SHA-256
`0e2584a4126510556b56fb3add7386a83976f0ac56ea1e0ade142992051714e4`.

For C512-Q8-v1, C revision `189b11fcfe98db7bd3cddd96e672dc8b6a8d8ac0`
produces `d5857db09cec3fc8cfbb1dc3f6ede8ef69383227affdf33cb7f0d0f0430ed946`
(full) and `ab5cb3824381ce63eded3c9ddc43ccf6995578bab3907ac16ac3266a95eb92ce`
(public). Masters 2,17,21 change. Confirmed on all three Rust targets and by
the historical verifier; `evidence/final-matrix.txt` records the run against
C `4455f97` after the certificate-timing changes.
`tests/vectors/{corrected,upstream}-master02.kat` are the third records of
the corresponding C fixtures. The import test rejects that old secret key
but verifies its previously generated public signature. These are byte-level
regression gates, not worst-case range, leakage or sampler error bounds.

Additional native research tests (each executable bounded to 55 seconds):

```sh
scripts/oracle.sh ../c target/corrected
RUSTFLAGS='-C overflow-checks=yes' scripts/keys512.sh target/corrected
scripts/history.sh ../c
```

The first additional corpus uses the public LE256 masters 0..511 and the
qualification keygen domain (not the repeated-byte schedule). For each
`kg[32]||sk[1345]||pk[897]`, all key bytes match; see `evidence/keys512.txt`.
The history script uses public seeds `i||00^31` for i=0..23, ctx `ref`, msg
`stats` and draw=seed, as in `../c/qual/trace.c`. It builds that C probe in
`target/history` and adds two observation points in a **temporary copy** of
the Rust source (never in the real library). It compares raw final-attempt
traces, not just hashes: sk[1345], 512 LE16 challenges, 1024 centers then
1024 inverse sigmas (each 12-byte signed Q32.64 little endian), 1024 signed
LE32 sampled coefficients. The C trace requires a little-endian native host.
