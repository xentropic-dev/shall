# Generated inputs

`shall hold` and `shall match` invent the inputs they try. When every
parameter has few enough values, they try every valid input instead, and
say so. [Limits](../limits.md) says when that is.

## Text

When generating text for a term with allowed characters, `shall` leans
toward the first one listed. With `of ".#"` most grids are mostly open
floor; with `of "#."` most would be mostly wall.

## Numbers

Generated numbers lean toward where implementations go wrong:

- An Integer or a Natural without a range: mostly small numbers, with
  zero, one and minus one often among them; some at the two ends of each
  sized type and a step past them; some around 2^53, the last Integer
  that 64 bits of precision count without a gap; and a few of many
  digits. A Natural is never below zero.
- With a range: its two ends and the numbers next to them often, zero
  when it is inside, and the rest spread over the range.
- A sized type for an Integer: its two ends and the numbers next to
  them, zero, one and minus one, and the rest spread over the type.
- A Real: Reals with nothing after the point, those and a half, the two ends of the range when
  there is one, numbers spread between, and some the next Real above or
  below one of those. Without a range, a few very large and very small
  ones. Never an infinity and never not a number.
- An `f32` or an `f64`: the same at its own precision, with the largest
  and the smallest it holds among them, and both zeros.
- A `number`: an Integer about half the time and a Real the other half.

## Inputs that must be refused

`shall match` also sends values that break a term, to see that they are
refused: a number just outside its range, or outside its sized type.
