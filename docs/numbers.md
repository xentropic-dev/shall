# Numbers

How Shall will name and work with numbers. This is the decided design. The
tool does not do it yet: today it has `int`, `f32`, `f64` and `big`, as the
README describes. The reasons for the larger choices are in `docs/adr`, and
the words are defined in `GLOSSARY.md`.

Every detail is pinned in `docs/reqs`: `numbers.req.md`,
`conversions.req.md` and `tolerance.req.md`. Where this page and they
differ, they are right.

The aim is that a requirement reads like the pseudocode in a textbook. An
author writes `number` and says nothing more, or says exactly as much about
size and precision as the requirement needs.

## The types

```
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

The four words from mathematics are the **plain types**. They say what kind
of number a value is and nothing about how a machine holds it.

| Plain type | Means |
|---|---|
| `number` | Any number: an integer or a real. |
| `integer` | No fractional part, any size, negative or not. Always exact. |
| `natural` | An integer that is zero or more, any size. |
| `real` | May have a fractional part. Held approximately. |

The rest are the **sized types**. Each states a size or a precision, and is a
narrower kind of one plain type.

| Sized type | Means |
|---|---|
| `i8`, `i16`, `i32`, `i64` | An integer that fits in that many bits. |
| `u8`, `u16`, `u32`, `u64` | A natural that fits in that many bits. |
| `f32` | A real kept in 32 bits, about 7 significant figures. |
| `f64` | A real kept in 64 bits, about 16 significant figures. |

`int` and `bigint` are not types. What `int` means today, a 64-bit integer,
is `i64`. An integer of any size is simply an `integer`.

There is no complex number and no exact fraction. Each has a place in the
tree, beside `real` and between `integer` and `real`, if a requirement ever
needs one.

### One value, several types

A value belongs to every type whose values include it.

| Value | Types it belongs to |
|---|---|
| `200` | `u8`, `u16`, `u32`, `u64`, `natural`, `i16`, `i32`, `i64`, `integer`, `number` |
| `-5` | `i8`, `i16`, `i32`, `i64`, `integer`, `number` |
| `10^30` | `natural`, `integer`, `number` |
| `1.5` | `f32`, `f64`, `real`, `number` |
| `0.1` | `f64`, `real`, `number`. The nearest `f32` is a slightly different number. |

### Integers are exact and reals are not

A teacher would say every integer is a real number. Shall keeps the two
apart, because a machine holds them differently: an integer exactly, at any
size, and a real to a fixed number of significant figures.

So a real is never an integer, however whole its value. `1.5 * 2` is the real
3.0, not the integer 3, because it came through arithmetic that rounds.

A `real` whose precision is not stated is worked out in 64 bits.

## Writing a number

How a number is written says which kind it is. `7` is an integer. `7.0` and
`1.5` are reals.

A written number takes on a sized type when it meets one. With `distance` an
`f32`, `distance <= 4` compares two `f32`s.

## Arithmetic

- **Integer with integer is exact.** `+`, `-` and `*` give an integer, and
  can never be too large.
- **Natural minus natural is an integer.** `3 - 5` is `-2`.
- **Integer with real gives a real.** The integer becomes a real by itself.
  If it is too large to be a real exactly, that is an error in the spec.
  Nothing loses precision without it being written.
- **In a sized type the answer must still fit.** In `u8`, `3 - 5` is an error
  in the spec, and so is `200 + 100`.
- **In `f32` and `f64` each operation is rounded on its own** to that type's
  precision.

When two different types meet, both move up the tree until they meet, and
the arithmetic is done there.

| Meeting | Done as |
|---|---|
| `i32 + i64` | `i64` |
| `f32 * f64` | `f64` |
| `i64 + u64` | plain integers |
| `f32 * count`, with `count` an integer | a real, in 64 bits |

To have the answer in a narrower type again, write it: `f32(speed * count)`.

## Division

`/` gives the true quotient.

- An integer divided by an integer is an **integer when it divides exactly**
  and a **real when it does not**. `6 / 2` is 3. `7 / 2` is 3.5.
- Division that rounds is written out: `floor(a / b)`.
- `div` and `mod` are the short words for it. They round down, so
  `-7 div 2` is `-4` and `-7 mod 2` is `1`.
- `quot` and `rem` round toward zero, so `-7 quot 2` is `-3` and
  `-7 rem 2` is `-1`. They are for a requirement that follows code written in
  C, Rust or Go.
- `/` means the same on sized integers: two `i64`s give an integer when it
  divides exactly and a real when it does not. `div`, `mod`, `quot` and `rem`
  stay in the sized type.
- A quotient that is not exact is the real nearest the true quotient, in one
  rounding.
- Dividing by zero is an error in the spec. There is no `%`: it is `mod` or
  `rem`, and `%` is only the percent sign of a tolerance.

This is how published pseudocode is written. A midpoint is
`⌊(low + high) / 2⌋`, with the floor shown. A size known to divide exactly is
written bare, as `n / 2`, after saying that `n` is even. In Shall the
assumption is a term or a `where`, and `at(list, n / 2)` with an odd `n` is
an error in the spec that `shall hold` finds.

## Rounding

`floor`, `ceil`, `trunc` and `round` each take a real and give an integer.

| Word | Gives | 2.5 | -2.5 |
|---|---|---|---|
| `floor` | the integer at or below | 2 | -3 |
| `ceil` | the integer at or above | 3 | -2 |
| `trunc` | the integer toward zero | 2 | -2 |
| `round` | the nearest integer, a half going away from zero | 3 | -3 |

`round` is the rounding taught in school. Python rounds a half to the even
neighbour instead, so its `round(2.5)` is 2.

## Moving between types

- **Up the tree happens by itself.** A `u8` may be used as a `natural`, an
  `integer` or a `number`. An `f32` may be used as an `f64` or a `real`.
- **Down among the plain types is checked by the value.** A `number` may be
  used where an integer is needed. If it turns out to be a real, that is an
  error in the spec, even a real as whole as 3.0.
- **An integer may be used where a real is needed**, as in `sqrt(2)`. It
  becomes the equal real, or is an error in the spec when there is none.
- **To a sized type is written**, with the type's name: `f32(x)`, `i64(n)`,
  `u8(n)`.

The same form turns a number into text and back: `text(n)`, `integer("12")`,
`real("1.5")`. `bits(x)` gives the bits of an `f32` or an `f64` as an
integer, and `f32_from_bits(n)` and `f64_from_bits(n)` go back.

A parameter that is a `number` is tried with integers and with reals. The
kind of the answer follows the values: for `x * 2`, 3 gives the integer 6 and
1.5 gives the real 3.0.

## How close is close enough

A sized type is compared exactly: an `f32` answer must be the same 32 bits.

A plain `real` leaves its precision unstated, so it cannot be held to exact
bits. It is compared to a **tolerance**, and the spec must state one. Until
it does, a real answer cannot be matched. There is no tolerance by default.

A tolerance belongs to a term, since it is a fact about the quantity:

```
term Pixels: real, -4096..4096
term Yards:  real, 0..200, within 0.01

