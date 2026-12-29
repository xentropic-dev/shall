# Plain types from mathematics, sized types when precision matters

Shall is meant to read like the pseudocode in a textbook, for a
mathematician or an engineer. Its first numeric types, `int`, `f32`, `f64`
and `big`, never mixed and each conversion written out, read like code. We
decided that the everyday types are four words from mathematics, `number`,
`integer`, `natural` and `real`, which say nothing about how a machine holds
a value, and that size and precision are stated only where a requirement
needs them, with Zig's names: `i8` to `i64`, `u8` to `u64`, `f32`, `f64`. An
integer is of any size and exact, as in Python.

## Considered Options

- **One `number` that is a 64-bit float, as in TypeScript.** Dropped:
  integers past 2^53 go wrong without a word, and a position in a list could
  be 2.5.
- **One `number` that is exact, as fractions.** Dropped: it ends at the
  first square root, and no implementation computes that way.
- **`int` for the 64-bit integer and `bigint` beside it.** We built this and
  dropped it before release: two integer types to learn, where the reader
  only needs "an integer".
- **`whole` for the integer of any size.** Dropped: to a teacher a whole
  number is 0, 1, 2 and so on, with no negatives.

## Consequences

`int` stops being a type; what it meant is `i64`. Overflow is no longer
something an author meets unless they chose a sized type.
