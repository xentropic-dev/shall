# The bits of an f32

An `f32` is 32 bits: a sign, eight bits of exponent and 23 of fraction.
Read as one number from 0 to 4294967295, those bits name the f32
exactly. Two functions go between the f32 and the number:

```
f32_from_bits(n)    the f32 whose 32 bits are the Integer n
bits(x)             the Integer whose 32 bits are the f32 x
```

They are for a spec that must say exactly which f32 is meant, without
trusting anything that reads a decimal: the f32 nearest to some exact
quantity, worked out in Integers, or the f32 next above another.

```
define next_above(x: f32) -> f32
  = f32_from_bits(bits(x) + 1)
```

The bits are a plain Integer. It is exact at any size, so arithmetic on
the bits never fails for size, and only making an f32 from the answer
can be a fault.

The word for the bits takes an f64 as well, and gives its 64 bits, and
`f64_from_bits` goes back. The conversions file says what those give.
This file says what each of the 32 bits of an f32 means.

This file gives a small spec that uses the two functions and a question
to put to it, and says what the answer is. Everything from the source
text to the answer is the tool's real code: the tokenizer, the parser,
the checker and the evaluator.

## A spec as a tree

Every spec here is one requirement, with its result type and its body
left open:

```
requirement f(n: integer, x: f32) -> RESULT
  = BODY
```

An `IntExpr` gives an Integer and a `FloatExpr` gives an f32. Each of the two
functions takes one and gives the other. `Packed` is a number written
out in the spec, given here by the three parts it will be read as.

```spec
term Bit:      integer, 0..1
term Field:    integer, 0..255
term Fraction: integer, 0..8388607

term IntExpr:
  | N
  | Packed(sign: Bit, exponent: Field, fraction: Fraction)
  | Bits(FloatExpr)
  | Next(IntExpr)

term FloatExpr:
  | X
  | Made(IntExpr)
  | Negated(FloatExpr)

term Body:
  | GiveNumber(IntExpr)
  | GiveFloat(FloatExpr)
```

The sign is the top bit, worth 2147483648. The exponent comes next, each
step of it worth 8388608. The fraction is the rest.

```spec
define packed(sign: Bit, exponent: Field, fraction: Fraction) -> integer
  = sign * 2147483648 + exponent * 8388608 + fraction
```

## The source text

`Next` adds one, in brackets. `Negated` puts a minus sign in front, in
brackets.

```spec
define int_text(e: IntExpr) -> text
  = match e
      | N               -> "n"
      | Packed(s, x, f) -> text(packed(s, x, f))
      | Bits(a)         -> "bits(" ++ float_text(a) ++ ")"
      | Next(a)         -> "(" ++ int_text(a) ++ " + 1)"

define float_text(e: FloatExpr) -> text
  = match e
      | X          -> "x"
      | Made(a)    -> "f32_from_bits(" ++ int_text(a) ++ ")"
      | Negated(a) -> "(-" ++ float_text(a) ++ ")"

requirement bits_source(body: Body) -> text
  = match body
      | GiveNumber(e) -> "requirement f(n: integer, x: f32) -> integer\n  = " ++ int_text(e) ++ "\n"
      | GiveFloat(e)  -> "requirement f(n: integer, x: f32) -> f32\n  = " ++ float_text(e) ++ "\n"
```

## Examples: bits_source

| body | result |
|---|---|
| GiveFloat(Made(N)) | "requirement f(n: integer, x: f32) -> f32\n  = f32_from_bits(n)\n" |
| GiveNumber(Bits(X)) | "requirement f(n: integer, x: f32) -> integer\n  = bits(x)\n" |
| GiveFloat(Made(Packed(0, 127, 0))) | "requirement f(n: integer, x: f32) -> f32\n  = f32_from_bits(1065353216)\n" |
| GiveFloat(Made(Packed(1, 128, 4194304))) | "requirement f(n: integer, x: f32) -> f32\n  = f32_from_bits(3225419776)\n" |
| GiveFloat(Made(Next(Bits(X)))) | "requirement f(n: integer, x: f32) -> f32\n  = f32_from_bits((bits(x) + 1))\n" |
| GiveNumber(Bits(Negated(Made(N)))) | "requirement f(n: integer, x: f32) -> integer\n  = bits((-f32_from_bits(n)))\n" |
| GiveNumber(Next(Next(N))) | "requirement f(n: integer, x: f32) -> integer\n  = ((n + 1) + 1)\n" |

