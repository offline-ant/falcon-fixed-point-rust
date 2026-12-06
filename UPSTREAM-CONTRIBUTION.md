# Maintainer note: bounding the low-RAM Falcon-512 signing graph

For review: standard dynamic-tree signing and raw messages at
[Pornin's C `10e9c031`](https://github.com/pornin/c-fn-dsa-fx32.64/tree/10e9c031bce4705965305bb7e5923f8cd8e286e5).
Two C changes pose different decisions. Neither depends on accepting the Rust proofs.

## The C decisions

### [PR #1: portability](https://github.com/pornin/c-fn-dsa-fx32.64/pull/1) — preserve the signing map

At `17fe22b`, the sanitized transcript completed and matched all 165,096 unsanitized baseline bytes.
Fatal UBSan had stopped the public baseline run. The patch addresses representable FFT doubling,
unaligned SHAKE reads, a SIMD half-width guard, scalar carry declarations and CPU/OS dispatch. Not
every change addresses an observed failure. Scratch overlays still require the documented
aliasing/build assumptions.

[Exact-head test report and unrun lanes](https://github.com/offline-ant/falcon-fixed-point-c/blob/945fa08dc67e7d153abb52adb6b902de62193cf4/UPSTREAM-PORTABILITY.md);
Windows, physical ARM and Cortex-M4 asm were not qualified there. **Review:** Which transcript and
small-degree checks belong in the upstream suite?

### [PR #2: candidate admission](https://github.com/pornin/c-fn-dsa-fx32.64/pull/2) — change the degree-512 key law

`a277ec2` builds on #1. C signing and verification are unchanged. The
[integer predicate](https://github.com/offline-ant/falcon-fixed-point-c/blob/a277ec2b62757461c749def5495f63bc526167b7/kgen_bounds.h)
uses rounded Q24 roots and outward Q8 enclosures to certify the extended paper's thresholds
(255, 4, 3500, 24) rather than the
[C artifact's](https://github.com/fixed-point-fndsa/fixed-point-c/blob/ad1e5bf7714d53230ad457364db8a46a1b459c94/ntrugen/src/ng_falcon.c)
256, 4, 4096, 32. The test takes quadratic work per solved candidate, with one 257-word Q24 table and no
extra stream bytes or external scratch. The scalar and AVX2 paths use the same test.

A separate integer oracle agreed on 512 complete keypairs (254 retries among 766 solved candidates);
three of 24 fixture masters changed keys. Those retries are not the preliminary floating-FFT survey’s
174/512 *first ordinary keys* outside at least one paper bound. Admission suffices but is not
necessary, and proves no hardness property of the filtered keys. **Review:** Should this be generator
policy, or a reference predicate outside it?

[Contract](https://github.com/offline-ant/falcon-fixed-point-c/blob/945fa08dc67e7d153abb52adb6b902de62193cf4/CONTRACT.md)
·
[C qualification and open gates](https://github.com/offline-ant/falcon-fixed-point-c/blob/945fa08dc67e7d153abb52adb6b902de62193cf4/QUALIFICATION.md).

The recorded Clang 21.1.8 `-O2` suite passed 18 printed groups on each PR head. Research-tree GCC
scalar, forced-limb sanitizer, WASI and emulated ARM results are not PR-head runs; the C release gate
intentionally fails.

## What the Rust analysis adds

- **An executable second implementation.** [The port](src/keygen/PROVENANCE.md) uses typed scratch and
  exact bounded convolutions. [Public byte gates](tests/README.md#milestones) distinguish the pristine
  and filtered mappings. Rust revalidates imported private keys and
  [fails closed off-domain](NUMERICS.md#guard-transitions); those are not proposed C signing
  semantics.
- **A uniform center bound.** The
  [C numerical report](https://github.com/offline-ant/falcon-fixed-point-c/blob/945fa08dc67e7d153abb52adb6b902de62193cf4/NUMERICS.md)
  leaves uniform center accuracy open. In the
  [Rust arithmetic model](ASSURANCE.md#2-uniform-rounding-and-guard-reachability), weighted residual
  energy bounds the integer part of the center; subtracting the identical rounded update prevents its
  error compounding on return. Compare to exact ffSampling at the same preceding integers. For every
  valid admitted key, correct modular inputs, challenge and finite-offset history, RMS center error
  across 1024 draws is `<2^-31`, relative inverse-width error `<2^-43`. Are the shear, cancellation and
  virtual-store arguments sufficient for this graph?
- **Two ideal comparisons.** The [finite leaf law](NUMERICS.md#normalized-output-law-s6) and
  [adaptive transfer](ASSURANCE.md#3-output-events-under-fresh-ideal-streams) compare signatures *and
  failures* with a specified exact oracle. Is that the right comparator, including modular
  reconstruction and retries? Separately, [the work argument](ISOCHRONOUS.md) bounds one-trial mass
  for the actual CDT/threshold, then compares counts, refills and outer stopping **jointly** with
  outputs under consistent replay. The
  [follow-up KL derivation](ISOCHRONOUS.md#follow-up-a-shorter-tv-bound) sharpens only the TV estimate
  in that experiment, not the software or the pinned checker.
- **A narrow compiler question.** Would the
  [S3 C object comparison](qualification/division.md#c-object-comparison-and-references) be useful as
  a build advisory? It is not a linked C firmware result. Rust's
  [physical run](qualification/README.md) predates its `48049f6` division revision. No final binary's
  latency has been shown to follow the ideal work model.

## Attribution

The low-RAM graph, rounding, tables and stream are [Pornin's work](https://eprint.iacr.org/2026/1915).
The spectral conditions come from
[de Almeida Braga, Fouque, Lachguel & Prest](https://ddealmei.github.io/assets/pdf/papers/2026-crypto-falcon_fxp.pdf),
Algorithm 2/Lemma 7; Table 5 recommends hybrid and large-polynomial checks and suggests the other two.
The certificate and its placement are the proposed changes.
[Other 32.64 embedded work](https://eprint.iacr.org/2026/2431) also studies same-history precision, on
different arithmetic. Neither fixed-point Falcon nor
[the principle of width-scaled isochrony](ISOCHRONOUS.md#1-one-proposal-bound-the-unnormalized-mass)
is new here. The oracle builds on esp-pq's transcript and qualification harness.
[Source revisions, licenses and imported modules](src/keygen/PROVENANCE.md) identify the port's shared
lineage; it is not clean-room.

AI agents prompted by Roelof prepared the patches, port, tests, mathematical arguments, follow-up
checks and this note. Project records credit OpenAI GPT-6.2 Astra agents and Fable's earlier numerical
replay. Separate agent checks are not independent human peer review or endorsement. Neither
implementation is recommended for deployment.
