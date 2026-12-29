# Numbers, text and bits

A number is turned into text, and read back from text, with the name of
the type wanted. The same form that takes a number to a sized type does
both:

```
text(n)              an Integer in digits, or a Real in the fewest digits that read back as it
integer("12")        the Integer written in a text
real("1.5")          the Real nearest to what a text says
f32("1.5")           the same at a stated precision, in one step from the digits
f64("1.5")
bits(x)              the bits of an f32 or an f64, as an Integer
f32_from_bits(n)     the f32 whose 32 bits are an Integer
f64_from_bits(n)     the f64 whose 64 bits are an Integer
```

These take the place of the older functions, which are gone:

| Before | Now |
|---|---|
| `to_text(n)` | The type's name for text, over the number. |
| `big_of(t)` | The type's name for an Integer, over the text. A minus sign in front is now read. |
| `to_big(i)` | Nothing. A sized type for an Integer is used as an Integer by itself. |
| `to_int(n)` | The name of the 64-bit type with a sign, over the number. |
| `fits_int(n)` | A comparison with the two ends of that type. |
| `to_f64(x)` | The name of the 64-bit type for a Real, over the number. From 32 bits it is not needed. |
| `to_f32(d)` | The name of the 32-bit type for a Real, over the number. |
| `f32_of(t)` | The same name, over the text. |
| `fits_f32(d)` | A comparison: the size of the number is below 340282356779733661637539395458142568448. |
| `bits_of(x)` | The shorter word, which takes 64 bits as well as 32. |

`f32_from_bits` keeps its name, and there is one for 64 bits beside it.

No function asks whether a number fits a sized type, because a
comparison can. The number above is two to the power 128 less two to the
power 103. It is halfway from the largest number of 32 bits to the one
that would follow it, and a Real is equal to it. A number has a nearest
number of 32 bits exactly when its size is below that, and comparing an
Integer or a Real with it is exact.

This file gives a small spec that uses these and a question to put to
it, and says what the answer is. Everything from the source text to the
answer is the tool's real code: the tokenizer, the parser, the checker
and the evaluator.

## A spec as a tree

Every spec here is one requirement of an Integer, a number of each
precision and a text, with its result type and its body left open:

```
requirement f(n: integer, x: f32, d: f64, t: text) -> RESULT
  = BODY
```

An `IntExpr` gives an Integer, a `SingleExpr` a number of 32 bits and a
`DoubleExpr` one of 64.

```spec
term IntExpr:
  | N
  | SingleBits(SingleExpr)
  | DoubleBits(DoubleExpr)

term SingleExpr:
  | X
  | SingleFrom(IntExpr)
  | Narrowed(DoubleExpr)

term DoubleExpr:
  | D
  | DoubleFrom(IntExpr)
  | Widened(SingleExpr)
```

`SingleBits` and `DoubleBits` ask for the bits. `SingleFrom` and
`DoubleFrom` make a number from bits. `Narrowed` and `Widened` hand a
number to the name of the other precision.

A `Sample` is a Real written out, or a short sum, whose text is asked
for. There are a fixed few, because today's Shall has no way to work out
the fewest digits of a Real in general.

```spec
term Sample:
  | OneAndHalf
  | Tenth
  | Five
  | TrailingZero
  | LongTenth
  | TenthAndFifth
  | Third
  | BelowZero
  | ZeroBelowZero
  | VeryLarge
  | VerySmall
  | NarrowTenth
  | NarrowTenthWidened
  | NarrowThird
  | ExactQuotient
  | InexactQuotient
  | WholeReal

term Body:
  | WriteInteger
  | WriteSample(Sample)
  | ReadInteger
  | ReadReal
  | ReadSingle
  | ReadDouble
  | WriteAndRead
  | MidwayAtOnce
  | MidwayInTwo
  | GiveInteger(IntExpr)
  | GiveSingle(SingleExpr)
  | GiveDouble(DoubleExpr)
```

`WriteInteger` asks for n as text. `ReadInteger`, `ReadReal`,
`ReadSingle` and `ReadDouble` read t as an Integer, a Real, and a number
of 32 and of 64 bits. `WriteAndRead` writes n and reads it back. The two
about midway read 1.0000000596046447753906251, a hair above the point
halfway between two neighbours in 32 bits: once straight to 32 bits, and
once to a Real and from there to 32 bits.

## The source text

