# Exact meanings

These are the meanings an implementation must share with the spec. Each
is short here; the pages on [numbers](numbers/index.md),
[expressions](expressions.md) and [terms](terms.md) say more.

- An Integer is exact at any size. In a sized type for an Integer an
  answer that does not fit is an error in the spec; nothing wraps round.
- `/` between Integers is exact or is the nearest Real to the true
  quotient, rounded once. `div` and `mod` round down, `quot` and `rem`
  toward zero, so `(a div b) * b + a mod b` and
  `(a quot b) * b + a rem b` are both always `a`. Dividing by zero is an
  error in the spec, and so is what is left of it.
- `f32` is IEEE 754 single precision and `f64` double. A plain `real`
  is worked out as an `f64`. Each operation is rounded on its own, to
  nearest, ties to even, and a product and a sum are never fused into
  one operation. A result that is infinite or not a number is an error
  in the spec: one too large after rounding, a division by zero, the
  square root of a number below zero. A result too small to hold is
  rounded like any other, to zero if need be, and is not an error.
- A Real has two zeros. They are equal in every comparison. A minus
  sign in front changes the sign and nothing else, and `abs` clears it.
  `min` and `max` give their second argument only when it is strictly
  smaller, or strictly larger, so of two zeros they give the first.
- `floor`, `ceil`, `trunc` and `round` give the exact Integer, however
  large.
- A written number that meets a sized type is rounded once, from its
  digits. `f32(x)` and `f64(x)` round once from the number they are
  handed, so `f32(f64(n))` is rounded twice, and for a long Integer it
  can differ from `f32(n)`.
- Comparing an Integer with a Real is exact: neither is rounded first.
- `f32_from_bits` is an error in the spec for a number below 0 or above
  4294967295, and for bits that are an infinity or not a number.
  `f64_from_bits` is the same for 64 bits.
- Text length counts characters (Unicode scalar values), not bytes.
  `char_at` and `at` count from zero; asking for a position that is not
  there is an error in the spec.
- `slice` counts the same way. A slice that asks for what is not there
  is an error in the spec: `from` below zero, `to` above the length, or
  `from` above `to`. Nothing is cut down to fit, and positions are not
  counted back from the end.
- A call that breaks the `where` of a definition is an error in the
  spec.
- `with` works out the value copied and every new value, whether or not
  the field is ever read.
- An argument that breaks its term is **rejected**: a number outside
  the range of its term or outside its type, such as 256 for a `u8` or
  -1 for a `natural`, a text of the wrong length or with a character
  that is not allowed, a list with the wrong number of items or with a
  bad item. Implementations must refuse it too.
- Inside a spec, what one requirement or definition hands to another, or
  gives back, is checked against its term in the same way, and breaking
  it is an error in the spec. A list that grows as a definition calls
  itself therefore wants a plain `list of` type, not a term with a
  limit on its items.
