# Q32.64 division and square root — software gate

**Keep the deployment hold.** In the new ESP32-S3 release fixture the only
conditional jumps in the two Newton routines are their fixed backedges; neither
calls a helper. This removes a specific mismatch between the old binary and the
[ideal work model](../ISOCHRONOUS.md). The model permits variable work such as
proposal counts; it does not simulate key-derived carries or normalization
counts. It does not *require* branchless code if cost is already public given
the modeled transcript. But there is no such argument for these operands, nor
for treating their branch costs as noise on replay. Eliminate those paths rather
than add a declassification. No claim about operand latency follows from the
new instruction sequence. [Build IDs, branch sites and tests](../evidence/division.txt).

## Arithmetic that must not change

* Count leading zeros of a word `x` by scanning `x|1` and adding one iff `x`
  was zero. Folding its two halves with OR gives a value in `0..65535`; after
  subtracting one only zero has the sign bit set. For the fraction, scan its
  high word if nonzero, otherwise scan its low word and add 32, using that
  mask rather than a private word index. This includes clz(0) = word width.
* Keep the original right-then-left normalization of **both** operands. Split
  each count `e <= 64` into `t=e>>2`, `u=(e-t)>>1`, `e-t-u`, all at most 24.
  Each step combines two adjacent words at fixed offsets; the cross term uses
  shifts by `31-s` and by one, so even `s=0` is defined. Sign-fill on the
  right, drop high bits on the left. Composition is the same floor or low-96
  shift. No discarded numerator bit is restored.
* On 32-bit targets add the base-`2^32` columns in two half-word sums. For at
  most five terms with carry-in at most five, each sum including propagation
  fits `u32` (`5*65535+5`); carry-out is at most five. `Product.lean:column`
  checks their recombination over natural numbers. Subtraction is addition
  of the complement with carry-in one. No conditional carry or wide addition
  is needed. The 64-bit path retains the widened product decomposition.
* Number product columns starting at zero. Widen each pair of input words
  separately, interpreting only each operand's top word as signed. Place the
  low and high halves of each product starting at its column `i+j`. Carry
  from column zero is just the high half of `x0*y0`. Add `2^31` in column one
  (rounding), propagate and return columns 2, 3 and 4. In column 4 also add
  the sign extensions (0 or −1) of the signed products starting in column 2;
  higher columns cannot affect the result. This is the low 96 bits of
  `floor((A*B+2^63)/2^64)` for **signed scaled integers**, including negative
  half ties. A fractional operand is the same product with top word zero.
  Audit still checks the exact widened result before narrowing, and now also
  compares the limb result. The algebra and tests are not a Rust refinement
  theorem.
* Five reciprocal and eight inverse-root iterations, constants, operation
  order and all intermediate roundings are unchanged. In particular sqrt
  starts with the logical shift by 12, retains the fractional iterate, and
  shifts it **before** the last product (`xf >> 6`). Neither operation is a
  new correctly rounded real quotient/root. No stream, key, API, allocation,
  dependency, profile or signing decision changed.

## Reference choices and C upstream decision

* [BearSSL Big Integer Design](https://www.bearssl.org/bigint.html) leaves
  headroom in i15/i31 limbs for carries and distinguishes platforms with
  suitable widening multiplies. Here headroom is temporary: split the column
  sum, not the stored Rx representation. The word products still need review.
* RustCrypto `utils` `8895e247`, local `ctutils/src/primitives.rs`: explicit
  borrow/carry bits (*Hacker's Delight* §§2-12, 2-13), wordwise zero counts
  and target fallbacks. `cmov/src/backends/soft.rs` qualifies portable mask
  code as best effort, like the `subtle` choices reviewed in [TIMING](../TIMING.md).
  A hidden boolean alone doesn't fix carry branches *inside* widened products.
  No imported implementation, barrier, inline asm or new crate here.
* Cached RustCrypto `crypto-bigint` 0.7.11 `src/uint/div_limb.rs` normalizes a
  nonzero divisor and precomputes a reciprocal following [Möller–Granlund](https://doi.org/10.1109/TC.2010.143);
  its initial estimate uses fixed-width shift/subtract instead of a private
  lookup. That is integer quotient/remainder, **not** our rounded Newton map.
* Pornin `sign_rx.c` uses nonzero CLZ, word shifts and masked normalization;
  the bit-at-a-time divider under `#if 0` is not executed. `sign_inner.h`
  selects intrinsics or widened arithmetic on suitable hosts, word multiply
  and `uint64_t` carry propagation otherwise. `Makefile` defaults to Clang
  `-O2 -fno-strict-aliasing`; `Makefile.cm4` explicitly enables a separate
  Cortex-M4 asm path. Neither specifies the Rust LLVM/S3 lowering.
* Lace `core/libs/fips/{README.md,build.rs}` documents Xtensa GCC `-Os` carry
  branches vs `-O2` `saltu` for libdecaf; `faest-aes/README.md` documents a
  similar wide subtract. Those are C observations, not a Rust compiler switch.
  We compared `sign_rx.c` from pristine `10e9c031` and corrected `98087010`
  read-only with the pinned S3 GCC. Objects are identical between sources at
  each tested level (`-O2`, `-Os`). `-O2` shows only the loop tests in both
  routines; `-Os` branches on product carries in the arithmetic they use.
  These are translation-unit inspections, not a linked C firmware assessment.

**Recommendation to owner:** privately share the compiler/flags, C object
comparison and small disassembly excerpt as a portability/build advisory.
The *class* of carry lowering is shared under the size-oriented C build;
Rust's old wide-shift/LLVM control flow and this patch are Rust-specific.
Suggest checking final links if supporting carry-flag-less targets. No claim
about leakage in upstream defaults, Cortex-M4 asm, exploitability, incorrect
outputs or a CVE. No upstream contact made.

The new S3 image was linked and inspected, **not flashed**. The previous
physical KAT, time, stack and heap results in [README](README.md) belong to
that older firmware. Private cursor addresses, other arithmetic and callees,
cache/PSRAM, spills, VM lowering, interrupts and prior state remain outside
the work bound. Neither proof checks nor matching public vectors close those
gates. No targeted measurements or live service tests.