```spec
define sample_text(s: Sample) -> text
  = match s
      | OneAndHalf         -> "1.5"
      | Tenth              -> "0.1"
      | Five               -> "5.0"
      | TrailingZero       -> "4.50"
      | LongTenth          -> "0.1000000000000000055511151231257827"
      | TenthAndFifth      -> "(0.1 + 0.2)"
      | Third              -> "(1 / 3)"
      | BelowZero          -> "(-2.5)"
      | ZeroBelowZero      -> "(-0.0)"
      | VeryLarge          -> "100000000000000000000000.0"
      | VerySmall          -> "0.000001"
      | NarrowTenth        -> "f32(0.1)"
      | NarrowTenthWidened -> "f64(f32(0.1))"
      | NarrowThird        -> "(f32(1) / f32(3))"
      | ExactQuotient      -> "(6 / 2)"
      | InexactQuotient    -> "(7 / 2)"
      | WholeReal          -> "(2.0 * 3)"

define int_text(e: IntExpr) -> text
  = match e
      | N             -> "n"
      | SingleBits(a) -> "bits(" ++ single_text(a) ++ ")"
      | DoubleBits(a) -> "bits(" ++ double_text(a) ++ ")"

define single_text(e: SingleExpr) -> text
  = match e
      | X             -> "x"
      | SingleFrom(a) -> "f32_from_bits(" ++ int_text(a) ++ ")"
      | Narrowed(a)   -> "f32(" ++ double_text(a) ++ ")"

define double_text(e: DoubleExpr) -> text
  = match e
      | D             -> "d"
      | DoubleFrom(a) -> "f64_from_bits(" ++ int_text(a) ++ ")"
      | Widened(a)    -> "f64(" ++ single_text(a) ++ ")"

define result_type(body: Body) -> text
  = match body
      | WriteInteger | WriteSample(_)        -> "text"
      | ReadInteger | WriteAndRead           -> "integer"
      | GiveInteger(_)                       -> "integer"
      | ReadReal                             -> "real"
      | ReadSingle | MidwayAtOnce            -> "f32"
      | MidwayInTwo | GiveSingle(_)          -> "f32"
      | ReadDouble | GiveDouble(_)           -> "f64"

define body_text(body: Body) -> text
  = match body
      | WriteInteger   -> "text(n)"
      | WriteSample(s) -> "text(" ++ sample_text(s) ++ ")"
      | ReadInteger    -> "integer(t)"
      | ReadReal       -> "real(t)"
      | ReadSingle     -> "f32(t)"
      | ReadDouble     -> "f64(t)"
      | WriteAndRead   -> "integer(text(n))"
      | MidwayAtOnce   -> "f32(\"1.0000000596046447753906251\")"
      | MidwayInTwo    -> "f32(real(\"1.0000000596046447753906251\"))"
      | GiveInteger(e) -> int_text(e)
      | GiveSingle(e)  -> single_text(e)
      | GiveDouble(e)  -> double_text(e)

requirement conversion_source(body: Body) -> text
  = "requirement f(n: integer, x: f32, d: f64, t: text) -> " ++ result_type(body) ++ "\n"
    ++ "  = " ++ body_text(body) ++ "\n"
```

```spec
example conversion_source(WriteInteger)
  = "requirement f(n: integer, x: f32, d: f64, t: text) -> text\n  = text(n)\n"

example conversion_source(WriteSample(TenthAndFifth))
  = "requirement f(n: integer, x: f32, d: f64, t: text) -> text\n  = text((0.1 + 0.2))\n"

example conversion_source(ReadReal)
  = "requirement f(n: integer, x: f32, d: f64, t: text) -> real\n  = real(t)\n"

example conversion_source(MidwayInTwo)
  = "requirement f(n: integer, x: f32, d: f64, t: text) -> f32\n  = f32(real(\"1.0000000596046447753906251\"))\n"

example conversion_source(GiveInteger(DoubleBits(Widened(SingleFrom(N)))))
  = "requirement f(n: integer, x: f32, d: f64, t: text) -> integer\n  = bits(f64(f32_from_bits(n)))\n"

example conversion_source(GiveSingle(Narrowed(DoubleFrom(SingleBits(X)))))
  = "requirement f(n: integer, x: f32, d: f64, t: text) -> f32\n  = f32(f64_from_bits(bits(x)))\n"
```

## The answer to a question

A question is f asked with an Integer, a number of each precision and a
text. The Integer is given one of three ways: as it is, or as the 32 or
the 64 bits of a number, by the sign, the exponent and the fraction they
hold. The tool is given the source that `conversion_source` gives, and
asked for f of the four. Every such spec is sound and every argument
belongs to its type, so the answer is a value or a fault.

```spec
term Bit:      int, 0..1
term Field:    int, 0..255
term Fraction: int, 0..8388607
term Wide:     int, 0..2047
term Long:     int, 0..4503599627370495

term Whole:
  | Plain(big)
  | Packed(sign: Bit, exponent: Field, fraction: Fraction)
  | Stacked(sign: Bit, exponent: Wide, fraction: Long)

term Single:  f32, -340282350000000000000000000000000000000.0..340282350000000000000000000000000000000.0
term Spelled: text, 0..7 chars of "1.-05 29"

term Value: Wording(text) | AnInteger(text) | In32(f32) | In64(f64)

term Outcome: Fault | Gives(Value)

define integer_of(w: Whole) -> big
  = match w
      | Plain(n)         -> n
      | Packed(s, e, f)  -> to_big(s * 2147483648 + e * 8388608 + f)
      | Stacked(s, e, f) -> to_big(s) * big_of("9223372036854775808") + to_big(e * 4503599627370496 + f)
```

### Text

- The text of an Integer is its digits in base ten, with a minus sign in
  front when it is below zero and no zeros in front. Zero is "0".
- The text of a Real is the fewest digits that read back as the same
  Real, and of those the nearest to it. It has no exponent, and at least
  one digit on each side of the point: five is "5.0". It has a minus sign
  in front when the Real is below zero, the zero below zero included.
- For a sized type the digits must read back as the same number at that
  precision, so the number of 32 bits nearest to a tenth is "0.1", and
  the same number as 64 bits is "0.10000000149011612".
- A Number is written as the Integer or the Real it turns out to be, so
  6 / 2 is "3" and 7 / 2 is "3.5".
- An Integer is read from a text of one or more digits, with at most a
  minus sign in front. Zeros in front change nothing. Anything else is a
  fault: an empty text, a point, a space, a plus sign.