requirement yards_between(dx: Pixels, dy: Pixels) -> Yards
  = sqrt(dx * dx + dy * dy) / 32
```

It is an amount, `within 0.01`, or a share of the right answer,
`within 0.1%`. A term states one or the other. Stating both, to match when
either holds, can be added when a requirement needs it.

What follows from a term having a tolerance:

- An implementation's answer matches when it is within it.
- A plain type is compared as a number, however the answer arrives: 3.0
  matches the integer 3. JSON cannot tell the two apart.
- A tolerance may be stated on a `number` term too, and applies when the
  answer is a real.
- A tolerance that is a share of the answer matches only exactly zero when
  the right answer is zero. A quantity that can be zero wants an amount.
- An example passes when the answer is within it. Nothing more is written:
  `example yards_between(96.0, 128.0) = 5.0`.

Two reals are compared for closeness with the same word:

```
property for all dx: Pixels, dy: Pixels:
  yards_between(dx, dy) within 0.01 of yards_between(-dx, -dy)
```

`==` and `!=` are refused whenever either side is a plain real, whether the
other is a real or an integer. `sqrt(x) * sqrt(x) == x` is false for most
`x`, and the checker says to write `within ... of` or to use a sized type.
`<`, `<=`, `>` and `>=` are allowed, between reals and between an integer
and a real, and are exact. `==` is allowed on integers and on sized types. On a `number` it is allowed,
and is an error in the spec when a side turns out to be a real.

Each real inside a list or a case is compared by the tolerance of its own
term. An answer that holds a real with no tolerance cannot be matched.

A tolerance only helps an answer that is a number. A requirement that answers
true or false from a comparison, such as `distance <= 4`, still turns exactly
at the boundary.

## Sending numbers to an implementation

Plain types look plain.

| Type | Sent as |
|---|---|
| An integer up to 2^53 either side of zero | a JSON number, `42` |
| A larger integer | its digits in a text |
| A plain real | a JSON number, `5.0` |
| `f32`, `f64` | the exact bits in hex, as today |

A plain real is matched by its tolerance, so it does not need exact bits,
and an adapter for a requirement written in plain types needs no special
handling. Every JSON reader holds an integer up to 2^53 exactly.

## Existing specs

A spec that pins a precision on purpose keeps it. Its `f32` terms stay
`f32`, and its answers are matched bit for bit as they are today. Only the
names change: `int` becomes `integer`, and the conversions take their new
form.

## Inputs made up for each type

- A `number`: an integer about half the time, a real the other half.
- An `integer` or a `natural` with no range: mostly small, with the ends of
  the sized types and a step either side of them, numbers around 2^53, and a
  few of many digits.
- A sized type: across its range, leaning on its ends.
- A `real`: as an `f64` is today.
