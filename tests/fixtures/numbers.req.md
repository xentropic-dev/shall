# Numbers

A fixture for the tests: whole numbers of any size, doubles and the bits
of an f32.

## Whole numbers

A `Count` is a big, a whole number with no limit, and a `Dozen` is one
from 0 to 12. `doubled` never overflows, and `to_big` makes a big from an
int.

```spec
term Count: big
term Dozen: big, 0..12

requirement doubled(n: Count) -> Count
  = n + n

requirement dozens(a: Dozen, b: Dozen) -> big
  = a * to_big(12) + b

example doubled(big_of("9223372036854775807")) = big_of("18446744073709551614")
example dozens(to_big(12), to_big(11)) = to_big(155)
example dozens(to_big(13), to_big(0)) is rejected

property for all n: Count:
  doubled(n) / to_big(2) == n and doubled(n) % to_big(2) == to_big(0)
```

## Doubles

A `Ratio` is an f64 and a `Share` is one from 0 to 1. `mean` adds two
f32s where there is room for the sum, and `to_f32` brings it back.

```spec
term Ratio: f64
term Share: f64, 0.0..1.0

requirement mean(a: f32, b: f32) -> f32
  = to_f32((to_f64(a) + to_f64(b)) / to_f64(2))

requirement rest(s: Share) -> Share
  = to_f64(1) - s

requirement halved(r: Ratio) -> Ratio
  = r / to_f64(2)

example mean(1.0, 2.0) = 1.5
example rest(to_f64(0.25)) = to_f64(0.75)
example rest(to_f64(1.5)) is rejected

property for all s: Share:
  rest(rest(s)) <= to_f64(1)
```

## Bits

`next_above` is the f32 one step above another, found by `bits_of` and
`f32_from_bits`.

```spec
term Force: f32, 0.0..100.0

requirement next_above(x: Force) -> f32
  = f32_from_bits(bits_of(x) + 1)

example next_above(1.0) = 1.0000001
example next_above(0.0) = 0.000000000000000000000000000000000000000000001

property for all x: Force:
  next_above(x) > x
```
