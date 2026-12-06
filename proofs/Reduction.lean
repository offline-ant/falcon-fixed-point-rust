/- Argument reduction of the Bernoulli threshold (src/sampler.rs,
   `ber_threshold`), over exact integers in units of 2^-64.

   X    : the argument x >= 0 (NUMERICS.md 2.2 shows X < 62 * 2^64)
   p    : Rx product x * INV_LOG2, i.e. nearest (ties up) of X*INV/2^64
   si   : its integer part
   The remainder r = X - si*LOG2 is then in [0, LOG2 + 2]: it never goes
   negative, so taking its 64-bit fraction does not wrap.

   This checks the integer statement only. It does not formalize the Rust
   code, the bound on X, or the polynomial that consumes r. -/
namespace Falcon512

def LOG2 : Nat := 12786308645202655660
def INV : Nat := 26613026195688644983

theorem reduction (X p si : Nat)
    (hX : X < 62 * 18446744073709551616)
    (hp : p = (X * 26613026195688644983 + 9223372036854775808) / 18446744073709551616)
    (hs : si = p / 18446744073709551616) :
    si * 12786308645202655660 ≤ X ∧
    X - si * 12786308645202655660 ≤ 12786308645202655660 + 2 ∧
    si ≤ 89 := by
  omega

example : LOG2 = 12786308645202655660 ∧ INV = 26613026195688644983 := by decide
example : (18446744073709551616 : Nat) = 2 ^ 64 := by decide

end Falcon512
