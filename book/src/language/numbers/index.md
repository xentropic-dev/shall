# Numbers

A spec says as much about a number as the requirement needs, and no
more. `number` says only that it is a number. `u8` says it fits eight
bits.

```text
number                              any number
├── integer                         no fractional part, any size
│   ├── natural                     zero or more, any size
│   │   └── u64 ⊃ u32 ⊃ u16 ⊃ u8    zero or more, limited size
│   └── i64 ⊃ i32 ⊃ i16 ⊃ i8        negatives too, limited size
└── real                            may have a fractional part, precision not stated
    ├── f64                         about 16 significant figures
    └── f32                         about 7 significant figures
```

Read `⊃` as "contains": every `u8` is a `u16`. Every `f32` is also an
`f64`, since 64 bits hold any 32-bit value exactly.

## Plain types

The four words from mathematics are the plain types. They say what kind
of number a value is and nothing about how a machine holds it.

| Plain type | Means |
|---|---|
| `number` | Any number: an Integer or a Real. |
| `integer` | No fractional part, any size, negative or not. Always exact. |
| `natural` | An Integer that is zero or more, any size. |
| `real` | May have a fractional part. Held approximately, and worked out in 64 bits. |

## Sized types

The rest are the sized types. Each states a size or a precision, and is
a narrower kind of one plain type.

| Sized type | Means |
|---|---|
| `i8`, `i16`, `i32`, `i64` | An Integer that fits in that many bits, with a sign. |
| `u8`, `u16`, `u32`, `u64` | A Natural that fits in that many bits. |
| `f32` | A Real kept in 32 bits, IEEE 754 single precision. |
| `f64` | A Real kept in 64 bits, IEEE 754 double precision. |

A plain type never fails for size or for sign, except that a Natural is
never below zero. A sized type is for a requirement that is about the
limit: a counter that must not pass 255, or an answer that must be the
same 32 bits in every implementation.

## One value, several types

A value belongs to every type whose values include it.

| Value | Types it belongs to |
|---|---|
| 200 | `u8`, `u16`, `u32`, `u64`, `natural`, `i16`, `i32`, `i64`, `integer`, `number` |
| -5 | `i8`, `i16`, `i32`, `i64`, `integer`, `number` |
| 10^30 | `natural`, `integer`, `number` |
| 1.5 | `f32`, `f64`, `real`, `number` |
| 0.1 | `f64`, `real`, `number`. The nearest `f32` is a slightly different number. |

## Integers and Reals are kept apart

An Integer is exact and a Real is not, so the two are kept apart. A Real
is never an Integer, even with nothing after the point: `1.5 * 2` is the
Real 3.0, not the Integer 3.

## Terms for a number

```spec
term Count:  natural
term Dozen:  integer, 0..12
term Level:  u8, 1..100
term Force:  f32, 0.0..100.0
term Pixels: real, -4096..4096
term Yards:  real, 0..200, within 0.01
```

The two ends of a range belong to the term. On a term for a Real they
may be written with or without a point.

A `Level` is a `u8`, so it is also a `natural`, an `integer` and a
`number`, and it is never above 100:

```spec
requirement next_level(level: Level) -> Level
  = min(level + 1, 100)

example next_level(1) = 2
example next_level(100) = 100
example next_level(0) is rejected
example next_level(101) is rejected
```

## The rest of the model

- [Written numbers and arithmetic](arithmetic.md): which type a written
  number takes, and where two types meet.
- [Division and rounding](division.md): `/`, the four division words and
  the four rounding words.
- [Moving between types](conversions.md): up and down the tree, to and
  from text, and the bits of an `f32` and an `f64`.
- [Tolerance](tolerance.md): how close a Real answer must be.

Why the model is this way is on
[Why numbers work this way](../../design/numbers.md).