## What the bits mean

The exponent field is a number from 0 to 255 and the fraction one from 0
to 8388607. What they stand for:

- Exponent 1 to 254: the size is 8388608 and the fraction, times two to
  the power of the exponent less 150. So exponent 127 with fraction 0 is
  8388608 times 2^-23, which is 1.
- Exponent 0: the size is the fraction times 2^-149. These are the
  numbers too small for the rule above, down to zero itself.
- Exponent 255: an infinity or not a number at all. No f32 in a spec is
  either, so making one is a fault.

The sign bit says the number is below zero. With everything else 0 it
gives the zero below zero, which is equal to zero and has different
bits.

An Integer below 0 or above 4294967295 is not 32 bits, and making an f32
from it is a fault, however far outside it is.

`Parts` is an f32 taken apart.

```spec
term Kept: integer, 0..254

term Held: Parts(negative: bool, exponent: Kept, fraction: Fraction)

term FloatFound: Is(Held) | NoFloat

term IntFound: Whole(integer) | NoNumber
```

The value of the parts is worked out with ordinary f32 arithmetic. Every
step of it is exact: an Integer below 2^24 is an f32, doubling and
halving a power of two is exact, and the one product at the end is an
f32 already, so nothing is rounded. Each number written out below meets
an f32 and so is one.

```spec
term Power: integer, -149..127

define power(k: Power) -> f32
  = if k == 0 then 1.0
    else if k > 0 then 2.0 * power(k - 1)
    else 0.5 * power(k + 1)

define worth(p: Held) -> f32
  = let size = if p.exponent == 0 then f32(p.fraction) * power(-149)
               else f32(8388608 + p.fraction) * power(p.exponent - 150) in
    if p.negative then -size else size
```

Going the other way, an f32 is taken apart with arithmetic as well. A
size of 2^-126 or more is halved or doubled until it lies from 1 up to
2, counting the steps, and what is left gives the fraction. A smaller
size is some number of steps of 2^-149.

Arithmetic does not tell the two zeros apart, since they are equal. The
text of a number does: it has a minus sign in front when the number is
below zero, the zero below zero included. So the sign bit is set exactly
when `below` holds.

```spec
term Scaled: Scale(exponent: integer, size: f32)

define scaled(size: f32, exponent: integer) -> Scaled
  where size > 0.0
  = if size >= 2.0 then scaled(size * 0.5, exponent + 1)
    else if size < 1.0 then scaled(size * 2.0, exponent - 1)
    else Scale(exponent, size)

term Single: f32, -340282350000000000000000000000000000000.0..340282350000000000000000000000000000000.0

define below(x: Single) -> bool
  = x < 0.0 or starts_with(text(x), "-")

define apart(x: Single) -> Held
  = let size = abs(x) in
    if size == 0.0 then Parts(below(x), 0, 0)
    else if size < power(-126) then Parts(below(x), 0, floor(size * power(100) * power(49)))
    else let s = scaled(size, 0) in
         Parts(below(x), s.exponent + 127, floor(s.size * 8388608.0) - 8388608)
```

The zero below zero is reached three ways: as the argument x, by
negating zero, and by its bits.

## The answer

