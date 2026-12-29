# Why numbers work this way

What Shall does with a number is on the [Numbers](../language/numbers/index.md)
pages. This page says why. The larger choices each have a
[decision record](decisions.md), and the words are in the
[glossary](glossary.md).

Every detail is pinned in
[`docs/reqs`](https://github.com/xentropic-dev/shall/tree/main/docs/reqs):
`numbers.req.md`, `conversions.req.md` and `tolerance.req.md`. Where a
page of this site and they differ, they are right.

## The aim

A requirement should read like the pseudocode in a textbook. An author
writes `number` and says nothing more, or says exactly as much about
size and precision as the requirement needs.

## The types

`int` and `bigint` are not types. A 64-bit Integer is an `i64`. An
Integer of any size is simply an `integer`.

There is no complex number and no exact fraction. Each has a place in
the tree, beside `real` and between `integer` and `real`, if a
requirement ever needs one.

## Integers are exact and Reals are not

A teacher would say every integer is a real number. Shall keeps the two
apart, because a machine holds them differently: an Integer exactly, at
any size, and a Real to a fixed number of significant figures.

So a Real is never an Integer, however whole its value. `1.5 * 2` is the
Real 3.0, not the Integer 3, because it came through arithmetic that
rounds.

## Division

`/` is written the way published pseudocode writes it. A midpoint is
`⌊(low + high) / 2⌋`, with the floor shown. A size known to divide
exactly is written bare, as `n / 2`, after saying that `n` is even. In
Shall the assumption is a term or a `where`, and `at(list, n / 2)` with
an odd `n` is an error in the spec that `shall hold` finds.

There is no `%` for what is left of a division, because the word says
which is meant: `mod` or `rem`.

## Rounding

`round` is the rounding taught in school: a half goes away from zero.
Python rounds a half to the even neighbour instead, so its `round(2.5)`
is 2.

## Tolerance

A plain `real` leaves its precision unstated, so it cannot be held to
exact bits. How close is close enough is part of the requirement, so the
spec has to state it and there is no default.

A term states an amount or a share of the right answer, one or the
other. Stating both, to match when either holds, can be added when a
requirement needs it.

A plain type is compared as a number, however the answer arrives: 3.0
matches the Integer 3. JSON cannot tell the two apart.

A spec that pins a precision on purpose keeps it. Its `f32` terms stay
`f32`, and its answers are matched bit for bit.

## Sending numbers to an implementation

Plain types look plain. A plain Real is matched by its tolerance, so it
does not need exact bits, and an adapter for a requirement written in
plain types needs no special handling. Every JSON reader holds an
Integer up to 2^53 exactly, so only a longer one is sent as digits in a
text. An `f32` and an `f64` are matched bit for bit, so they are sent as
bits. The forms are on
[Connecting an implementation](../connecting.md).
