# Tolerance

## How close is close enough

A sized type is compared exactly: an `f32` answer must be the same 32
bits. An Integer must be the same Integer.

A plain `real` leaves its precision unstated, so it cannot be held to
exact bits. It is compared to a tolerance, and the spec must state one.
Until it does, a Real answer cannot be matched, and `shall match` says
so. There is no tolerance by default.

A tolerance belongs to a term, since it is a fact about the quantity:

```spec
term Pixels: real, -4096..4096
term Yards:  real, 0..200, within 0.01
term Share:  real, within 0.1%

requirement yards_between(dx: Pixels, dy: Pixels) -> Yards
  = sqrt(dx * dx + dy * dy) / 32

example yards_between(96.0, 128.0) = 5.0
```

It is an amount, `within 0.01`, or a share of the right answer,
`within 0.1%`. A term states one or the other, last, after the range
when there is one. The amount is one number written out, above zero.
Only a term for a `real` or a `number` may state one.

- An implementation's answer matches when it is no further from the
  right answer than the tolerance. An answer exactly that far away
  matches.
- An example passes the same way, and nothing more is written.
- A plain type is compared as a number, however the answer arrives: 3.0
  matches the Integer 3.
- A tolerance on a `number` term applies when the answer is a Real.
- A share of the answer matches only exactly zero when the right answer
  is zero. A quantity that can be zero wants an amount.
- Each Real inside a list or a case is compared by the tolerance of its
  own term.

An example for a Real with no tolerance cannot pass, and `shall hold`
says what to do:

```text
  ✗ line 13: double(x=1.5): the example cannot pass: `number` is a Real with no tolerance, so no answer can be matched to it; state one on a term, as in `term Close: number, within 0.01`
```

## Comparing two numbers for closeness

Two numbers are compared for closeness with the same word:

```spec
property for all dx: Pixels, dy: Pixels:
  yards_between(dx, dy) within 0.01 of yards_between(-dx, -dy)
```

`a within 0.01 of b` holds when the two are no further apart than the
amount, and `a within 5% of b` when they are no further apart than that
share of the size of the second. Nothing is rounded in working it out. It binds
as the other comparisons do.

## Which comparisons a Real allows

`==` and `!=` are refused whenever either side is a plain `real`,
whether the other is a Real or an Integer: `sqrt(x) * sqrt(x) == x` is
false for most numbers. Write `within ... of`, or use a sized type. `<`,
`<=`, `>` and `>=` are allowed between any two numbers and are exact.
`==` is allowed on Integers and on sized types. On a `number` it is
allowed, and is an error in the spec when a side turns out to be a Real.

The checker says so:

```text
`==` is not asked of a real, which is held approximately; say how close with `a within 0.01 of b`, or compare sized types such as f64
```

## A tolerance does not move a boundary

A tolerance only helps an answer that is a number. A requirement that
answers true or false from a comparison, such as `distance <= 4`, still
turns exactly at the boundary.

```spec
requirement in_reach(distance: Yards) -> bool
  = distance <= 4

example in_reach(4.0) = true
example in_reach(4.01) = false
```
