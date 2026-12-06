import Lean

/- Integer semantics of src/rx.rs::mul: expand integral and fractional
   terms *before* rounding. Low 32-bit signed integral product can differ
   from the mathematical one by any multiple of 2^32 without affecting
   the 96-bit result. Does not verify extraction of Rust/LLVM. -/
namespace Falcon512
abbrev U : Int := 18446744073709551616
abbrev H : Int := 9223372036854775808

theorem product (ah al bh bl : Int) :
  ((ah*U+al)*(bh*U+bl)+H)/U =
    ah*bh*U + ah*bl + bh*al + (al*bl+H)/U := by
  have h : (ah*U+al)*(bh*U+bl)+H =
    (ah*bh*U+ah*bl+bh*al)*U+(al*bl+H) := by grind
  rw [h, Int.mul_add_ediv_right _ _ (by decide : U ≠ 0)]

theorem wrap_integral (full integral cross k : Int)
    (h : integral = full + k * 4294967296) :
    (integral*U+cross) % (2^96) = (full*U+cross) % (2^96) := by
  have e : integral*U+cross = (full*U+cross)+k*(2^96) := by grind
  rw [e, Int.add_mul_emod_self_right]
end Falcon512
