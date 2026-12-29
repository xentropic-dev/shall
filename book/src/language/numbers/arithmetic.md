# Written numbers and arithmetic

## Writing a number

How a number is written says which kind it is. `7` is an Integer, of any
length. `7.0` and `1.5` are Reals.

A written number takes on a sized type when it meets one. With
`distance` an `f32`, `distance <= 4` compares two f32s, and in
`distance + 0.1` the 0.1 is the f32 nearest to a tenth, rounded once
from the digits as written. A minus sign in front of a written number is
part of it. A written number that the sized type cannot take, such as
300 beside a `u8`, stays the Integer or the Real it is, and the two meet
as any two types do.

```spec
define in_reach(distance: f32) -> bool
  = distance <= 4

term Stride: f32, 0.0..100.0

define a_tenth_more(distance: Stride) -> f32
  = distance + 0.1

example in_reach(4.0) = true
example a_tenth_more(1.0) = 1.1
```

## Arithmetic

- **Integer with Integer is exact.** `+`, `-` and `*` give an Integer,
  and can never be too large.
- **Natural minus Natural is an Integer.** `3 - 5` is -2.
- **Integer with Real gives a Real.** The Integer becomes the Real equal
  to it. If there is none, because it is too long, that is an error in
  the spec: nothing loses precision without it being written.
- **In a sized type the answer must still fit.** In a `u8`, `3 - 5` is an
  error in the spec, and so is `200 + 100`.
- **In `f32` and `f64` each operation is rounded on its own** to that
  precision, to nearest, ties to even. An answer too large to hold is an
  error in the spec.

```spec
define product(a: integer, b: integer) -> integer
  = a * b

define difference(a: natural, b: natural) -> integer
  = a - b

example product(4294967296, 4294967296) = 18446744073709551616
example difference(3, 5) = -2
```

A definition in a sized type has to keep its answers inside the type. A
`where` is one way to say so:

```spec
define one_more(count: u8) -> u8
  where count < 255
  = count + 1

example one_more(254) = 255
```

Without the `where`, `shall hold` reports the input that does not fit:

```text
  ✗ one_more(count=255): 256 does not fit u8 (line 3)
```

## Where two types meet

When two different types meet, both move up the tree until they meet,
and the arithmetic is done there.

| Meeting | Done as |
|---|---|
| `i32 + i64` | `i64`, the wider of two sized types when one is inside the other |
| `f32 * f64` | `f64` |
| `i64 + u64`, `u8 + i8` | plain Integers |
| `u16 + natural` | Naturals |
| `f32 * count`, with `count` an Integer | a Real, in 64 bits |
| `f32 + x`, with x a `real` | a Real, in 64 bits |
| a `number` and anything | a Number: as Integers when both values are Integers, as Reals otherwise |

To have the answer in a narrower type again, write it:
`f32(speed * count)`.

```spec
define either_sign(a: i64, b: u64) -> integer
  = a + b

example either_sign(-1, 18446744073709551615) = 18446744073709551614

term Steps: integer, 0..1000

define travelled(speed: Stride, count: Steps) -> f32
  = f32(speed * count)

example travelled(1.5, 4) = 6.0
```

## A minus sign

A minus sign in front of anything but a written number is zero minus it,
in its own type. So for a Natural it gives an Integer, and for a `u8` it
is an error in the spec unless the number is zero. For a Real it changes
the sign and nothing else.

```spec
define negated(n: natural) -> integer
  = -n

example negated(5) = -5
```

## `abs`, `min`, `max` and `sqrt`

`abs` gives the type it was given. `min` and `max` give the type where
their two arguments meet. `sqrt` takes a Real and gives the same
precision; an Integer handed to it becomes the equal Real first.

```spec
define larger(a: u8, b: i8) -> integer
  = max(a, b)

term Side:   natural, 0..1000
term Length: real, 0..1500, within 0.001

define hypotenuse(a: Side, b: Side) -> Length
  = sqrt(a * a + b * b)

example larger(3, -4) = 3
example hypotenuse(3, 4) = 5
```