```spec
define made(n: integer) -> FloatFound
  = if n < 0 or n > 4294967295 or n quot 8388608 rem 256 == 255 then NoFloat
    else Is(Parts(n >= 2147483648, n quot 8388608 rem 256, n rem 8388608))

define int_worth(e: IntExpr, n: Count, x: Single) -> IntFound
  = match e
      | N               -> Whole(n)
      | Packed(s, k, f) -> Whole(packed(s, k, f))
      | Bits(a)         -> (match float_worth(a, n, x)
                              | Is(p)   -> Whole(packed(if p.negative then 1 else 0, p.exponent, p.fraction))
                              | NoFloat -> NoNumber)
      | Next(a)         -> (match int_worth(a, n, x)
                              | Whole(v) -> Whole(v + 1)
                              | NoNumber -> NoNumber)

define float_worth(e: FloatExpr, n: Count, x: Single) -> FloatFound
  = match e
      | X          -> Is(apart(x))
      | Made(a)    -> (match int_worth(a, n, x)
                         | Whole(v) -> made(v)
                         | NoNumber -> NoFloat)
      | Negated(a) -> (match float_worth(a, n, x)
                         | Is(p)   -> Is(p with negative = not p.negative)
                         | NoFloat -> NoFloat)

term Count: integer, -1..4294967296

term Value: Number(integer) | Float(f32)

term Outcome: Fault | Gives(Value)

requirement bits_outcome(body: Body, n: Count, x: Single) -> Outcome
  = match body
      | GiveNumber(e) -> (match int_worth(e, n, x)
                            | Whole(v) -> Gives(Number(v))
                            | NoNumber -> Fault)
      | GiveFloat(e)  -> (match float_worth(e, n, x)
                            | Is(p)   -> Gives(Float(worth(p)))
                            | NoFloat -> Fault)
```

An f32 answer is compared bit for bit, so the two zeros are different
answers. An Integer answer is a plain Integer: `Next` of the last 32
bits is 4294967296 and no fault.

## Examples: bits_outcome

From the bits to the f32. 1065353216 is exponent 127 and fraction 0,
which is 1. One more in the fraction is the next f32 above 1. The
exponent one higher doubles it, and one lower halves it. The top bit
makes it negative.

| body | n | x | result |
|---|---|---|---|
| GiveFloat(Made(N)) | 1065353216 | 0.0 | Gives(Float(1.0)) |
| GiveFloat(Made(N)) | 1065353217 | 0.0 | Gives(Float(1.0000001)) |
| GiveFloat(Made(N)) | 1065353215 | 0.0 | Gives(Float(0.99999994)) |
| GiveFloat(Made(N)) | 1069547520 | 0.0 | Gives(Float(1.5)) |
| GiveFloat(Made(N)) | 1073741824 | 0.0 | Gives(Float(2.0)) |
| GiveFloat(Made(N)) | 1056964608 | 0.0 | Gives(Float(0.5)) |
| GiveFloat(Made(N)) | 3212836864 | 0.0 | Gives(Float(-1.0)) |
| GiveFloat(Made(N)) | 3221225472 | 0.0 | Gives(Float(-2.0)) |
| GiveFloat(Made(N)) | 1036831949 | 0.0 | Gives(Float(0.1)) |
| GiveFloat(Made(N)) | 1078530011 | 0.0 | Gives(Float(3.1415927)) |
| GiveFloat(Made(N)) | 1266679808 | 0.0 | Gives(Float(16777216.0)) |
| GiveFloat(Made(Packed(0, 127, 0))) | 0 | 0.0 | Gives(Float(1.0)) |
| GiveFloat(Made(Packed(1, 128, 2097152))) | 0 | 0.0 | Gives(Float(-2.5)) |

The ends. 0 is zero, and 1 is the smallest f32 above it, 2^-149. With
exponent 0 the numbers go up in steps of that size as far as 8388607;
8388608 is exponent 1, which is 2^-126, and the steps stay the same size
for a while. 2139095039 is the largest f32. The top bit alone is the
zero below zero.

