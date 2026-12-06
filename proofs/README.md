# Checking the mathematical bounds

From the Rust root run `proofs/run.sh` (standard-library Python 3, 55 s per step). **Read the log:**
an exit of zero can include skipped Lean or corpus checks. For full
coverage use an existing Lean 4 executable on PATH and first create `target/history/rust.bin`,
`target/corrected/full.kat` and `target/corrected/keys512.kat` with the
[public fixture commands](../tests/README.md#run-the-corrected-matrix). Run Python without `-O`;
assertions are proof obligations. Only use public test keys.

For the analytic global parameter check, run `python3 "$C/qual/parameters.py"` in the same
qualification environment (`C` as in the fixture commands). This check is not part of `run.sh`.

| Question | Tools in this directory | Derivation |
|---|---|---|
| What arithmetic is modeled? | `iv.py` (320-bit outward enclosures); `fxmodel.py` (integer operations); `graph.py` (integer/real graph and table checks); `vectors.py` (155,952-threshold digest) | [Assumptions](../NUMERICS.md#1-assumptions-and-evidence) |
| What is the returned leaf law? | `samplerz.py`, `Reduction.lean` | [S1–S6](../NUMERICS.md#2-the-concrete-integer-sampler) |
| What fits, and with what per-key error? | `ranges.py`, `keycert.py`, `replay.py` | [Guards](../NUMERICS.md#3-range-theorem-for-the-guarded-signer), [per-key recursion](../NUMERICS.md#4-per-key-all-history-analysis) |
| What holds without a key corpus? | `embeddings.py`, `primitives.py`, `Product.lean`, `uniform.py`, `composition.py` | [Exact graph, uniform bound and adaptive output law](../ASSURANCE.md) |
| What about work? | `isochronous.py` (acceptance mass, KL of counts, refills, ideal normalizers and pinned example); `finite.py` (separate bounded-schedule shortage) | [Work comparison](../ISOCHRONOUS.md), [finite alternative](../SIGNING-TIMING.md#shortage-bound) |

The [baseline](../evidence/proofs.txt), [Astra follow-up](../evidence/astra-proofs.txt),
[scheduled-reader](../evidence/isochronous.txt) and [division](../evidence/division.txt) records
belong to distinct revisions. The scripts check inequalities and integer identities, not the entire
derivations or Rust binaries. The
[later TV refinement](../ISOCHRONOUS.md#follow-up-a-shorter-tv-bound) is a hand calculation, not
output of `isochronous.py`.