- A Real is read from the same, or from digits, a point and digits. It
  is the Real nearest to what the text says. A text with a minus sign
  and nothing but zeros is the zero below zero. Anything else is a fault:
  a point with no digit on one side, an exponent, a word.
- A sized type for a Real reads the same texts, and gives the number of
  its own precision nearest to what the text says, in one step. Reading
  a Real and then narrowing it is two steps, and can differ.
- A text is not read straight into a sized type for an Integer. It is
  read as an Integer, and that is handed to the name of the type.

```spec
define all_digits(t: text) -> bool
  = len(t) == 0 or (contains("0123456789", char_at(t, 0)) and all_digits(slice(t, 1, len(t))))

define unsigned(t: text) -> text
  = if starts_with(t, "-") then slice(t, 1, len(t)) else t

define is_integer_text(t: text) -> bool
  = len(unsigned(t)) > 0 and all_digits(unsigned(t))

-- Where the first point is, or the length when there is none.
define point(t: text) -> int
  = if len(t) == 0 or char_at(t, 0) == "." then 0 else 1 + point(slice(t, 1, len(t)))

define before(t: text) -> text
  = slice(t, 0, point(t))

define after(t: text) -> text
  where point(t) < len(t)
  = slice(t, point(t) + 1, len(t))

define is_real_text(t: text) -> bool
  = let u = unsigned(t) in
    if point(u) == len(u) then len(u) > 0 and all_digits(u)
    else len(before(u)) > 0 and all_digits(before(u)) and len(after(u)) > 0 and all_digits(after(u))

define tens(k: Field) -> big
  = if k == 0 then to_big(1) else to_big(10) * tens(k - 1)

-- The Real nearest to a short text. Both numbers are held exactly, so
-- the one division gives the nearest Real to the quotient.
define real_read(t: Spelled) -> f64
  where is_real_text(t)
  = let u = unsigned(t) in
    let size = if point(u) == len(u) then to_f64(to_int(big_of(u)))
               else to_f64(to_int(big_of(before(u) ++ after(u)))) / to_f64(to_int(tens(len(after(u))))) in
    if starts_with(t, "-") then -size else size
```

A text here is at most seven characters, so what it says is an Integer
below ten million over a power of ten. Such a quotient is never
close enough to halfway between two numbers of 32 bits for rounding
twice to go wrong, and the nearest of 32 bits is the nearest to the Real.
`MidwayAtOnce` is the long text for which it is not.

```spec
define sample_written(s: Sample) -> text
  = match s
      | OneAndHalf         -> "1.5"
      | Tenth              -> "0.1"
      | Five               -> "5.0"
      | TrailingZero       -> "4.5"
      | LongTenth          -> "0.1"
      | TenthAndFifth      -> "0.30000000000000004"
      | Third              -> "0.3333333333333333"
      | BelowZero          -> "-2.5"
      | ZeroBelowZero      -> "-0.0"
      | VeryLarge          -> "100000000000000000000000.0"
      | VerySmall          -> "0.000001"
      | NarrowTenth        -> "0.1"
      | NarrowTenthWidened -> "0.10000000149011612"
      | NarrowThird        -> "0.33333334"
      | ExactQuotient      -> "3"
      | InexactQuotient    -> "3.5"
      | WholeReal          -> "6.0"
```

### Bits

A number of 32 bits is a sign, eight bits of exponent and 23 of
fraction, and one of 64 bits is a sign, eleven bits of exponent and 52
of fraction. Read as one Integer, sign bit highest, the bits name the
number exactly. The bits file says what the 32 mean. The 64 mean the
same with larger numbers:

- Exponent 1 to 2046: the size is 4503599627370496 and the fraction,
  times two to the power of the exponent less 1075.
- Exponent 0: the size is the fraction times two to the power -1074.
- Exponent 2047: an infinity or not a number, and making one is a fault.

The bits are a plain Integer, never below zero. Making a number from an
Integer below zero, or one too large for the bits, is a fault. The word
for the bits takes a sized type only. A plain Real has no stated
precision, so it has no bits to give, and the checker refuses.

