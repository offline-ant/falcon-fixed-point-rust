# Checked bounds (research tooling, not library code)

`./run.sh` re-runs everything in bounded steps with standard-library
Python 3 and the installed Lean 4; no network or packages. Statements,
derivations and limits are in [../NUMERICS.md](../NUMERICS.md).

| File | Role |
|---|---|
| `iv.py` | Outward-rounded interval arithmetic on integers (320 fractional bits), with exp and sqrt enclosures and a self-test. |
| `fxmodel.py` | Integer model of the Q32.64 primitives and of the sampler's accept/reject arithmetic. |
| `vectors.py` | Digest of 155,952 model thresholds; must equal the one pinned in `src/sampler.rs` (`proposal_matches_model`). |
| `samplerz.py` | Sampler-law bounds (NUMERICS 2). Reads the inverse-sigma guard constants from `src/sampler.rs`. |
| `isochronous.py` | Unnormalized concrete acceptance, geometric-count KL, catch-up probability and ideal coset normalizer variation ([work model](../ISOCHRONOUS.md)). |
| `Reduction.lean` | The integer argument-reduction lemma of NUMERICS 2.2. |
| `ranges.py` | Range theorem under the run-time guards (NUMERICS 3). Reads guard constants and tables from `src/`. |
| `graph.py` | Dual fixed-point/exact-interval port of the signing operation graph; every table entry is checked to be the nearest value of its defining formula. |
| `replay.py` | Bit-exact replay of the public traces from `scripts/history.sh`, with enclosed same-history errors (observation). |
| `keycert.py` | Per-key all-history center/sigma certificate (NUMERICS 4) for the keys in a trace or KAT file. |

The models are tied to the Rust code by differential tests only. Public
test keys only; never feed a real key to these scripts.

Follow-up proofs and assumptions: [ASSURANCE.md](../ASSURANCE.md).
`embeddings.py` checks the real input FFT columns as cyclotomic identities
and encloses the rounded forms. `primitives.py` bounds the Newton steps;
`Product.lean` checks the rounded product decomposition. `uniform.py`
propagates Q8 errors without reading a key corpus. `composition.py` checks
the constants for the explicit transcript event comparison. Run with
`python3` (without `-O`; assertions are proof obligations).
