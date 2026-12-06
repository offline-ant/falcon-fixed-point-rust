# Source provenance

## Solver, ring and codec

Thomas Pornin's
[`rust-fn-dsa` at `dc1832bc`](https://github.com/pornin/rust-fn-dsa/tree/dc1832bc755a2803c82b7d43a0a32af25dce5c42)
is the `.cargo_vcs_info.json` revision for both cached 0.4.0 packages. SHA-256 of the archives:

```
d1dcea5794c0cd70a7b084851a6ab8b070c956b332d8b91760d569e5a6778218  fn-dsa-kgen-0.4.0.crate
1635e68ba9d301da36ab5fb4a78e5dc006c3b0faa8ea07f2acb986d880512579  fn-dsa-comm-0.4.0.crate
```

`fxp`, `mp31`, `ntru`, `poly`, `vect` and `zint31` derive from the scalar `fn-dsa-kgen` solver. Its
32.32 transform is **not** the Q32.64 signing transform. `mq`, [the wire codec](../wire.rs) and
[reference Keccak](../shake/reference.rs) derive from `fn-dsa-comm`. Adaptations remove hardware
dispatch, hash/bigint test dependencies and `DefaultIsZeroes` on FXR, and inline `B_INF`. Neither
historical crate is linked. The public key encodes external NTT coefficients, not time-domain
coefficients.

## Signing graph and local changes

The
[pinned Unlicensed C](https://github.com/pornin/c-fn-dsa-fx32.64/tree/10e9c031bce4705965305bb7e5923f8cd8e286e5)
supplies the outer keygen and last-coefficient parity retry (`kgen.c`, `kgen_gauss.c`).
`sign_inner.h`, `sign_rx.c`, `sign_xpoly.c`, `sign_sampler.c` and the standard paths of
`sign_core.c`/`sign.c` supply the signing graph, constants, rounding and stream order. The port keeps
only degree-512 tables and subtrees. [`Rx`](../rx.rs) uses three `u32` limbs; typed arrays replace C's
overlapped byte scratch. The [certificate](../certificate.rs) uses 257 Q24 quarter-wave entries
checked against the
[C interval construction](https://github.com/offline-ant/falcon-fixed-point-c/blob/945fa08dc67e7d153abb52adb6b902de62193cf4/qual/roots.py).

Only for **exact integer** operations, [the Rust signer](../core_sign.rs) substitutes bounded
negacyclic convolution for a second NTT/CRT. Gram coefficients have magnitude ≤16822 by
Cauchy–Schwarz; mixed terms fit the unique centered lift (`2*512*31*127 < q*q'/2`). In the final
product centered residues modulo `q'=18433` have magnitude ≤9216, so `512*(31+127)*9216 < 2^30` bounds
the accumulator. Here `q=12289`. This adds no rounding. In contrast, the three rounded products of a
complex multiply, projected division *before* multiplication, and right-then-left traversal cannot be
reordered on that argument. Rust does not inherit the C RAM budget.

Both upstreams and this port use the [Unlicense](../../LICENSE). For the upstream-only and corrected
byte checkpoints see the [fixture history](../../tests/README.md#milestones).
