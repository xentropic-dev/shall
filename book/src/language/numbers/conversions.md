# Moving between types

## Up, down and across

- **Up the tree happens by itself.** A `u8` may be used as a `natural`,
  an `integer` or a `number`. An `f32` may be used as an `f64` or a
  `real`.
- **Down among the plain types is checked by the value.** A `number` may
  be used where an Integer is needed, and an `integer` where a Natural
  is. If the value turns out to be a Real, even 3.0, or
  to be below zero, that is an error in the spec.
- **An Integer may be used where a Real is needed**, as in `sqrt(2)`. It
  becomes the equal Real, or is an error in the spec when there is none.
- **A Real is never used as an Integer by itself.** A rounding word says
  which Integer is meant.
- **To a sized type is written**, with the type's name: `i64(n)`,
  `u8(n)`, `f32(x)`, `f64(x)`.

| | |
|---|---|
| `i8(n)` to `u64(n)` | The Integer `n` as that type. An error in the spec when it does not fit. The checker refuses a Real here: round it first. |
| `f32(x)`, `f64(x)` | The number of that precision nearest to an Integer or a Real, in one rounding, ties to even. An error in the spec only when the nearest would be too large to hold. From an f32 to an f64 nothing is lost. |

A written number handed straight to the name of a type is read at that
precision from its digits: `f32(0.1)` is the f32 nearest to a tenth.

```spec
term Share: real, 0..1

define as_byte(share: Share) -> u8
  = u8(round(share * 255))

term Reading: f64, -1000.0..1000.0

define single(x: Reading) -> f32
  = f32(x)

define wider(n: i32) -> i64
  = n

example as_byte(0.5) = 128
example single(0.5) = 0.5
example wider(-7) = -7
```

## A parameter that is a `number`

A parameter that is a `number` is tried with Integers and with Reals.
The kind of the answer follows the values: for `x * 2`, 3 gives the
Integer 6 and 1.5 gives the Real 3.0.

## Numbers, text and bits

| | |
|---|---|
| `text(n)` | A number as text. An Integer is its digits, with a minus sign in front when it is below zero. A Real is the fewest digits that read back as the same Real at its own precision, with no exponent and a digit on each side of the point: five is `"5.0"`. |
| `integer(t)` | The Integer written in a text: one or more digits, with at most a minus sign in front. Anything else is an error in the spec. |
| `real(t)` | The Real nearest to what a text says: digits, or digits, a point and digits, with at most a minus sign in front. |
| `f32(t)`, `f64(t)` | The same at a stated precision, in one step from the digits. `f32(real(t))` is two steps, and can differ. |
| `bits(x)` | The 32 bits of an f32 or the 64 bits of an f64, as one Integer, sign bit highest. A plain Real has no bits to give. |
| `f32_from_bits(n)`, `f64_from_bits(n)` | The number whose bits are the Integer `n`. An error in the spec when `n` is below zero or too long, and for bits that are an infinity or not a number. |

```spec
define written(n: integer) -> text
  = text(n)

define written_real(x: f64) -> text
  = text(x)

term Digits: text, 1..9 chars of "0123456789"

define read(t: Digits) -> natural
  = integer(t)

example written(-5) = "-5"
example written_real(5.0) = "5.0"
example read("0042") = 42

property for all n: integer:
  integer(text(n)) == n

property for all x: f64:
  f64(text(x)) == x
```

## The bits of an f32 and an f64

The bits are for a spec that must say exactly which number is meant,
without trusting anything that reads digits.

```spec
define pattern(x: f32) -> natural
  = bits(x)

define next_above(x: f32) -> f32
  where bits(x) < 2139095039
  = f32_from_bits(bits(x) + 1)

example pattern(1.0) = 1065353216
example pattern(0.0) = 0

property for all x: f32:
  f32_from_bits(bits(x)) == x

property for all x: f32:
  bits(x) < 2139095039 implies next_above(x) > x
```

The `where` keeps `next_above` to the numbers it has an answer for. The
sign bit is the highest, so every f32 below zero has larger bits than
2139095039, which are the bits of the largest f32. One more than those
is an infinity.

An f32 is a sign, eight bits of exponent and 23 of fraction, so its
Integer is `sign * 2147483648 + exponent * 8388608 + fraction`:

- Exponent 1 to 254: the size is `8388608 + fraction`, times two to the
  power of the exponent less 150. So 1065353216, which is exponent 127
  and fraction 0, is 8388608 times 2^-23, or 1.0.
- Exponent 0: the size is the fraction times 2^-149. These are zero and
  the numbers too small for the rule above.
- Exponent 255: an infinity, or not a number at all. No number in a spec
  is either.

A sign of 1 puts the number below zero. On its own it is the zero below
zero, which is equal to 0.0 and has different bits. An f64 is the same
with eleven bits of exponent and 52 of fraction.