| body | n | x | result |
|---|---|---|---|
| GiveFloat(Made(N)) | 0 | 1.0 | Gives(Float(0.0)) |
| GiveFloat(Made(N)) | 1 | 1.0 | Gives(Float(0.000000000000000000000000000000000000000000001)) |
| GiveFloat(Made(N)) | 2 | 1.0 | Gives(Float(0.000000000000000000000000000000000000000000003)) |
| GiveFloat(Made(N)) | 8388607 | 1.0 | Gives(Float(0.000000000000000000000000000000000000011754942)) |
| GiveFloat(Made(N)) | 8388608 | 1.0 | Gives(Float(0.000000000000000000000000000000000000011754944)) |
| GiveFloat(Made(N)) | 8388609 | 1.0 | Gives(Float(0.000000000000000000000000000000000000011754945)) |
| GiveFloat(Made(N)) | 2130706432 | 1.0 | Gives(Float(170141180000000000000000000000000000000.0)) |
| GiveFloat(Made(N)) | 2139095038 | 1.0 | Gives(Float(340282330000000000000000000000000000000.0)) |
| GiveFloat(Made(N)) | 2139095039 | 1.0 | Gives(Float(340282350000000000000000000000000000000.0)) |
| GiveFloat(Made(N)) | 2147483648 | 1.0 | Gives(Float(-0.0)) |
| GiveFloat(Made(N)) | 2147483649 | 1.0 | Gives(Float(-0.000000000000000000000000000000000000000000001)) |
| GiveFloat(Made(N)) | 4286578687 | 1.0 | Gives(Float(-340282350000000000000000000000000000000.0)) |

What is not an f32. Exponent 255 is an infinity when the fraction is 0
and not a number otherwise, with either sign. A number outside 32 bits
is nothing at all.

| body | n | x | result |
|---|---|---|---|
| GiveFloat(Made(N)) | 2139095040 | 1.0 | Fault |
| GiveFloat(Made(N)) | 2139095041 | 1.0 | Fault |
| GiveFloat(Made(N)) | 2143289344 | 1.0 | Fault |
| GiveFloat(Made(N)) | 2147483647 | 1.0 | Fault |
| GiveFloat(Made(N)) | 4286578688 | 1.0 | Fault |
| GiveFloat(Made(N)) | 4294967295 | 1.0 | Fault |
| GiveFloat(Made(N)) | 4294967296 | 1.0 | Fault |
| GiveFloat(Made(N)) | -1 | 1.0 | Fault |
| GiveFloat(Made(Packed(0, 255, 0))) | 0 | 1.0 | Fault |
| GiveFloat(Made(Packed(1, 255, 1))) | 0 | 1.0 | Fault |
| GiveFloat(Made(Packed(1, 254, 8388607))) | 0 | 1.0 | Gives(Float(-340282350000000000000000000000000000000.0)) |
| GiveNumber(Bits(Made(N))) | 2139095040 | 1.0 | Fault |
| GiveNumber(Next(Bits(Made(N)))) | -1 | 1.0 | Fault |

From the f32 to its bits.

| body | n | x | result |
|---|---|---|---|
| GiveNumber(Bits(X)) | 0 | 0.0 | Gives(Number(0)) |
| GiveNumber(Bits(X)) | 0 | -0.0 | Gives(Number(2147483648)) |
| GiveNumber(Bits(X)) | 0 | 1.0 | Gives(Number(1065353216)) |
| GiveNumber(Bits(X)) | 0 | -1.0 | Gives(Number(3212836864)) |
| GiveNumber(Bits(X)) | 0 | 1.5 | Gives(Number(1069547520)) |
| GiveNumber(Bits(X)) | 0 | 2.0 | Gives(Number(1073741824)) |
| GiveNumber(Bits(X)) | 0 | 0.5 | Gives(Number(1056964608)) |
| GiveNumber(Bits(X)) | 0 | -0.5 | Gives(Number(3204448256)) |
| GiveNumber(Bits(X)) | 0 | 0.1 | Gives(Number(1036831949)) |
| GiveNumber(Bits(X)) | 0 | 3.1415927 | Gives(Number(1078530011)) |
| GiveNumber(Bits(X)) | 0 | 16777216.0 | Gives(Number(1266679808)) |
| GiveNumber(Bits(X)) | 0 | 0.000000000000000000000000000000000000000000001 | Gives(Number(1)) |
| GiveNumber(Bits(X)) | 0 | 0.000000000000000000000000000000000000011754942 | Gives(Number(8388607)) |
| GiveNumber(Bits(X)) | 0 | 0.000000000000000000000000000000000000011754944 | Gives(Number(8388608)) |
| GiveNumber(Bits(X)) | 0 | 340282350000000000000000000000000000000.0 | Gives(Number(2139095039)) |
| GiveNumber(Bits(X)) | 0 | -0.000000000000000000000000000000000000000000001 | Gives(Number(2147483649)) |
| GiveNumber(Bits(X)) | 0 | -340282350000000000000000000000000000000.0 | Gives(Number(4286578687)) |

