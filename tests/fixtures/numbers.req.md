# Numbers

A fixture for the tests: Integers of any size, sized types, Reals with a
tolerance, and the bits of an f32.

## Integers

A `Count` is an Integer, with no limit to its size, and a `Dozen` is
one from 0 to 12, and a `Few` is one from 1 to 12. `doubled` never fails
for size. `shared` rounds down, and `byte` gives an answer that fits
eight bits.

```spec
term Count: integer
term Dozen: integer, 0..12
term Few:   integer, 1..12
term Half:  u8, 0..127

requirement doubled(n: Count) -> Count
  = n + n

requirement dozens(a: Dozen, b: Dozen) -> natural
  = a * 12 + b

requirement shared(n: Count, among: Few) -> integer
  = n div among

requirement byte(a: Half, b: Half) -> u8
  = a + b

example doubled(9223372036854775807) = 18446744073709551614
example dozens(12, 11) = 155
example dozens(13, 0) is rejected
example shared(-7, 2) = -4
example byte(100, 27) = 127
example byte(127, 127) = 254
example byte(128, 0) is rejected

property for all n: Count:
  doubled(n) / 2 == n and doubled(n) mod 2 == 0
```

## Reals

A `Ratio` is an f64 and a `Share` is one from 0 to 1. `mean` adds two
f32s where there is room for the sum, and `f32` brings it back. A
`Length` is a Real that matches within a hundredth, and a `Side` is one
with no tolerance.

```spec
term Ratio: f64
term Share: f64, 0.0..1.0
term Length: real, 0..200, within 0.01
term Side:   real, 0..100

requirement mean(a: f32, b: f32) -> f32
  = f32((f64(a) + f64(b)) / 2)

requirement rest(s: Share) -> Share
  = 1 - s

requirement halved(r: Ratio) -> Ratio
  = r / 2

requirement diagonal(side: Side) -> Length
  = sqrt(2 * side * side)

example mean(1.0, 2.0) = 1.5
example rest(0.25) = 0.75
example rest(1.5) is rejected
example diagonal(1) = 1.41

property for all s: Share:
  rest(rest(s)) <= 1

property for all side: Side:
  diagonal(side) within 0.001 of side * 1.4142135
```

## Bits

`next_above` is the f32 one step above another, found by `bits` and
`f32_from_bits`.

```spec
term Force: f32, 0.0..100.0

requirement next_above(x: Force) -> f32
  = f32_from_bits(bits(x) + 1)

example next_above(1.0) = 1.0000001
example next_above(0.0) = 0.000000000000000000000000000000000000000000001

property for all x: Force:
  next_above(x) > x
```