```spec
term Shift: int, -1074..1023

define two_to(k: Shift) -> f64
  = if k == 0 then to_f64(1)
    else if k >= 60 then to_f64(1152921504606846976) * two_to(k - 60)
    else if k <= -60 then two_to(k + 60) / to_f64(1152921504606846976)
    else if k > 0 then to_f64(2) * two_to(k - 1)
    else two_to(k + 1) / to_f64(2)

term Scaled: Scale(exponent: int, size: f64)

-- A size brought to between 1 and 2, with the power of two taken out.
define scaled(size: f64) -> Scaled
  where size > to_f64(0)
  = if size >= two_to(60) then (let s = scaled(size / two_to(60)) in s with exponent = s.exponent + 60)
    else if size >= to_f64(2) then (let s = scaled(size / to_f64(2)) in s with exponent = s.exponent + 1)
    else if size < two_to(-60) then (let s = scaled(size * two_to(60)) in s with exponent = s.exponent - 60)
    else if size < to_f64(1) then (let s = scaled(size * to_f64(2)) in s with exponent = s.exponent - 1)
    else Scale(0, size)

define top_bit() -> big
  = big_of("9223372036854775808")

define double_bits(d: f64) -> big
  = if d == to_f64(0) then (if bits_of(to_f32(d)) == 0 then to_big(0) else top_bit())
    else let size = abs(d) in
         (if d < to_f64(0) then top_bit() else to_big(0))
         + (if size < two_to(-1022) then to_big(trunc(size * two_to(537) * two_to(537)))
            else let s = scaled(size) in
                 to_big((s.exponent + 1023) * 4503599627370496 + trunc((s.size - to_f64(1)) * to_f64(4503599627370496))))

term IntFound:    IntIs(big) | IntFails
term SingleFound: SingleIs(f32) | SingleFails
term DoubleFound: DoubleIs(f64) | DoubleFails

define single_from(n: big) -> SingleFound
  = if n < to_big(0) or n > to_big(4294967295) or to_int(n) / 8388608 % 256 == 255 then SingleFails
    else SingleIs(f32_from_bits(to_int(n)))

define double_from(n: big) -> DoubleFound
  = if n < to_big(0) or n >= top_bit() * to_big(2) then DoubleFails
    else let field = to_int(n / to_big(4503599627370496) % to_big(2048)) in
         let fraction = to_int(n % to_big(4503599627370496)) in
         if field == 2047 then DoubleFails
         else let size = if field == 0 then to_f64(fraction) * two_to(-1074)
                         else to_f64(4503599627370496 + fraction) * two_to(field - 1075) in
              DoubleIs(if n >= top_bit() then -size else size)

term Asked: Question(n: big, x: f32, d: f64)

define int_worth(e: IntExpr, q: Asked) -> IntFound
  = match e
      | N             -> IntIs(q.n)
      | SingleBits(a) -> (let SingleIs(v) = single_worth(a, q) else IntFails in IntIs(to_big(bits_of(v))))
      | DoubleBits(a) -> (let DoubleIs(v) = double_worth(a, q) else IntFails in IntIs(double_bits(v)))

define single_worth(e: SingleExpr, q: Asked) -> SingleFound
  = match e
      | X             -> SingleIs(q.x)
      | SingleFrom(a) -> (let IntIs(v) = int_worth(a, q) else SingleFails in single_from(v))
      | Narrowed(a)   -> (let DoubleIs(v) = double_worth(a, q) else SingleFails in
                          if fits_f32(v) then SingleIs(to_f32(v)) else SingleFails)

define double_worth(e: DoubleExpr, q: Asked) -> DoubleFound
  = match e
      | D             -> DoubleIs(q.d)
      | DoubleFrom(a) -> (let IntIs(v) = int_worth(a, q) else DoubleFails in double_from(v))
      | Widened(a)    -> (let SingleIs(v) = single_worth(a, q) else DoubleFails in DoubleIs(to_f64(v)))
```

### The answer

```spec
requirement conversion_outcome(body: Body, n: Whole, x: Single, d: f64, t: Spelled) -> Outcome
  = match body
      | WriteInteger   -> Gives(Wording(to_text(integer_of(n))))
      | WriteSample(s) -> Gives(Wording(sample_written(s)))
      | ReadInteger    -> if not is_integer_text(t) then Fault
                          else if starts_with(t, "-") then Gives(AnInteger(to_text(-big_of(unsigned(t)))))
                          else Gives(AnInteger(to_text(big_of(t))))
      | ReadReal       -> if is_real_text(t) then Gives(In64(real_read(t))) else Fault
      | ReadSingle     -> if is_real_text(t) then Gives(In32(to_f32(real_read(t)))) else Fault
      | ReadDouble     -> if is_real_text(t) then Gives(In64(real_read(t))) else Fault
      | WriteAndRead   -> Gives(AnInteger(to_text(integer_of(n))))
      | MidwayAtOnce   -> Gives(In32(f32_from_bits(1065353217)))
      | MidwayInTwo    -> Gives(In32(f32_from_bits(1065353216)))
      | GiveInteger(e) -> (let IntIs(v) = int_worth(e, Question(integer_of(n), x, d)) else Fault in Gives(AnInteger(to_text(v))))
      | GiveSingle(e)  -> (let SingleIs(v) = single_worth(e, Question(integer_of(n), x, d)) else Fault in Gives(In32(v)))
      | GiveDouble(e)  -> (let DoubleIs(v) = double_worth(e, Question(integer_of(n), x, d)) else Fault in Gives(In64(v)))
```

An answer of 32 or of 64 bits is compared bit for bit, so the two zeros
are different answers. A plain Real is given in 64 bits.

## Examples: conversion_outcome

Integers as text, and back.

| body | n | x | d | t | result |
|---|---|---|---|---|---|
| WriteInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("0")) |
| WriteInteger | Plain(to_big(-12)) | 0.0 | to_f64(0) | "" | Gives(Wording("-12")) |
| WriteInteger | Plain(big_of("18446744073709551616")) | 0.0 | to_f64(0) | "" | Gives(Wording("18446744073709551616")) |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "12" | Gives(AnInteger("12")) |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "-12" | Gives(AnInteger("-12")) |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "0012" | Gives(AnInteger("12")) |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "-0" | Gives(AnInteger("0")) |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Fault |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "-" | Fault |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "--1" | Fault |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "1.5" | Fault |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "1.0" | Fault |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | " 1" | Fault |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "1 2" | Fault |
| ReadInteger | Plain(to_big(0)) | 0.0 | to_f64(0) | "1-" | Fault |
| WriteAndRead | Plain(to_big(-5)) | 0.0 | to_f64(0) | "" | Gives(AnInteger("-5")) |

Reals from text. One tenth is not a Real, and the nearest in 64 bits is
not the nearest in 32.