Negating changes the top bit and nothing else, for zero as well.

| body | n | x | result |
|---|---|---|---|
| GiveNumber(Bits(Negated(X))) | 0 | 1.0 | Gives(Number(3212836864)) |
| GiveNumber(Bits(Negated(X))) | 0 | -1.0 | Gives(Number(1065353216)) |
| GiveNumber(Bits(Negated(X))) | 0 | 0.0 | Gives(Number(2147483648)) |
| GiveNumber(Bits(Negated(X))) | 0 | -0.0 | Gives(Number(0)) |
| GiveNumber(Bits(Negated(Negated(X)))) | 0 | 0.0 | Gives(Number(0)) |
| GiveFloat(X) | 0 | -0.0 | Gives(Float(-0.0)) |
| GiveFloat(Negated(X)) | 0 | -0.0 | Gives(Float(0.0)) |
| GiveNumber(Bits(Negated(Made(N)))) | 2147483648 | 1.0 | Gives(Number(0)) |
| GiveFloat(Negated(Made(N))) | 0 | 1.0 | Gives(Float(-0.0)) |
| GiveFloat(Negated(Made(N))) | 2147483648 | 1.0 | Gives(Float(0.0)) |
| GiveNumber(Bits(Made(N))) | 2147483648 | 1.0 | Gives(Number(2147483648)) |

There and back, and one step on. The bits of an f32 above zero, plus
one, are the next f32 above it. After the largest there is none. For an
f32 below zero the next one is further from zero, and for the zero
below zero it is the first f32 below zero. The bits plus one are an
Integer like any other, so past the last 32 bits they go on counting,
and only making an f32 from them is a fault.

