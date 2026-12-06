# Division and square root: linked software gate at `48049f6`

The S3 ELF `da7c30dd…` (app `61f65224…`) was **linked and inspected, not flashed**. The only
conditional jumps in its two Newton routines are their fixed backedges; neither calls a helper. The
[physical fixture](README.md) used ELF `18c7175d…` at `79a3485`, where division branched on carries.
Its board byte match, time, stack and heap results are not measurements of this revision.

The [exact-head record](../evidence/division.txt) identifies binaries, toolchain, build/inspection
commands, branch sites, byte and arithmetic tests, and the unchanged optional Clippy failures. The
byte runs at this revision used native x86-64, WASM/Node and emulated arm64, not a physical ARM
target. The [work model](../ISOCHRONOUS.md) counts proposal and refill work, not secret carry branches
or private shift costs. Removing a known branch does not bound operand latency or other paths in the
binary.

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
* On non-audit 32-bit builds add the base-`2^32` columns in two half-word sums. For at
  most five terms with carry-in at most five, each sum including propagation
  fits `u32` (`5*65535+5`); carry-out is at most five. [`Product.lean:column`](../proofs/Product.lean)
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
  Audit checks the exact widened result before narrowing, and now also
  compares the limb result. The algebra and tests are not a Rust refinement
  theorem.
* Five reciprocal and eight inverse-root iterations, constants, operation
  order and all intermediate roundings are unchanged. In particular sqrt
  starts with the logical shift by 12, retains the fractional iterate, and
  shifts it **before** the last product (`xf >> 6`). Neither operation is a
  new correctly rounded real quotient/root. No stream, key, API, allocation,
  dependency, profile or signing decision changed.

## C object comparison and references

`sign_rx.c` in pristine `10e9c031` and corrected `98087010` produced identical S3 objects **at each
tested flag** under ESP GCC 14.2.0. With `-O2` only loop tests appeared in the two routines; `-Os`
produced carry-dependent branches in their product arithmetic. This is a translation-unit comparison,
not linked C firmware, a Cortex-M4 result or a prescription for Rust. Pristine C defaults to Clang
`-O2`; `-fno-strict-aliasing` was added in the portability patch. `Makefile.cm4` selects a separate
assembly path. The bit-at-a-time divider under `#if 0` is not executed.

[BearSSL](https://www.bearssl.org/bigint.html) leaves headroom in stored limbs; here the headroom is
temporary in a column sum. RustCrypto `ctutils`/`cmov` at `8895e247` informed carry/mask review;
`crypto-bigint` 0.7.11's [Möller–Granlund](https://doi.org/10.1109/TC.2010.143) reciprocal is for
integer quotient/remainder, not this rounded Newton map. Lace's libdecaf and faest-aes notes also
distinguish Xtensa GCC carry lowering by optimization level. No implementations were imported. The C
observation merits a portability/build question, not a claim about upstream leakage or incorrect
output.