| body | n | x | d | t | result |
|---|---|---|---|---|---|
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "1.5" | Gives(In64(to_f64(1.5))) |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "12" | Gives(In64(to_f64(12))) |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "-0.5" | Gives(In64(to_f64(-0.5))) |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "02.50" | Gives(In64(to_f64(2.5))) |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "0.1" | Gives(In64(to_f64(1) / to_f64(10))) |
| ReadDouble | Plain(to_big(0)) | 0.0 | to_f64(0) | "0.1" | Gives(In64(to_f64(1) / to_f64(10))) |
| ReadSingle | Plain(to_big(0)) | 0.0 | to_f64(0) | "0.1" | Gives(In32(0.1)) |
| ReadSingle | Plain(to_big(0)) | 0.0 | to_f64(0) | "12" | Gives(In32(12.0)) |
| ReadSingle | Plain(to_big(0)) | 0.0 | to_f64(0) | "-2.5" | Gives(In32(-2.5)) |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "-0" | Gives(In64(-to_f64(0))) |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "-0.0" | Gives(In64(-to_f64(0))) |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | ".5" | Fault |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "1." | Fault |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "1.2.5" | Fault |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Fault |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "-" | Fault |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "1 " | Fault |
| ReadReal | Plain(to_big(0)) | 0.0 | to_f64(0) | "1-2" | Fault |
| ReadSingle | Plain(to_big(0)) | 0.0 | to_f64(0) | "." | Fault |
| ReadDouble | Plain(to_big(0)) | 0.0 | to_f64(0) | "-.5" | Fault |
| MidwayAtOnce | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(In32(1.0000001)) |
| MidwayInTwo | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(In32(1.0)) |

Reals as text.

| body | n | x | d | t | result |
|---|---|---|---|---|---|
| WriteSample(Five) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("5.0")) |
| WriteSample(TrailingZero) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("4.5")) |
| WriteSample(LongTenth) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("0.1")) |
| WriteSample(TenthAndFifth) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("0.30000000000000004")) |
| WriteSample(ZeroBelowZero) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("-0.0")) |
| WriteSample(VeryLarge) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("100000000000000000000000.0")) |
| WriteSample(NarrowTenth) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("0.1")) |
| WriteSample(NarrowTenthWidened) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("0.10000000149011612")) |
| WriteSample(ExactQuotient) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("3")) |
| WriteSample(InexactQuotient) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("3.5")) |
| WriteSample(WholeReal) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(Wording("6.0")) |

The bits of a number, 32 and 64. One is exponent 127 in 32 bits and
exponent 1023 in 64, with no fraction.

| body | n | x | d | t | result |
|---|---|---|---|---|---|
| GiveInteger(SingleBits(X)) | Plain(to_big(0)) | 1.0 | to_f64(0) | "" | Gives(AnInteger("1065353216")) |
| GiveInteger(SingleBits(X)) | Plain(to_big(0)) | -2.5 | to_f64(0) | "" | Gives(AnInteger("3223322624")) |
| GiveInteger(DoubleBits(D)) | Plain(to_big(0)) | 0.0 | to_f64(1.0) | "" | Gives(AnInteger("4607182418800017408")) |
| GiveInteger(DoubleBits(D)) | Plain(to_big(0)) | 0.0 | to_f64(1.5) | "" | Gives(AnInteger("4609434218613702656")) |
| GiveInteger(DoubleBits(D)) | Plain(to_big(0)) | 0.0 | to_f64(-2.0) | "" | Gives(AnInteger("13835058055282163712")) |
| GiveInteger(DoubleBits(D)) | Plain(to_big(0)) | 0.0 | to_f64(0) | "" | Gives(AnInteger("0")) |
| GiveInteger(DoubleBits(D)) | Plain(to_big(0)) | 0.0 | to_f64(1) / to_f64(10) | "" | Gives(AnInteger("4591870180066957722")) |
| GiveInteger(DoubleBits(Widened(X))) | Plain(to_big(0)) | 0.1 | to_f64(0) | "" | Gives(AnInteger("4591870180174331904")) |
| GiveInteger(DoubleBits(Widened(X))) | Plain(to_big(0)) | 1.0 | to_f64(0) | "" | Gives(AnInteger("4607182418800017408")) |

From bits to the number. An exponent of all ones is no number, and
neither is an Integer that is not that many bits.