| body | n | x | result |
|---|---|---|---|
| GiveNumber(Bits(Made(N))) | 1078530011 | 1.0 | Gives(Number(1078530011)) |
| GiveFloat(Made(Bits(X))) | 0 | 3.1415927 | Gives(Float(3.1415927)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | 1.0 | Gives(Float(1.0000001)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | 0.0 | Gives(Float(0.000000000000000000000000000000000000000000001)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | 0.99999994 | Gives(Float(1.0)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | 0.000000000000000000000000000000000000011754942 | Gives(Float(0.000000000000000000000000000000000000011754944)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | 340282330000000000000000000000000000000.0 | Gives(Float(340282350000000000000000000000000000000.0)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | 340282350000000000000000000000000000000.0 | Fault |
| GiveFloat(Made(Next(Bits(X)))) | 0 | -1.0 | Gives(Float(-1.0000001)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | -0.0 | Gives(Float(-0.000000000000000000000000000000000000000000001)) |
| GiveFloat(Made(Next(Bits(X)))) | 0 | -340282350000000000000000000000000000000.0 | Fault |
| GiveNumber(Next(Bits(X))) | 0 | -340282350000000000000000000000000000000.0 | Gives(Number(4286578688)) |
| GiveNumber(Next(N)) | 4294967295 | 1.0 | Gives(Number(4294967296)) |
| GiveNumber(Next(Bits(Made(N)))) | 4286578687 | 1.0 | Gives(Number(4286578688)) |
| GiveFloat(Made(Next(Next(Bits(X))))) | 0 | 1.0 | Gives(Float(1.0000002)) |
| GiveNumber(Next(Next(N))) | 4294967296 | 1.0 | Gives(Number(4294967298)) |

## What always holds

An f32 taken to its bits and back is the f32 it was, the zero below
zero included.

```spec
property for all x: Single:
  bits_outcome(GiveFloat(Made(Bits(X))), 0, x) == Gives(Float(x))
```

Bits made into an f32 and back are the bits they were, whenever they are
an f32 at all.

```spec
property for all sign: Bit, exponent: Kept, fraction: Fraction:
  bits_outcome(GiveNumber(Bits(Made(Packed(sign, exponent, fraction)))), 0, 0.0)
  == Gives(Number(packed(sign, exponent, fraction)))

property for all sign: Bit, fraction: Fraction:
  bits_outcome(GiveFloat(Made(Packed(sign, 255, fraction))), 0, 0.0) == Fault
```

The bits of f32s whose sign bit is not set are in the order of the
f32s. So one more in the bits is a larger f32, until the largest.

```spec
define steps_up(x: Single) -> bool
  where not below(x)
  = match bits_outcome(GiveFloat(Made(Next(Bits(X)))), 0, x)
      | Gives(Float(y)) -> y > x
      | else            -> x == 340282350000000000000000000000000000000.0

property for all x: Single:
  below(x) or steps_up(x)
```

With the sign bit set, one more in the bits is an f32 further below
zero, until the one furthest below.

```spec
define steps_down(x: Single) -> bool
  where below(x)
  = match bits_outcome(GiveFloat(Made(Next(Bits(X)))), 0, x)
      | Gives(Float(y)) -> y < x
      | else            -> x == -340282350000000000000000000000000000000.0

property for all x: Single:
  not below(x) or steps_down(x)
```

The bits are never below zero and never past 4294967295, and the sign
bit is the top one.

```spec
define in_32_bits(o: Outcome, top: bool) -> bool
  = match o
      | Gives(Number(v)) -> if top then 2147483648 <= v and v <= 4294967295
                            else 0 <= v and v <= 2147483647
      | else             -> false

property for all x: Single:
  in_32_bits(bits_outcome(GiveNumber(Bits(X)), 0, x), below(x))
```

Negating an f32 adds or takes away the top bit.

```spec
define top_bit_apart(a: Outcome, b: Outcome) -> bool
  = match a
      | Gives(Number(v)) -> b == Gives(Number(v + 2147483648)) or b == Gives(Number(v - 2147483648))
      | else             -> false

property for all x: Single:
  top_bit_apart(bits_outcome(GiveNumber(Bits(X)), 0, x), bits_outcome(GiveNumber(Bits(Negated(X))), 0, x))
```

## What the checker accepts

Each `Trial` is a spec of one or two lines, which `bits_trial` spells
out, and `bits_accepted` says whether the checker accepts it. The tool
is given those lines as a whole spec and asked only whether it is one.

The rules:

- The function from bits takes one Integer and gives an f32. The Integer
  may be a number written out, of any length, a name, a term, or any
  other expression that gives one. It may be of any type for an Integer,
  plain or sized. A Number is taken too, and checked by its value. So an
  Integer that is not 32 bits is accepted here, and is a fault when it
  is asked for.
- The function to bits takes one f32, or one f64, and gives a plain
  Integer. That may be used as a Natural, checked by its value. To have
  it in a sized type, the name of the type is written.
- Only a sized type for a Real has bits. A plain Real has no stated
  precision, so the checker refuses it, and with it a Real written out
  that has met no sized type, and arithmetic that mixes an f32 with an
  Integer. A written Real beside an f32 is an f32, and an f32 with an
  f64 is an f64, so those have bits. An Integer and a Number have none.
- Neither function takes anything else. A text is not bits and has none,
  and an f32 is not the bits of one.
- An f32 is not used where an Integer is needed, nor the bits where an
  f32 is.
- Both names are taken, like those of every built-in function. A spec
  may not define its own. The older name bits_of is not built in: a
  spec that uses it is refused like any unknown name, and a spec may
  define its own.

```spec
term Trial:
  | FromBits
  | ToBits
  | ThereAndBack
  | BackAndThere
  | FromWritten
  | FromLong
  | OfWrittenSingle
  | FromTerm
  | OfTerm
  | NextAbove
  | FromNatural
  | FromSized
  | FromSigned
  | FromNumber
  | OfDouble
  | OfWidened
  | OfProduct
  | OfBoth
  | BitsAsNatural
  | BitsWrittenAsSized
  | OwnBitsOf
  | FromSingle
  | FromDouble
  | FromReal
  | FromWrittenReal
  | FromText
  | FromBool
  | FromTwo
  | FromNone
  | OfInteger
  | OfSized
  | OfWrittenInteger
  | OfWrittenReal
  | OfReal
  | OfNumber
  | OfMixed
  | OfText
  | OfTwo
  | OfNone
  | BitsAsSingle
  | BitsAsSized
  | SingleAsBits
  | OldName
  | FromTaken
  | BitsTaken

requirement bits_trial(trial: Trial) -> text
  = match trial
      | FromBits           -> "define h(n: integer) -> f32 = f32_from_bits(n)\n"
      | ToBits             -> "define h(x: f32) -> integer = bits(x)\n"
      | ThereAndBack       -> "define h(x: f32) -> f32 = f32_from_bits(bits(x))\n"
      | BackAndThere       -> "define h(n: integer) -> integer = bits(f32_from_bits(n))\n"
      | FromWritten        -> "define h() -> f32 = f32_from_bits(1065353216) + 1.0\n"
      | FromLong           -> "define h() -> f32 = f32_from_bits(99999999999999999999)\n"
      | OfWrittenSingle    -> "define h() -> integer = bits(f32(1.5)) + 1\n"
      | FromTerm           -> "term Pattern: integer, 0..2139095039\ndefine h(p: Pattern) -> f32 = f32_from_bits(p)\n"
      | OfTerm             -> "term Force: f32, 0.0..9.0\ndefine h(x: Force) -> integer = bits(x)\n"
      | NextAbove          -> "define h(x: f32) -> f32 = f32_from_bits(bits(x) + 1)\n"
      | FromNatural        -> "define h(n: natural) -> f32 = f32_from_bits(n)\n"
      | FromSized          -> "define h(n: u32) -> f32 = f32_from_bits(n)\n"
      | FromSigned         -> "define h(n: i64) -> f32 = f32_from_bits(n)\n"
      | FromNumber         -> "define h(n: number) -> f32 = f32_from_bits(n)\n"
      | OfDouble           -> "define h(d: f64) -> integer = bits(d)\n"
      | OfWidened          -> "define h(x: f32) -> integer = bits(f64(x))\n"
      | OfProduct          -> "define h(x: f32) -> integer = bits(x * 1.5)\n"
      | OfBoth             -> "define h(x: f32, d: f64) -> integer = bits(x + d)\n"
      | BitsAsNatural      -> "define h(x: f32) -> natural = bits(x)\n"
      | BitsWrittenAsSized -> "define h(x: f32) -> u32 = u32(bits(x))\n"
      | OwnBitsOf          -> "define bits_of(x: f32) -> integer = bits(x)\n"
      | FromSingle         -> "define h(x: f32) -> f32 = f32_from_bits(x)\n"
      | FromDouble         -> "define h(d: f64) -> f32 = f32_from_bits(d)\n"
      | FromReal           -> "define h(x: real) -> f32 = f32_from_bits(x)\n"
      | FromWrittenReal    -> "define h() -> f32 = f32_from_bits(1.0)\n"
      | FromText           -> "define h(t: text) -> f32 = f32_from_bits(t)\n"
      | FromBool           -> "define h(c: bool) -> f32 = f32_from_bits(c)\n"
      | FromTwo            -> "define h(n: integer) -> f32 = f32_from_bits(n, n)\n"
      | FromNone           -> "define h() -> f32 = f32_from_bits()\n"
      | OfInteger          -> "define h(n: integer) -> integer = bits(n)\n"
      | OfSized            -> "define h(n: u32) -> integer = bits(n)\n"
      | OfWrittenInteger   -> "define h() -> integer = bits(1)\n"
      | OfWrittenReal      -> "define h() -> integer = bits(1.5) + 1\n"
      | OfReal             -> "define h(x: real) -> integer = bits(x)\n"
      | OfNumber           -> "define h(x: number) -> integer = bits(x)\n"
      | OfMixed            -> "define h(x: f32, n: integer) -> integer = bits(x * n)\n"
      | OfText             -> "define h(t: text) -> integer = bits(t)\n"
      | OfTwo              -> "define h(x: f32) -> integer = bits(x, x)\n"
      | OfNone             -> "define h() -> integer = bits()\n"
      | BitsAsSingle       -> "define h(x: f32) -> f32 = bits(x)\n"
      | BitsAsSized        -> "define h(x: f32) -> u32 = bits(x)\n"
      | SingleAsBits       -> "define h(n: integer) -> integer = f32_from_bits(n)\n"
      | OldName            -> "define h(x: f32) -> integer = bits_of(x)\n"
      | FromTaken          -> "define f32_from_bits(n: integer) -> integer = n\n"
      | BitsTaken          -> "define bits(x: f32) -> integer = 0\n"

requirement bits_accepted(trial: Trial) -> bool
  = match trial
      | FromBits | ToBits | ThereAndBack | BackAndThere -> true
      | FromWritten | FromLong | OfWrittenSingle -> true
      | FromTerm | OfTerm | NextAbove -> true
      | FromNatural | FromSized | FromSigned | FromNumber -> true
      | OfDouble | OfWidened | OfProduct | OfBoth -> true
      | BitsAsNatural | BitsWrittenAsSized | OwnBitsOf -> true
      | else -> false
```

## Examples: bits_accepted

| trial | result |
|---|---|
| FromBits | true |
| ToBits | true |
| ThereAndBack | true |
| FromWritten | true |
| FromLong | true |
| OfWrittenSingle | true |
| NextAbove | true |
| FromSized | true |
| FromNumber | true |
| OfDouble | true |
| OfProduct | true |
| BitsAsNatural | true |
| BitsWrittenAsSized | true |
| OwnBitsOf | true |
| FromSingle | false |
| FromReal | false |
| FromWrittenReal | false |
| OfInteger | false |
| OfWrittenInteger | false |
| OfWrittenReal | false |
| OfReal | false |
| OfMixed | false |
| OfText | false |
| BitsAsSingle | false |
| BitsAsSized | false |
| SingleAsBits | false |
| OldName | false |
| FromTaken | false |
| BitsTaken | false |

## Not checked

- An Integer far outside 32 bits. Here n goes one step past each end.
  The conversions file hands over Integers of any size.
- The smallest f32s as an argument, except in the examples. Generated
  f32s are spread over the whole range, so few are small. Every exponent
  is reached the other way, from the bits.
- The bits of an f64, and the f64 for some bits. The conversions file
  says what they are.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] What are the two functions called? As written at the top of this file. The one that gives an f32 is named for what it gives and what it takes. The other is the one short word, since the type of its argument says how many bits are meant.
- [x] What is the number? The 32 bits read as one Integer, sign bit highest, from 0 to 4294967295. It is never below zero, and it is a plain Integer, so no arithmetic on it can go wrong by its sign or its size.
- [x] What of an Integer that is not 32 bits? A fault, like any other argument a function cannot answer. The checker does not look at the size of an Integer, so it is never refused.
- [x] What of bits that are an infinity or not a number? A fault. Such a value cannot exist in a spec, so there is nothing to give.
- [x] Do the two zeros have different bits? Yes: 0 and 2147483648. They are still equal when compared as f32s.
- [x] Can a spec tell the two zeros apart without their bits? Yes, by their text. The text of the zero below zero has a minus sign in front.
- [x] Has a Real written out bits? Not until it has a precision. Standing alone it is a plain Real, and the checker refuses. Handed to the name of the 32-bit type, or beside an f32, it is an f32 and has 32 bits.
- [x] Is there the same for an f64? Yes. The same word gives its 64 bits, and a second function makes an f64 from them. The conversions file pins both.
- [x] How can a spec without these functions say what they give? With arithmetic. The f32 for some bits is an Integer below 2^24 times a power of two, and each step of working that out in f32 is exact. The bits of an f32 are found by halving and doubling it.
