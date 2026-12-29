# Division gives the true quotient, and an exact one is an integer

`/` on two integers used to round toward zero, as in C. We decided that `/`
always gives the true quotient: an integer when it divides exactly, a real
when it does not. So `6 / 2` is 3, `7 / 2` is 3.5, and `n / 2` may be used
as a position in a list when `n` is even. Division that rounds is written
`floor(a / b)`, or `div` and `mod`, which round down; `quot` and `rem` round
toward zero for a requirement that follows C, Rust or Go.

We looked at how published pseudocode does it before deciding. A quotient
that may not be whole is written with the floor shown, as in the merge sort
of Cormen and others, `q = ⌊(p + r)/2⌋`. A quotient known to be whole is
written bare, after the assumption is stated: Strassen's `n/2 × n/2` after
"n is an exact power of 2", and the FFT's loop to `(N/2) − 1`. TLA+ defines
`6/2` as the integer 3. Rounding down is what Knuth, TLA+, Haskell's `div`
and Python do; Leijen's survey of the definitions calls rounding toward zero
the weakest of them.

## Considered Options

- **Python's rule: a quotient is never an integer.** Dropped: every index
  from an exact division would need a conversion, and nothing we read in
  published pseudocode does that.
- **`/` on integers rounds, as in C, Dafny and Lean.** Dropped: a
  mathematician reads `7 / 2` as 3.5. The one paper we found that wrote
  flooring as a bare `/` had to state the convention and invent a second
  notation for true division.

## Consequences

Whether `a / b` is an integer is known only once it is worked out, so a
`number` may be used where an integer is needed and is checked by its value.