| body | n | x | d | t | result |
|---|---|---|---|---|---|
| GiveSingle(SingleFrom(N)) | Packed(0, 127, 0) | 0.0 | to_f64(0) | "" | Gives(In32(1.0)) |
| GiveSingle(SingleFrom(N)) | Plain(to_big(1069547520)) | 0.0 | to_f64(0) | "" | Gives(In32(1.5)) |
| GiveSingle(SingleFrom(N)) | Packed(1, 255, 0) | 0.0 | to_f64(0) | "" | Fault |
| GiveSingle(SingleFrom(N)) | Plain(to_big(4294967296)) | 0.0 | to_f64(0) | "" | Fault |
| GiveSingle(SingleFrom(N)) | Plain(to_big(-1)) | 0.0 | to_f64(0) | "" | Fault |
| GiveDouble(DoubleFrom(N)) | Stacked(0, 1023, 0) | 0.0 | to_f64(0) | "" | Gives(In64(to_f64(1.0))) |
| GiveDouble(DoubleFrom(N)) | Stacked(1, 1024, 0) | 0.0 | to_f64(0) | "" | Gives(In64(to_f64(-2.0))) |
| GiveDouble(DoubleFrom(N)) | Stacked(0, 1023, 2251799813685248) | 0.0 | to_f64(0) | "" | Gives(In64(to_f64(1.5))) |
| GiveDouble(DoubleFrom(N)) | Plain(big_of("4591870180066957722")) | 0.0 | to_f64(0) | "" | Gives(In64(to_f64(1) / to_f64(10))) |
| GiveDouble(DoubleFrom(N)) | Stacked(1, 0, 0) | 0.0 | to_f64(0) | "" | Gives(In64(-to_f64(0))) |
| GiveDouble(DoubleFrom(N)) | Stacked(0, 2047, 0) | 0.0 | to_f64(0) | "" | Fault |
| GiveDouble(DoubleFrom(N)) | Stacked(1, 2047, 5) | 0.0 | to_f64(0) | "" | Fault |
| GiveDouble(DoubleFrom(N)) | Plain(to_big(-1)) | 0.0 | to_f64(0) | "" | Fault |
| GiveDouble(DoubleFrom(N)) | Plain(big_of("18446744073709551616")) | 0.0 | to_f64(0) | "" | Fault |
| GiveInteger(DoubleBits(DoubleFrom(N))) | Stacked(0, 0, 1) | 0.0 | to_f64(0) | "" | Gives(AnInteger("1")) |
| GiveInteger(DoubleBits(DoubleFrom(N))) | Stacked(1, 0, 0) | 0.0 | to_f64(0) | "" | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(DoubleBits(DoubleFrom(N))) | Stacked(0, 2046, 4503599627370495) | 0.0 | to_f64(0) | "" | Gives(AnInteger("9218868437227405311")) |
| GiveInteger(DoubleBits(DoubleFrom(N))) | Plain(big_of("18446744073709551615")) | 0.0 | to_f64(0) | "" | Fault |

From one precision to the other. Widening changes nothing. Narrowing
rounds, and is a fault from halfway past the largest number of 32 bits:
the Real with exponent 1150 and fraction 4503599358935040 is that
halfway point.

| body | n | x | d | t | result |
|---|---|---|---|---|---|
| GiveDouble(Widened(X)) | Plain(to_big(0)) | 1.5 | to_f64(0) | "" | Gives(In64(to_f64(1.5))) |
| GiveSingle(Narrowed(D)) | Plain(to_big(0)) | 0.0 | to_f64(1) / to_f64(10) | "" | Gives(In32(0.1)) |
| GiveSingle(Narrowed(DoubleFrom(N))) | Stacked(0, 1150, 4503599358935039) | 0.0 | to_f64(0) | "" | Gives(In32(340282350000000000000000000000000000000.0)) |
| GiveSingle(Narrowed(DoubleFrom(N))) | Stacked(0, 1150, 4503599358935040) | 0.0 | to_f64(0) | "" | Fault |
| GiveSingle(Narrowed(DoubleFrom(N))) | Stacked(1, 1150, 4503599358935040) | 0.0 | to_f64(0) | "" | Fault |
| GiveSingle(Narrowed(DoubleFrom(N))) | Stacked(0, 1151, 0) | 0.0 | to_f64(0) | "" | Fault |

## What always holds

Bits made into a number of 64 bits and back are the bits they were,
whenever they are a number at all. A number taken to its bits and back
is the number it was.

```spec
define there_and_back(w: Whole) -> Outcome
  = conversion_outcome(GiveInteger(DoubleBits(DoubleFrom(N))), w, 0.0, to_f64(0), "")

property for all sign: Bit, exponent: Wide, fraction: Long:
  there_and_back(Stacked(sign, exponent, fraction))
  == (if exponent == 2047 then Fault
      else Gives(AnInteger(to_text(integer_of(Stacked(sign, exponent, fraction))))))

property for all d: f64:
  conversion_outcome(GiveDouble(DoubleFrom(DoubleBits(D))), Plain(to_big(0)), 0.0, d, "") == Gives(In64(d))
```

A number of 32 bits widened and narrowed again is the number it was, and
its 64 bits end in 29 zeros.

```spec
property for all x: Single:
  conversion_outcome(GiveSingle(Narrowed(Widened(X))), Plain(to_big(0)), x, to_f64(0), "") == Gives(In32(x))

define ends_in_zeros(o: Outcome) -> bool
  = match o
      | Gives(AnInteger(digits)) -> len(digits) > 0 and all_digits(digits) and big_of(digits) % to_big(536870912) == to_big(0)
      | else                     -> false

property for all x: Single:
  ends_in_zeros(conversion_outcome(GiveInteger(DoubleBits(Widened(X))), Plain(to_big(0)), x, to_f64(0), ""))
```

There is a nearest number of 32 bits exactly when the size is below the
halfway point past the largest. This is the comparison that takes the
place of asking whether a number fits.

```spec
define halfway_past() -> f64
  = to_f64(340282350000000000000000000000000000000.0) + two_to(103)

property for all d: f64:
  (conversion_outcome(GiveSingle(Narrowed(D)), Plain(to_big(0)), 0.0, d, "") == Fault)
  == (abs(d) >= halfway_past())
```

An Integer written and read back is the Integer it was. A text read as a
Real and as 64 bits gives the same number.

```spec
property for all n: Whole:
  conversion_outcome(WriteAndRead, n, 0.0, to_f64(0), "") == Gives(AnInteger(to_text(integer_of(n))))

property for all t: Spelled:
  conversion_outcome(ReadReal, Plain(to_big(0)), 0.0, to_f64(0), t)
  == conversion_outcome(ReadDouble, Plain(to_big(0)), 0.0, to_f64(0), t)
```

