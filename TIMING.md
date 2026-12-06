# Timing review: source changes and the links inspected

**The signer is variable-time.** The [ideal-stream comparison](ISOCHRONOUS.md) counts particular
events, not cycles. Even at an ordinary leaf the address of the next load depends on a private cursor.
The API also validates the key on each signing call, outside that experiment. No final service, CPU or
VM has been shown to expose only a function of public data, the result and modeled work.

## Which build?

| Rust | Observation (public fixtures, release links only) |
|---|---|
| [`adf9d2a` vs `3634c2b`](evidence/timing-review.txt) | Certificate masking, digest and guard reductions, q′ lift and Keccak changes below. Selected native/WASM checks also passed with fat LTO and one codegen unit. WASM division still called `__multi3`. |
| [`4b79ff8` through `c0cec95`](evidence/signing-timing.txt) | Full-word comparison removed the byte-mismatch backedge on x86-64, arm64 and WASM. The **153-byte** reader still branched on refill. Moving the leaf and WASM split/merge out of the recursive frame reduced observed explicit WASM stack decrement from 45,376 to 37,888 B. |
| [`8ed3a32`](evidence/isochronous.txt) | Scheduled **288-byte** window: refill by proposal count plus catch-up, not fixed addresses. Median time for a warm pass of 144 checked signatures on a Ryzen 5950X: 179.5 ms vs 177.4 ms at `2706a2c`. Not a latency distribution. |
| [`79a3485`](qualification/README.md) | Physical S3 fixture passed. The linked Newton division branched on carries. Board time and resource observations belong to this build. |
| [`48049f6`](qualification/division.md) | Revised division/sqrt: S3 link has only fixed Newton backedges and no calls in these routines. **Not run on S3.** Native and emulated arm64 matrix links have no conditional jumps/calls in those bodies; WASM has one counter backedge per body and no calls there. |

## Why the compatible changes preserve bytes

**Certificate and import.** The integer ceiling division still takes 60 rounds. Hiding the 0/1
comparison result with `black_box` before forming the quotient bit and subtraction mask discouraged
LLVM from branching on `r >= d` in the inspected `adf9d2a` loop. The remaining backedge used the
public counter (native, arm64, WASM). `black_box` is an identity and best-effort hint, not a
cryptographic primitive.

The embedded digest comparison OR-reduces XORs over all 64 bytes instead of stopping at a first
difference. For G3, with `L=32*d[i]`, OR-reduce both signed differences `L+v` and `L-v` over every
component: they fit i128 and a sign bit means a violation. Equality passes. The reviewed links used
public strides and a final decision, not uniform control flow throughout admission.

**Residue reductions.** For the q′ lift (`q'=18433`), `R=round(2^46/q')=3817541593` gives the nearest
integer quotient of every i32 `x` as `(x*R+2^45)>>46`. Error before rounding is at most
`2^-16 < 1/(2*q')`, the minimum gap to a half-integer. The intermediate magnitude fits i64; subtract
the quotient times q′ for the unique centered residue in `[-9216,9216]`.

Challenge expansion still discards the same LE16 words. For `w<65536`, multiplying by
`ceil(2^32/12289)=349497` then shifting right by 32 gives `floor(w/q)`: the overestimate before
flooring is less than `65536/2^32 < 1/q`. Subtraction gives the exact residue. The unit test covers
all 65,536 words. Neither reduction requires a private-numerator remainder in the reviewed WASM sites.

**Commitment and candidate checks.** Ten CDT bytes precede an unsigned big-endian comparison word `x`.
For threshold `t`, `x<t` is exactly lazy lexicographic acceptance; equality rejects.
`1 + clz((x^t)|1)/8` (integer quotient) counts through the first mismatch or returns eight on
equality. Commit only those bytes after the ten.
[The window invariant](ISOCHRONOUS.md#2-why-refills-can-be-included-but-not-addresses) proves the next
proposal starts at the same byte as in C, even on a catch-up.

A candidate needs `9*512 + sum(floor(abs(v)/128))` bits for `s1`. Check that against 5000, both
inclusive coefficient bounds and the norm before packing anything. Centered `s1` modulo q′ is strictly
between −q and q, so one conditional add yields an external residue; its squared sum fits u64. The
saturation value for `s0` already exceeds the norm limit. The same predicates decide success; rejected
candidates no longer enter a partial variable-length encoding. Reusing the challenge and NTT work
buffer is valid because a retry regenerates the challenge.

**Lowering and storage changed across revisions.** `adf9d2a` split the normalization left shift `e`
into `a=floor(e/2), b=e-a`, both ≤32. Two left shifts and a carry shifted right by `32-a` then `32-b`
gave the same low 96 bits without a shift by 64. This removed two WASM `__ashlti3` calls, not all
helpers. The
[current column and shift argument](qualification/division.md#arithmetic-that-must-not-change)
supersedes that lowering.

At `adf9d2a`, permuting Keccak in place removed a 208-byte WASM frame. Field fills and a hint on reset
storage were the wipe strategy **then**; [current scratch erasure](README.md#backends-and-storage)
uses volatile stores. Neither accounts for all compiler-created copies.

## Reinspection and limits

After the [matrix build](tests/README.md#run-the-corrected-matrix), run:

```sh
scripts/timing-review.sh target/corrected
scripts/frames.sh target/corrected/kat.wasm
scripts/wasm-watermark.sh target/corrected/kat.wasm
```

The first command saves final-link listings and checks selected WASM patterns. A pass is not an
all-path check. The watermark instruments stack-pointer writes in a **copy** of the 1 MiB-stack
module. At `48049f6` the matrix harness observed 36,976 B of explicit decrement. This excludes engine
frames, locals and accesses without a pointer change; it is not a stack budget. The
[assurance-era log](evidence/astra-watermark.txt) recorded 39,920 B in its own link.

Reference implementations informed these choices; no code was imported from them:
[`subtle` 2.6.1](https://github.com/dalek-cryptography/subtle/tree/5457b5448b021d1da101ababbb854e6657233943)
(BSD-3-Clause, obscuring integer choices);
[`constant_time_eq` 0.6.2](https://github.com/cesarb/constant_time_eq/tree/7ef12b714453a666eefa98dd6bdbf44a2731d975)
(CC0-1.0 OR MIT-0 OR Apache-2.0, difference reductions);
[RustCrypto `utils`](https://github.com/RustCrypto/utils/tree/8895e247c64b9c0cc5536e33e7be11d30a94b89a)
(Apache-2.0 OR MIT, `zeroize` 1.9.2, `cmov` 0.5.4 and `ctutils` 0.4.8). Their backend-specific
guarantees do not transfer.

Keygen retries, staged import, challenge rejection, proposal counts, cursor addresses, encoding and
outer retries remain relevant. Bit scans, shifts, products, spills, memory placement, interrupts and
prior requests can affect cost. QEMU byte agreement is not physical arm64 timing; WASM instructions
are not engine instructions. There is no worst-case deadline, power/EM, fault or deployment
qualification. [A finite-schedule prototype](SIGNING-TIMING.md) is a different signing map.
