# A plain real matches within a stated tolerance, a sized type exactly

Shall compares an implementation's answer with the answer the spec gives.
For numbers with a fraction that used to mean the same bits, which is right
when a requirement pins `f32` or `f64` and wrong when it says only `real`:
an implementation that worked in another precision, or in another order, has
broken nothing the author wrote. We decided that a plain `real` is matched
within a tolerance, that a sized type is matched bit for bit, and that the
tolerance has to be stated, on the term, with no default.

## Considered Options

- **`real` as another name for `f64`, matched exactly.** Dropped: "precision
  not stated" would not be true, and the two names would differ only in
  tone.
- **A default tolerance.** Dropped: any default is a number nobody chose,
  and how close is close enough is part of the requirement.
- **An `approximately` comparison that borrows the term's tolerance.**
  Dropped for now: the term's tolerance says how far an implementation may
  be, which is a different amount from the rounding a property can accept.
  `a within 0.01 of b` says it with the amount in view.

## Consequences

`==` between two plain reals is refused. A requirement that answers true or
false still turns exactly at its boundary, whatever the tolerance.
