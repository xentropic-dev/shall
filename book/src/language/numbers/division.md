# Division and rounding

## Division

`/` gives the true quotient.

- An Integer divided by an Integer is an Integer when it divides exactly
  and a Real when it does not. `6 / 2` is 3 and `7 / 2` is 3.5. Its type
  is `number`, whatever Integer types the two sides had.
- A quotient that is not exact is the Real nearest to the true quotient,
  in one rounding.
- With a Real on either side the answer is a Real: `6.0 / 2` is 3.0.
- Division that rounds is written out: `floor(a / b)`.
- `div` and `mod` are the short words for it. They round down, so
  `-7 div 2` is -4 and `-7 mod 2` is 1. What is left has the sign of the
  right side.
- `quot` and `rem` round toward zero, so `-7 quot 2` is -3 and
  `-7 rem 2` is -1. What is left has the sign of the left side. They are
  for a requirement that follows code written in C, Rust or Go.
- The four words take Integers only, bind like `*`, and give the type
  where their two sides meet.
- Dividing by zero is an error in the spec, whichever way it is written.
- There is no `%` operator. `%` is only the per cent sign of a tolerance.

```spec
term Divisor: integer, 1..1000

define floored(a: integer, b: Divisor) -> integer
  = a div b

define left_floored(a: integer, b: Divisor) -> integer
  = a mod b

define toward_zero(a: integer, b: Divisor) -> integer
  = a quot b

define left_toward_zero(a: integer, b: Divisor) -> integer
  = a rem b

example floored(-7, 2) = -4
example left_floored(-7, 2) = 1
example toward_zero(-7, 2) = -3
example left_toward_zero(-7, 2) = -1

property for all a: integer, b: Divisor:
  (a div b) * b + a mod b == a

property for all a: integer, b: Divisor:
  (a quot b) * b + a rem b == a

property for all a: integer, b: Divisor:
  0 <= a mod b and a mod b < b
```

`div`, `mod`, `quot` and `rem` are exact for Integers of any size.
`floor(a / b)` goes by way of the nearest Real when the division is not
exact, so for Integers too long for a Real to hold exactly it can differ
from `a div b`. With -8370664697759223737 and -7, `floor(a / b)` gives
1195809242537031936 and `a div b` gives 1195809242537031962.

## A quotient known to be exact

This is how published pseudocode is written. A midpoint is
`floor((low + high) / 2)`, with the floor shown. A size known to divide
exactly is written bare, as `n / 2`. If `n` turns out odd where an
Integer is needed, that is an error in the spec, and `shall hold` finds
it.

```spec
term Position: integer, 0..1000000

define midpoint(low: Position, high: Position) -> integer
  = floor((low + high) / 2)

define half(n: integer) -> integer
  where n mod 2 == 0
  = n / 2

example midpoint(1, 4) = 2
example half(6) = 3
```

Take the `where` away from `half` and `shall hold` finds an odd number:

```text
  ✗ half(n=65533): 32766.5 is a Real, where an Integer is needed; say which with floor, ceil, trunc or round (line 3)
```

## Rounding

`floor`, `ceil`, `trunc` and `round` take any number and give an
Integer, of whatever size it takes. Of an Integer each gives that
Integer.

| Word | Gives | 2.5 | -2.5 |
|---|---|---|---|
| `floor` | the Integer at or below | 2 | -3 |
| `ceil` | the Integer at or above | 3 | -2 |
| `trunc` | the Integer toward zero | 2 | -2 |
| `round` | the nearest Integer, a half going away from zero | 3 | -3 |

```spec
define floor_of(x: number) -> integer = floor(x)
define ceil_of(x: number)  -> integer = ceil(x)
define trunc_of(x: number) -> integer = trunc(x)
define round_of(x: number) -> integer = round(x)

example floor_of(2.5) = 2
example floor_of(-2.5) = -3
example ceil_of(2.5) = 3
example ceil_of(-2.5) = -2
example trunc_of(2.5) = 2
example trunc_of(-2.5) = -2
example round_of(2.5) = 3
example round_of(-2.5) = -3
example round_of(7) = 7
```