## What the checker accepts

Each `Trial` is a spec of one or two lines, which `conversion_trial`
spells out, and `conversion_accepted` says whether the checker accepts
it. The tool is given those lines as a whole spec and asked only whether
it is one.

The rules:

- The name for text takes one number of any type, and gives a text. It
  does not take a text, a bool or a list.
- The names for an Integer and for a Real take one text. Neither takes a
  number: up the tree happens by itself, and down is checked by the
  value. The other two plain types are not written this way at all.
- The names of the two sized types for a Real take a text as well as a
  number. Those of the sized types for an Integer take a number only.
- The word for the bits takes one number of a sized type for a Real, and
  gives an Integer. A plain Real, an Integer and a Number are refused,
  and so is a Real written out, which has no stated precision until it
  is given one.
- The two functions from bits take one Integer, of any type for one. A
  Number is checked by its value.
- The older names are no longer built in. Using one is refused like any
  unknown name, and a spec may define its own.
- The new names are taken. A spec may not define its own.

```spec
term Trial:
  | TextOfInteger
  | TextOfSized
  | TextOfReal
  | TextOfSingle
  | TextOfNumber
  | IntegerFromText
  | RealFromText
  | SingleFromText
  | DoubleFromText
  | SizedFromIntegerFromText
  | BitsOfSingle
  | BitsOfDouble
  | BitsAsNatural
  | BitsOfWrittenSingle
  | SingleFromBits
  | DoubleFromBits
  | FromSizedBits
  | FromWrittenBits
  | FromNumberBits
  | NextAbove
  | FitsByComparison
  | FitsIntegerByComparison
  | OwnToText
  | TextOfText
  | TextOfBool
  | TextOfList
  | TextOfTwo
  | IntegerFromNumber
  | RealFromInteger
  | NaturalFromText
  | NumberFromText
  | SizedFromText
  | BitsOfReal
  | BitsOfInteger
  | BitsOfNumber
  | BitsOfWrittenReal
  | BitsOfText
  | SingleFromRealBits
  | SingleFromSingle
  | DoubleFromTextBits
  | OldToText
  | OldToBig
  | OldBigOf
  | OldToInt
  | OldFitsInt
  | OldToF64
  | OldToF32
  | OldF32Of
  | OldFitsF32
  | OldBitsOf
  | TextTaken
  | BitsTaken
  | FromBitsTaken

requirement conversion_trial(trial: Trial) -> text
  = match trial
      | TextOfInteger            -> "define h(n: integer) -> text = text(n)\n"
      | TextOfSized              -> "define h(n: u8) -> text = text(n)\n"
      | TextOfReal               -> "define h(x: real) -> text = text(x)\n"
      | TextOfSingle             -> "define h(x: f32) -> text = text(x)\n"
      | TextOfNumber             -> "define h(x: number) -> text = text(x)\n"
      | IntegerFromText          -> "define h(t: text) -> integer = integer(t) + integer(\"12\")\n"
      | RealFromText             -> "define h(t: text) -> real = real(t) + real(\"1.5\")\n"
      | SingleFromText           -> "define h(t: text) -> f32 = f32(t)\n"
      | DoubleFromText           -> "define h(t: text) -> f64 = f64(t)\n"
      | SizedFromIntegerFromText -> "define h(t: text) -> u8 = u8(integer(t))\n"
      | BitsOfSingle             -> "define h(x: f32) -> integer = bits(x)\n"
      | BitsOfDouble             -> "define h(x: f64) -> integer = bits(x)\n"
      | BitsAsNatural            -> "define h(x: f64) -> natural = bits(x)\n"
      | BitsOfWrittenSingle      -> "define h() -> integer = bits(f32(1.5))\n"
      | SingleFromBits           -> "define h(n: integer) -> f32 = f32_from_bits(n)\n"
      | DoubleFromBits           -> "define h(n: integer) -> f64 = f64_from_bits(n)\n"
      | FromSizedBits            -> "define h(n: u32) -> f32 = f32_from_bits(n)\n"
      | FromWrittenBits          -> "define h() -> f32 = f32_from_bits(1065353216)\n"
      | FromNumberBits           -> "define h(n: number) -> f64 = f64_from_bits(n)\n"
      | NextAbove                -> "define h(x: f32) -> f32 = f32_from_bits(bits(x) + 1)\n"
      | FitsByComparison         -> "define h(x: real) -> bool = abs(x) < 340282356779733661637539395458142568448\n"
      | FitsIntegerByComparison  -> "define h(n: integer) -> bool = -9223372036854775808 <= n and n <= 9223372036854775807\n"
      | OwnToText                -> "define to_text(n: integer) -> text = text(n)\n"
      | TextOfText               -> "define h(t: text) -> text = text(t)\n"
      | TextOfBool               -> "define h(c: bool) -> text = text(c)\n"
      | TextOfList               -> "define h(l: list of integer) -> text = text(l)\n"
      | TextOfTwo                -> "define h(n: integer) -> text = text(n, n)\n"
      | IntegerFromNumber        -> "define h(x: number) -> integer = integer(x)\n"
      | RealFromInteger          -> "define h(n: integer) -> real = real(n)\n"
      | NaturalFromText          -> "define h(t: text) -> natural = natural(t)\n"
      | NumberFromText           -> "define h(t: text) -> number = number(t)\n"
      | SizedFromText            -> "define h(t: text) -> u8 = u8(t)\n"
      | BitsOfReal               -> "define h(x: real) -> integer = bits(x)\n"
      | BitsOfInteger            -> "define h(n: integer) -> integer = bits(n)\n"
      | BitsOfNumber             -> "define h(x: number) -> integer = bits(x)\n"
      | BitsOfWrittenReal        -> "define h() -> integer = bits(1.5)\n"
      | BitsOfText               -> "define h(t: text) -> integer = bits(t)\n"
      | SingleFromRealBits       -> "define h(x: real) -> f32 = f32_from_bits(x)\n"
      | SingleFromSingle         -> "define h(x: f32) -> f32 = f32_from_bits(x)\n"
      | DoubleFromTextBits       -> "define h(t: text) -> f64 = f64_from_bits(t)\n"
      | OldToText                -> "define h(n: integer) -> text = to_text(n)\n"
      | OldToBig                 -> "define h(n: i64) -> integer = to_big(n)\n"
      | OldBigOf                 -> "define h(t: text) -> integer = big_of(t)\n"
      | OldToInt                 -> "define h(n: integer) -> i64 = to_int(n)\n"
      | OldFitsInt               -> "define h(n: integer) -> bool = fits_int(n)\n"
      | OldToF64                 -> "define h(x: f32) -> f64 = to_f64(x)\n"
      | OldToF32                 -> "define h(x: f64) -> f32 = to_f32(x)\n"
      | OldF32Of                 -> "define h(t: text) -> f32 = f32_of(t)\n"
      | OldFitsF32               -> "define h(x: f64) -> bool = fits_f32(x)\n"
      | OldBitsOf                -> "define h(x: f32) -> integer = bits_of(x)\n"
      | TextTaken                -> "define text(n: integer) -> integer = n\n"
      | BitsTaken                -> "define bits(x: f32) -> integer = 0\n"
      | FromBitsTaken            -> "define f64_from_bits(n: integer) -> integer = n\n"

requirement conversion_accepted(trial: Trial) -> bool
  = match trial
      | TextOfInteger | TextOfSized | TextOfReal | TextOfSingle | TextOfNumber -> true
      | IntegerFromText | RealFromText | SingleFromText | DoubleFromText -> true
      | SizedFromIntegerFromText -> true
      | BitsOfSingle | BitsOfDouble | BitsAsNatural | BitsOfWrittenSingle -> true
      | SingleFromBits | DoubleFromBits | FromSizedBits | FromWrittenBits | FromNumberBits -> true
      | NextAbove | FitsByComparison | FitsIntegerByComparison | OwnToText -> true
      | else -> false
```

## Examples: conversion_accepted

| trial | result |
|---|---|
| TextOfInteger | true |
| TextOfReal | true |
| IntegerFromText | true |
| RealFromText | true |
| SingleFromText | true |
| BitsOfDouble | true |
| BitsOfWrittenSingle | true |
| DoubleFromBits | true |
| FromNumberBits | true |
| NextAbove | true |
| FitsByComparison | true |
| OwnToText | true |
| TextOfText | false |
| IntegerFromNumber | false |
| RealFromInteger | false |
| NaturalFromText | false |
| SizedFromText | false |
| BitsOfReal | false |
| BitsOfInteger | false |
| BitsOfWrittenReal | false |
| SingleFromSingle | false |
| OldToText | false |
| OldToBig | false |
| OldBigOf | false |
| OldToInt | false |
| OldFitsInt | false |
| OldToF64 | false |
| OldToF32 | false |
| OldF32Of | false |
| OldFitsF32 | false |
| OldBitsOf | false |
| TextTaken | false |
| BitsTaken | false |

## Not checked

- The text of a Real in general. Only the samples above are asked. The
  rule is the same for every Real: the fewest digits that read back as
  it, at its own precision.
- Texts longer than seven characters, but for the one about midway. So
  a text that says a number too large for any Real is not asked. It is a
  fault, as there is no Real nearest to it; and a text too large for 32
  bits read straight into them is a fault in the same way.
- The bits of the zero below zero when it arrives as an argument, for
  the reason the bits file gives. They are checked where it is made
  inside the spec, from the Integer with only its top bit set.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] What text does a Real give? The fewest digits that read back as the same Real, and the nearest to it among those, with no exponent and a digit on each side of the point. A reader can predict it, and reading it back loses nothing.
- [x] What text does a sized type for a Real give? The same, at its own precision.
- [x] Does reading an Integer take a minus sign? Yes, so that what is written can be read back. It takes nothing else but digits.
- [x] May a Real be read from a text with no point? Yes: digits alone give the Real equal to them.
- [x] What of a text that is not a number? A fault, like any other argument a function cannot answer.
- [x] Is a text read straight into a sized type for a Real? Yes, in one step, because reading a Real and narrowing it rounds twice. It is not read straight into a sized type for an Integer, where two steps lose nothing.
- [x] Has a plain Real bits? No. Its precision is not stated, so the checker refuses, and the name of a sized type says which bits are meant.
- [x] Are the bits of 64 an Integer? Yes, from 0 to 18446744073709551615, never below zero.
- [x] Which of the older names remain? Only the one that makes a number of 32 bits from its bits. The table at the top says what takes the place of each of the others.
- [x] Is there still a way to ask whether a number fits? A comparison. For 32 bits of precision it is with the halfway point past the largest such number, which is a Real, so the comparison is exact.
