# Doubles

An `f32` keeps 24 binary digits, and a result too large for it is an
error in the spec. That is the right arithmetic for a spec about
software that works in f32. It is the wrong one for saying what such
software should have got: whether a sum of two f32s can be held at all,
or which f32 lies nearest to an answer worked out more exactly.

An f64 is IEEE 754 double precision. It keeps 53 binary digits and
reaches far beyond any f32. It is a sized type for a Real, written f64:

```
define mean(a: f32, b: f32) -> f32
  = f32((f64(a) + f64(b)) / 2)
```

The arithmetic is that of an f32, in the wider format. A number is made
into an f64, and an f64 into an f32 again, with the name of the type:

```
f64(x)     the f64 equal to an f32, or nearest to an Integer or a Real
f32(d)     the f32 nearest to an f64, a fault when that would be too large
```

No function asks whether an f64 has a nearest f32, because a comparison
can. It has one exactly when its size is below
340282356779733661637539395458142568448. That is 2^128 less 2^103,
halfway from the largest f32 to the 2^128 that would follow it, and an
f64 is equal to it.

A number written beside an f64 is an f64 when an f64 holds it, so the 2
above is one. An f32 may be used as an f64 without being made into one.
An f64 beside an Integer or a plain Real is a Real, and the numbers file
says how any two types meet. This file is about what f64 arithmetic
gives.

It gives a small spec that uses f64s and a question to put to it, and
says what the answer is. Everything from the source text to the answer
is the tool's real code: the tokenizer, the parser, the checker and the
evaluator.

## A spec as a tree

Every spec here is one requirement, with its result type and its body
left open:

```
requirement f(i: i64, j: i64, g: f32, h: f32) -> RESULT
  = BODY
```

An `Expr` is an expression that gives an f64. It starts from the four
arguments and from small numbers written out, each made into an f64.

```spec
term Small: integer, 0..20

term Unary:  Negated | Size | Root | Through

term Binary: Plus | Minus | Times | Over | Least | Most

term Expr:
  | I
  | J
  | G
  | H
  | Whole(Small)
  | Half(Small)
  | One(Unary, Expr)
  | Two(Binary, Expr, Expr)

term Comparison: Equal | Unequal | Less | AtMost | More | AtLeast

term Rounding: Floor | Ceil | Trunc | Round

term Body:
  | GiveDouble(Expr)
  | GiveSingle(Expr)
  | GiveFits(Expr)
  | GiveWhole(Rounding, Expr)
  | GiveCompared(Comparison, Expr, Expr)
```

`Whole` is an Integer written out and `Half` is that number and a half,
written with a point. Each is handed to the name f64, and takes that
type on in one step from its digits. An f64 holds every one of them
exactly. `Size`, `Root`, `Least` and `Most` are `abs`, `sqrt`, `min` and
`max`. `Through` turns its f64 into an f32 and back. `GiveSingle` asks
for the f32 nearest to its f64, `GiveFits` whether there is one,
`GiveWhole` for an Integer next to it, and `GiveCompared` how two f64s
stand to each other.

`GiveFits` is the comparison: whether the size of the f64 is below 2^128
less 2^103.

Each stands for a fixed piece of source, which `double_source` spells
out. An operator and its two sides are always in parentheses, and so is
a minus sign with what it is in front of.

```spec
define unary_text(u: Unary, inner: text) -> text
  = match u
      | Negated -> "(-" ++ inner ++ ")"
      | Size    -> "abs(" ++ inner ++ ")"
      | Root    -> "sqrt(" ++ inner ++ ")"
      | Through -> "f64(f32(" ++ inner ++ "))"

define binary_text(o: Binary, left: text, right: text) -> text
  = match o
      | Plus  -> "(" ++ left ++ " + " ++ right ++ ")"
      | Minus -> "(" ++ left ++ " - " ++ right ++ ")"
      | Times -> "(" ++ left ++ " * " ++ right ++ ")"
      | Over  -> "(" ++ left ++ " / " ++ right ++ ")"
      | Least -> "min(" ++ left ++ ", " ++ right ++ ")"
      | Most  -> "max(" ++ left ++ ", " ++ right ++ ")"

define expr_text(e: Expr) -> text
  = match e
      | I            -> "f64(i)"
      | J            -> "f64(j)"
      | G            -> "f64(g)"
      | H            -> "f64(h)"
      | Whole(v)     -> "f64(" ++ text(v) ++ ")"
      | Half(v)      -> "f64(" ++ text(v) ++ ".5)"
      | One(u, a)    -> unary_text(u, expr_text(a))
      | Two(o, a, b) -> binary_text(o, expr_text(a), expr_text(b))

define comparison_text(c: Comparison) -> text
  = match c
      | Equal   -> "=="
      | Unequal -> "!="
      | Less    -> "<"
      | AtMost  -> "<="
      | More    -> ">"
      | AtLeast -> ">="

define rounding_text(r: Rounding) -> text
  = match r
      | Floor -> "floor"
      | Ceil  -> "ceil"
      | Trunc -> "trunc"
      | Round -> "round"

define result_type(body: Body) -> text
  = match body
      | GiveDouble(_)         -> "f64"
      | GiveSingle(_)         -> "f32"
      | GiveFits(_)           -> "bool"
      | GiveWhole(_, _)       -> "integer"
      | GiveCompared(_, _, _) -> "bool"

define body_text(body: Body) -> text
  = match body
      | GiveDouble(a)         -> expr_text(a)
      | GiveSingle(a)         -> "f32(" ++ expr_text(a) ++ ")"
      | GiveFits(a)           -> "abs(" ++ expr_text(a) ++ ") < f64(340282356779733661637539395458142568448)"
      | GiveWhole(r, a)       -> rounding_text(r) ++ "(" ++ expr_text(a) ++ ")"
      | GiveCompared(c, a, b) -> expr_text(a) ++ " " ++ comparison_text(c) ++ " " ++ expr_text(b)

requirement double_source(body: Body) -> text
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> " ++ result_type(body) ++ "\n"
    ++ "  = " ++ body_text(body) ++ "\n"
```

```spec
example double_source(GiveDouble(Two(Plus, I, G)))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> f64\n  = (f64(i) + f64(g))\n"

example double_source(GiveDouble(Two(Over, Two(Times, J, H), Two(Minus, Whole(3), Half(0)))))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> f64\n  = ((f64(j) * f64(h)) / (f64(3) - f64(0.5)))\n"

example double_source(GiveDouble(One(Negated, One(Negated, One(Size, One(Root, G))))))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> f64\n  = (-(-abs(sqrt(f64(g)))))\n"

example double_source(GiveDouble(Two(Least, I, Two(Most, G, One(Through, Half(20))))))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> f64\n  = min(f64(i), max(f64(g), f64(f32(f64(20.5)))))\n"

example double_source(GiveSingle(Two(Plus, G, H)))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> f32\n  = f32((f64(g) + f64(h)))\n"

example double_source(GiveFits(Two(Times, G, H)))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> bool\n  = abs((f64(g) * f64(h))) < f64(340282356779733661637539395458142568448)\n"

example double_source(GiveWhole(Floor, Two(Over, I, Whole(7))))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> integer\n  = floor((f64(i) / f64(7)))\n"

example double_source(GiveWhole(Trunc, One(Negated, G)))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> integer\n  = trunc((-f64(g)))\n"

example double_source(GiveWhole(Round, Half(2)))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> integer\n  = round(f64(2.5))\n"

example double_source(GiveCompared(AtMost, I, One(Root, J)))
  = "requirement f(i: i64, j: i64, g: f32, h: f32) -> bool\n  = f64(i) <= sqrt(f64(j))\n"
```

## The answer to a question

A question is f asked with two i64s and two f32s. Each f32 is given
here by the three parts of its 32 bits: whether its sign bit is set,
the eight bits that follow as a number from 0 to 254, and the last 23
bits as a number. The tool makes the f32 with those bits and hands it
to f. A middle part of 255 would be an infinity or not a number, which
no f32 in a spec ever is.

The tool is given the source that `double_source` gives for the body,
and asked for f of those four. Every such spec is sound and every
argument belongs to its type, so the answer is either a value or a
fault.

An f64 in an answer is given by its 64 bits, as two numbers: the first
32 bits and the last 32. An f32 in an answer is given by its 32 bits as
one number. So answers are compared bit for bit, and a zero with its
sign bit set is told from one without. An Integer in an answer is given
as it is, whatever its size.

```spec
term Any: i64

term Field:    integer, 0..254
term Fraction: integer, 0..8388607

term Single: Parts(negative: bool, exponent: Field, fraction: Fraction)

term Value: Double(high: integer, low: integer) | Float(bits: integer) | Number(integer) | Truth(bool)

term Outcome: Fault | Gives(Value)
```

The rules:

- An f64 is a sign, and a size that is zero or an Integer below 2^53
  times a power of two. The power is no lower than -1074, and the size
  is less than 2^1024. Zero has a sign too.
- Each of `+`, `-`, `*`, `/` and `sqrt` gives the f64 nearest to the
  exact answer. When two are equally near, it gives the one whose last
  binary digit is zero. Each operation is rounded on its own.
- A result that would be 2^1024 or more after rounding is a fault. So is
  dividing by zero, zero by zero included, and the square root of a
  number below zero.
- A result too small to hold is rounded like any other, to a multiple of
  2^-1074, which may be zero. That is not a fault.
- A product or a quotient that is zero has its sign bit set when one of
  the two numbers had, and not when both or neither had. A sum that is
  zero has it set only when both numbers were zero with it set; a number
  less itself is plain zero. The square root of a zero is that zero.
- A minus sign in front changes the sign and nothing else, for zero too.
  `abs` clears it.
- The comparisons go by the number, so the two zeros are equal.
- `min` and `max` give their second argument only when it is strictly
  smaller, or strictly larger. Of two zeros they give the first.
- An f32 made into an f64 is the same number, sign and all. Every f32
  has one.
- An i64 made into an f64 is the nearest f64, ties going to the one
  whose last binary digit is zero. Every Integer from -2^53 to 2^53 is
  its own f64.
- A number written out and handed to the name f64 is the f64 nearest to
  what was written. Those written here are small Integers and small
  Integers and a half, and an f64 is equal to each.
- The f32 nearest to an f64 is found the same way: 24 binary digits, a
  power no lower than -149, ties to the even one. When that would be
  2^128 or more there is none, and asking for it is a fault.
- Asking whether there is one is a comparison of two f64s, and never a
  fault. There is one exactly when the size is below 2^128 less 2^103.
- `floor`, `ceil` and `trunc` give the Integer at or below, at or above,
  and at or toward zero. `round` gives the nearest Integer, and a number
  halfway between two goes to the one further from zero.
- The Integer those four give is of any size. It does not have to fit
  in 64 bits, so rounding an f64 is never a fault: the floor of 2^1000
  is 2^1000, with every digit.
- A fault anywhere in an expression is a fault of the whole.

### A number and its nearest

The definitions below work every answer out exactly, in Integers. They
keep each Integer within 62 binary digits, as the terms `Count` and
`Shift` say, so that every step can be followed in 64-bit arithmetic.
Only the Integers that the four rounding words give are longer.

An `Exact` stands for an f64: its sign, and its size as an Integer m
times two to the power e. The same size can be written more than one
way, as 3 times 2^1 and 6 times 2^0, and it makes no difference which.

`length` is how many binary digits an Integer has.

```spec
term Count:       integer, 0..4611686018427387903
term Significand: integer, 0..9007199254740991
term Scale:       integer, -1100..1100
term Shift:       integer, 0..62

term Exact: Num(negative: bool, m: Significand, e: Scale)

term Found: Is(Exact) | Fails

define two_to(k: Shift) -> integer
  = if k == 0 then 1 else 2 * two_to(k - 1)

define length(m: Count) -> integer
  = if m == 0 then 0 else 1 + length(m quot 2)
```

A format keeps so many binary digits, has a lowest power of two, and
stops below a highest.

```spec
term Format: Wide | Narrow

define digits_kept(f: Format) -> integer
  = match f
      | Wide   -> 53
      | Narrow -> 24

define lowest(f: Format) -> integer
  = match f
      | Wide   -> -1074
      | Narrow -> -149

define highest(f: Format) -> integer
  = match f
      | Wide   -> 1024
      | Narrow -> 128
```

`nearest` is the heart of it. It is given an exact size, m times two to
the power e, where m may be longer than the format keeps. When `more` is
true the exact size is a little more than that: more by less than one
unit of m. It gives the number the format holds that is nearest.

The digits that cannot be kept are dropped from the low end of m: those
beyond what the format keeps, and those that stand for less than its
lowest power. What was dropped is compared with half of the last place
kept. More than half rounds up, less rounds down, and exactly half goes
to whichever makes the last digit kept even. A little more than half is
more than half.

```spec
-- A size that needs no more rounding. Rounding up may have made
-- m one digit too long, as 111 becomes 1000; then it is halved.
define settled(f: Format, negative: bool, m: Count, e: integer) -> Found
  where e >= lowest(f) and (length(m) <= digits_kept(f) or m == two_to(digits_kept(f)))
  = if m == 0 then Is(Num(negative, 0, 0))
    else if length(m) + e > highest(f) then Fails
    else if length(m) > digits_kept(f) then Is(Num(negative, m quot 2, e + 1))
    else Is(Num(negative, m, e))

define nearest(f: Format, negative: bool, m: Count, e: integer, more: bool) -> Found
  where not more or length(m) > digits_kept(f)
  = let drop = max(length(m) - digits_kept(f), lowest(f) - e) in
    if drop <= 0 then settled(f, negative, m, e)
    else if drop > length(m) then Is(Num(negative, 0, 0))
    else let kept = m quot two_to(drop) in
         let dropped = m rem two_to(drop) in
         let half = two_to(drop - 1) in
         if dropped > half or (dropped == half and (more or kept rem 2 == 1))
         then settled(f, negative, kept + 1, e + drop)
         else settled(f, negative, kept, e + drop)
```

### Made from an f32 or an i64

The last 23 bits of an f32 are the low digits of its size, and the eight
before them say which power of two it is times. When those eight are
zero the power is the lowest there is. Otherwise the size has one more
digit in front, the 2^23.

An i64 is its own size, times two to the power nothing. One of 60 binary
digits or more is cut down by two digits first, so that it stays in
reach, and `more` says whether anything was cut. The cut is toward zero.

A small Integer written out is its own size too, and short enough to
need no rounding. A small Integer and a half is twice that and one,
times two to the power -1.

```spec
define widened(x: Single) -> Exact
  = if x.exponent == 0 then Num(x.negative, x.fraction, if x.fraction == 0 then 0 else -149)
    else Num(x.negative, x.fraction + 8388608, x.exponent - 150)

define from_sized(n: Any) -> Found
  = if -1152921504606846976 < n and n < 1152921504606846976
    then nearest(Wide, n < 0, abs(n), 0, false)
    else nearest(Wide, n < 0, abs(n quot 4), 2, n rem 4 != 0)
```

### Sums

Nothing added to nothing is nothing, with its sign bit set only if both
had it. Otherwise a zero changes nothing.

For two sizes that are not zero, the one with the higher power is moved
up to the power of the other, as far as there is room for: up to 61
binary digits. If that is not far enough, the other is moved down the
rest of the way, and `lost` says whether any of its digits fell off the
end. The two then stand in the same place and are added, or the smaller
is taken from the larger.

When digits fell off in a subtraction, the exact answer is a little
less than the difference of what is left, so one more is taken away and
the answer is a little more than that.

```spec
define total(a: Exact, b: Exact) -> Found
  = if a.m == 0 and b.m == 0 then Is(Num(a.negative and b.negative, 0, 0))
    else if a.m == 0 then Is(b)
    else if b.m == 0 then Is(a)
    else if a.e < b.e then total(b, a)
    else let room = min(a.e - b.e, 61 - length(a.m)) in
         let cut = a.e - b.e - room in
         let high = a.m * two_to(room) in
         let low = if cut > 53 then 0 else b.m quot two_to(cut) in
         let lost = cut > 53 or b.m rem two_to(cut) != 0 in
         if a.negative == b.negative then nearest(Wide, a.negative, high + low, b.e + cut, lost)
         else if lost then nearest(Wide, a.negative, high - low - 1, b.e + cut, true)
         else if high == low then Is(Num(false, 0, 0))
         else if high < low then nearest(Wide, b.negative, low - high, b.e + cut, false)
         else nearest(Wide, a.negative, high - low, b.e + cut, false)
```

### Products

The product of two sizes is the product of the two Integers, times two
to the sum of the two powers. When the two are short enough, their
product is within reach as it is.

When they are not, each is cut in two at its 27th digit, as a long
multiplication on paper cuts each number into digits. The four small
products are added up in two parts: `high`, which counts 2^54s, and
`under`, which is what is left below 2^54. As many digits of `under` as
there is room for are then put after `high`, and `more` says whether any
of the rest was not zero.

```spec
define long_product(a: Exact, b: Exact) -> Found
  where length(a.m) + length(b.m) > 61
  = let a_high = a.m quot 134217728 in
    let a_low = a.m rem 134217728 in
    let b_high = b.m quot 134217728 in
    let b_low = b.m rem 134217728 in
    let middle = a_high * b_low + a_low * b_high in
    let low = middle rem 134217728 * 134217728 + a_low * b_low in
    let high = a_high * b_high + middle quot 134217728 + low quot 18014398509481984 in
    let under = low rem 18014398509481984 in
    let cut = length(high) - 7 in
    nearest(Wide, a.negative != b.negative,
            high * two_to(54 - cut) + under quot two_to(cut),
            a.e + b.e + cut,
            under rem two_to(cut) != 0)

define product(a: Exact, b: Exact) -> Found
  = if a.m == 0 or b.m == 0 then Is(Num(a.negative != b.negative, 0, 0))
    else if length(a.m) + length(b.m) <= 61
    then nearest(Wide, a.negative != b.negative, a.m * b.m, a.e + b.e, false)
    else long_product(a, b)
```

### Quotients

A division is done one binary digit at a time, as a long division on
paper. `sofar` is the whole part of the quotient reached and `left` is
what is left over, always less than the number divided by. Each step
doubles what is left over and takes the divisor from it if it will go,
which gives the next digit. After 55 digits there are more than enough,
and `more` says whether anything is still left over.

```spec
define quotient_from(negative: bool, sofar: Count, left: Significand, by: Significand, e: integer) -> Found
  where left < by and (sofar > 0 or left > 0)
  = if length(sofar) >= 55 then nearest(Wide, negative, sofar, e, left != 0)
    else if 2 * left >= by then quotient_from(negative, 2 * sofar + 1, 2 * left - by, by, e - 1)
    else quotient_from(negative, 2 * sofar, 2 * left, by, e - 1)

define quotient(a: Exact, b: Exact) -> Found
  = if b.m == 0 then Fails
    else if a.m == 0 then Is(Num(a.negative != b.negative, 0, 0))
    else quotient_from(a.negative != b.negative, a.m quot b.m, a.m rem b.m, b.m, a.e - b.e)
```

### Square roots

The square root of m times two to an even power is the square root of m
times two to half that power, so an odd power is first made even by
doubling m.

`whole_root` is the largest Integer whose square is not more than its
argument. Further digits are found one at a time. With `sofar` the
root so far and `short` what its square falls short by, the root of four
times as much is twice `sofar`, or one more than that if the square of
one more still fits.

```spec
define whole_root(n: Count) -> integer
  = if n < 2 then n
    else let low = 2 * whole_root(n quot 4) in
         if (low + 1) * (low + 1) <= n then low + 1 else low

define root_from(sofar: Count, short: Count, e: integer) -> Found
  where sofar > 0 and short <= 2 * sofar
  = if length(sofar) >= 55 then nearest(Wide, false, sofar, e, short != 0)
    else if 4 * short >= 4 * sofar + 1 then root_from(2 * sofar + 1, 4 * short - 4 * sofar - 1, e - 1)
    else root_from(2 * sofar, 4 * short, e - 1)

define square_root(a: Exact) -> Found
  = if a.m == 0 then Is(a)
    else if a.negative then Fails
    else let m = if a.e rem 2 == 0 then a.m else 2 * a.m in
         let e = if a.e rem 2 == 0 then a.e else a.e - 1 in
         root_from(whole_root(m), m - whole_root(m) * whole_root(m), e quot 2)
```

### Order

Zero is above every number below zero and below every number above it,
whichever sign bit it has. Of two sizes that are not zero, the one whose
first digit stands for the lower power is the smaller. When both first
digits stand for the same power, the sizes are written to the same
length and compared as Integers.

```spec
define side(d: Exact) -> integer
  = if d.m == 0 then 0 else if d.negative then -1 else 1

define smaller_size(a: Exact, b: Exact) -> bool
  where a.m > 0 and b.m > 0
  = if length(a.m) + a.e != length(b.m) + b.e then length(a.m) + a.e < length(b.m) + b.e
    else a.m * two_to(53 - length(a.m)) < b.m * two_to(53 - length(b.m))

define below(a: Exact, b: Exact) -> bool
  = if side(a) != side(b) then side(a) < side(b)
    else if side(a) == 0 then false
    else if side(a) > 0 then smaller_size(a, b)
    else smaller_size(b, a)
```

### Integers

A size times two to a power that is not below zero is an Integer
already, however long. `raised` writes it out, and this is the one place
where an Integer here passes 62 binary digits.

For a power below zero, the low digits of m are the part after the
point. `trunc` drops them. `floor` goes one further from zero when
there was such a part and the number is below zero, and `ceil` when
there was and it is above. `round` goes one further from zero when the
part is a half or more.

A power below -62 leaves nothing in front of the point, and less than
a half after it.

```spec
term Rise: integer, 0..1100

define raised(m: integer, k: Rise) -> integer
  = if k == 0 then m
    else if k >= 60 then raised(m * 1152921504606846976, k - 60)
    else raised(2 * m, k - 1)

define signed(negative: bool, size: integer) -> integer
  = if negative then -size else size

define whole_part(r: Rounding, d: Exact) -> integer
  = if d.m == 0 then 0
    else if d.e >= 0 then signed(d.negative, raised(d.m, d.e))
    else let whole = if d.e < -62 then 0 else d.m quot two_to(-d.e) in
         let part = d.e < -62 or d.m rem two_to(-d.e) != 0 in
         let half = d.e >= -62 and 2 * (d.m rem two_to(-d.e)) >= two_to(-d.e) in
         if r == Floor and d.negative and part then -whole - 1
         else if r == Ceil and not d.negative and part then whole + 1
         else if r == Round and half then signed(d.negative, whole + 1)
         else signed(d.negative, whole)
```

### Bits

The first of the 64 bits is the sign. The next eleven say which power
of two the first digit of the size stands for, counted from -1023, and
are zero for zero and for a size below 2^-1022. The last 52 are the
digits of the size after its first, or all of its digits, counted in
2^-1074s, when it is below 2^-1022.

An f32 is laid out the same way in 32 bits: one, eight counted from
-127, and 23.

```spec
define double_bits(d: Exact) -> Value
  where d.e >= -1074 and length(d.m) + d.e <= 1024
  = let sign = if d.negative then 2147483648 else 0 in
    let first = length(d.m) + d.e - 1 in
    let field = if d.m == 0 or first < -1022 then 0 else first + 1023 in
    let digits = if d.m == 0 then 0
                 else if first < -1022 then d.m * two_to(d.e + 1074)
                 else d.m * two_to(53 - length(d.m)) - 4503599627370496 in
    Double(sign + field * 1048576 + digits quot 4294967296, digits rem 4294967296)

define single_bits(d: Exact) -> Value
  where d.e >= -149 and length(d.m) <= 24 and length(d.m) + d.e <= 128
  = let sign = if d.negative then 2147483648 else 0 in
    let first = length(d.m) + d.e - 1 in
    if d.m == 0 then Float(sign)
    else if first < -126 then Float(sign + d.m * two_to(d.e + 149))
    else Float(sign + (first + 127) * 8388608 + d.m * two_to(24 - length(d.m)) - 8388608)
```

### The answer

The four arguments travel together as an `Asked`. `worth` gives what an
expression is worth, or says that it meets a fault. The two sides of an
operator are both worked out, the left one first, and a fault in either
is a fault of the whole.

```spec
term Asked: Question(i: Any, j: Any, g: Single, h: Single)

define narrowed(d: Exact) -> Found
  = nearest(Narrow, d.negative, d.m, d.e, false)

define one(u: Unary, a: Exact) -> Found
  = match u
      | Negated -> Is(Num(not a.negative, a.m, a.e))
      | Size    -> Is(Num(false, a.m, a.e))
      | Root    -> square_root(a)
      | Through -> narrowed(a)

define two(o: Binary, a: Exact, b: Exact) -> Found
  = match o
      | Plus  -> total(a, b)
      | Minus -> total(a, Num(not b.negative, b.m, b.e))
      | Times -> product(a, b)
      | Over  -> quotient(a, b)
      | Least -> Is(if below(b, a) then b else a)
      | Most  -> Is(if below(a, b) then b else a)

define worth(e: Expr, q: Asked) -> Found
  = match e
      | I            -> from_sized(q.i)
      | J            -> from_sized(q.j)
      | G            -> Is(widened(q.g))
      | H            -> Is(widened(q.h))
      | Whole(v)     -> Is(Num(false, v, 0))
      | Half(v)      -> Is(Num(false, 2 * v + 1, -1))
      | One(u, a)    -> let Is(x) = worth(a, q) else Fails in
                        one(u, x)
      | Two(o, a, b) -> let Is(x) = worth(a, q) else Fails in
                        let Is(y) = worth(b, q) else Fails in
                        two(o, x, y)

define compared(c: Comparison, a: Exact, b: Exact) -> bool
  = match c
      | Equal   -> not below(a, b) and not below(b, a)
      | Unequal -> below(a, b) or below(b, a)
      | Less    -> below(a, b)
      | AtMost  -> not below(b, a)
      | More    -> below(b, a)
      | AtLeast -> not below(a, b)

define answer(body: Body, q: Asked) -> Outcome
  = match body
      | GiveDouble(a)   -> let Is(x) = worth(a, q) else Fault in
                           Gives(double_bits(x))
      | GiveSingle(a)   -> let Is(x) = worth(a, q) else Fault in
                           let Is(y) = narrowed(x) else Fault in
                           Gives(single_bits(y))
      | GiveFits(a)     -> let Is(x) = worth(a, q) else Fault in
                           Gives(Truth(narrowed(x) != Fails))
      | GiveWhole(r, a) -> let Is(x) = worth(a, q) else Fault in
                           Gives(Number(whole_part(r, x)))
      | GiveCompared(c, a, b)
          -> let Is(x) = worth(a, q) else Fault in
             let Is(y) = worth(b, q) else Fault in
             Gives(Truth(compared(c, x, y)))

requirement double_outcome(body: Body, i: Any, j: Any, g: Single, h: Single) -> Outcome
  = answer(body, Question(i, j, g, h))
```

## Examples: double_outcome

Some f32s by their parts:

```
0.0                           Parts(false, 0, 0)
-0.0                          Parts(true, 0, 0)
1.0                           Parts(false, 127, 0)
1.5                           Parts(false, 127, 4194304)
-2.5                          Parts(true, 128, 2097152)
2^-149, the smallest          Parts(false, 0, 1)
2^-126                        Parts(false, 1, 0)
2^127                         Parts(false, 254, 0)
2^128 - 2^104, the largest    Parts(false, 254, 8388607)
```

From an i64. 3 is `Double(1074266112, 0)`. Every Integer up to 2^53,
which is 9007199254740992, is its own f64. Past it only every second one
is, then every fourth, and one in between goes to the nearer; one
exactly half way goes to the even one. The largest i64 becomes 2^63, and
the smallest is -2^63 already.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(I) | 3 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1074266112, 0)) |
| GiveDouble(I) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(I) | -1 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(3220176896, 0)) |
| GiveDouble(Whole(20)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1077149696, 0)) |
| GiveDouble(I) | 9007199254740992 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267776, 0)) |
| GiveDouble(I) | 9007199254740993 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267776, 0)) |
| GiveDouble(I) | 9007199254740994 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267776, 1)) |
| GiveDouble(I) | 9007199254740995 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267776, 2)) |
| GiveDouble(I) | -9007199254740995 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(3275751424, 2)) |
| GiveDouble(I) | 4611686018427387904 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1137704960, 0)) |
| GiveDouble(I) | 4611686018427388415 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1137704960, 0)) |
| GiveDouble(I) | 4611686018427388416 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1137704960, 0)) |
| GiveDouble(I) | 4611686018427388417 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1137704960, 1)) |
| GiveDouble(I) | 4611686018427389440 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1137704960, 2)) |
| GiveDouble(I) | 9223372036854775807 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1138753536, 0)) |
| GiveDouble(I) | -9223372036854775807 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(3286237184, 0)) |
| GiveDouble(I) | -9223372036854775808 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(3286237184, 0)) |
| GiveDouble(J) | 0 | -9223372036854775808 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(3286237184, 0)) |

From an f32: one, one and a half, a tenth as an f32 holds it, the two
zeros, the largest f32, the smallest above zero, and a number and a half
written out.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(G) | 0 | 0 | Parts(false, 127, 0) | Parts(false, 0, 0) | Gives(Double(1072693248, 0)) |
| GiveDouble(G) | 0 | 0 | Parts(false, 127, 4194304) | Parts(false, 0, 0) | Gives(Double(1073217536, 0)) |
| GiveDouble(G) | 0 | 0 | Parts(false, 123, 5033165) | Parts(false, 0, 0) | Gives(Double(1069128089, 2684354560)) |
| GiveDouble(G) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(G) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(G) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 0, 0) | Gives(Double(1206910975, 3758096384)) |
| GiveDouble(G) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Double(916455424, 0)) |
| GiveDouble(G) | 0 | 0 | Parts(false, 1, 0) | Parts(false, 0, 0) | Gives(Double(940572672, 0)) |
| GiveDouble(H) | 0 | 0 | Parts(false, 0, 0) | Parts(true, 128, 2097152) | Gives(Double(3221487616, 0)) |
| GiveDouble(Half(2)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1074003968, 0)) |
| GiveDouble(Half(0)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1071644672, 0)) |

Arithmetic that comes out exactly: a half and a half, 7 times 2.5, 3
less 20.5, 20 over 8, the square root of 16 and of 2.25.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(Two(Plus, Half(0), Half(0))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1072693248, 0)) |
| GiveDouble(Two(Times, Whole(7), Half(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1076985856, 0)) |
| GiveDouble(Two(Minus, Whole(3), Half(20))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(3224469504, 0)) |
| GiveDouble(Two(Over, Whole(20), Whole(8))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1074003968, 0)) |
| GiveDouble(One(Root, Whole(16))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1074790400, 0)) |
| GiveDouble(One(Root, Two(Times, Half(1), Half(1)))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1073217536, 0)) |
| GiveDouble(Two(Times, I, J)) | 94906265 | 94906265 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267775, 4176476529)) |

Arithmetic that has to be rounded: 1 over 3, 2 over 3, 1 over 10, a
tenth and two tenths, which is not three tenths, and the square roots of
2 and of 3. Then 2^53 and 1, which is half way between two f64s and goes
down to the even one; 2^53 + 2 and 1, which is half way and goes up; and
products and a quotient of numbers too long to come out exactly. In the
last four rows g is 2^53 + 2^30, then 2^54 + 2^31, then 2^54 twice.
Adding one to the first is half way and stays; to the second it is less
than half way. 2^54 less one is half way and goes back up to 2^54, and so
does 2^54 less very little.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(Two(Over, Whole(1), Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1070945621, 1431655765)) |
| GiveDouble(Two(Over, Whole(2), Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1071994197, 1431655765)) |
| GiveDouble(Two(Over, Whole(1), Whole(10))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1069128089, 2576980378)) |
| GiveDouble(Two(Plus, Two(Over, Whole(1), Whole(10)), Two(Over, Whole(2), Whole(10)))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1070805811, 858993460)) |
| GiveDouble(Two(Over, Whole(3), Whole(10))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1070805811, 858993459)) |
| GiveDouble(One(Root, Whole(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1073127582, 1719614413)) |
| GiveDouble(One(Root, Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1073460858, 3898100906)) |
| GiveDouble(Two(Plus, I, Whole(1))) | 9007199254740992 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267776, 0)) |
| GiveDouble(Two(Plus, I, Whole(1))) | 9007199254740994 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267776, 2)) |
| GiveDouble(Two(Minus, I, Half(0))) | 9007199254740992 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1128267776, 0)) |
| GiveDouble(Two(Times, I, J)) | 3037000500 | 3037000500 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1138753536, 71032)) |
| GiveDouble(Two(Times, I, J)) | 9007199254740991 | 9007199254740991 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1183842303, 4294967294)) |
| GiveDouble(Two(Over, I, J)) | 9007199254740991 | 9007199254740989 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1072693248, 1)) |
| GiveDouble(Two(Plus, G, H)) | 0 | 0 | Parts(false, 180, 1) | Parts(false, 127, 0) | Gives(Double(1128267776, 536870912)) |
| GiveDouble(Two(Plus, G, H)) | 0 | 0 | Parts(false, 181, 1) | Parts(false, 127, 0) | Gives(Double(1129316352, 536870912)) |
| GiveDouble(Two(Minus, G, H)) | 0 | 0 | Parts(false, 181, 0) | Parts(false, 127, 0) | Gives(Double(1129316352, 0)) |
| GiveDouble(Two(Minus, G, H)) | 0 | 0 | Parts(false, 181, 0) | Parts(false, 60, 0) | Gives(Double(1129316352, 0)) |

Zeros and their signs: nothing less nothing, minus nothing and minus
nothing, minus nothing and nothing, a number less itself, nothing times
minus one, nothing over minus three, minus nothing times minus nothing,
and the square root of minus nothing.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(Two(Minus, Whole(0), Whole(0))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(Two(Plus, G, G)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(Two(Plus, G, H)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(Two(Minus, G, H)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(Two(Minus, G, G)) | 0 | 0 | Parts(false, 123, 5033165) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(Two(Plus, One(Negated, G), G)) | 0 | 0 | Parts(false, 123, 5033165) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(Two(Times, Whole(0), I)) | -1 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(Two(Over, Whole(0), I)) | -3 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(Two(Times, G, G)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(One(Root, G)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(One(Negated, Whole(0))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(One(Negated, One(Negated, Whole(0)))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(One(Size, G)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(One(Size, I)) | -3 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1074266112, 0)) |

The smaller and the larger of two. Of the two zeros, the first.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(Two(Least, I, J)) | 3 | -4 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(3222274048, 0)) |
| GiveDouble(Two(Most, I, J)) | 3 | -4 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1074266112, 0)) |
| GiveDouble(Two(Least, G, H)) | 0 | 0 | Parts(false, 0, 0) | Parts(true, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(Two(Least, G, H)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(Two(Most, G, H)) | 0 | 0 | Parts(false, 0, 0) | Parts(true, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(Two(Most, G, H)) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |

Too large is a fault, and so are dividing by zero and the square root
of a number below zero. Here g is 2^127, so its square is 2^254, and
squaring that twice more gives 2^1016, which an f64 holds, as it holds
twice that. 2^1016 times 2^254 it does not hold, above zero or below,
nor 2^1016 over 2^-596.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(Two(Times, G, G)) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Gives(Double(1339031552, 0)) |
| GiveDouble(Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G)))) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Gives(Double(2138046464, 0)) |
| GiveDouble(Two(Times, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G))), Two(Times, G, G))) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(Two(Plus, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G))), Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G))))) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Gives(Double(2139095040, 0)) |
| GiveDouble(Two(Times, One(Negated, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G)))), Two(Times, G, G))) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(Two(Over, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G))), Two(Times, Two(Times, H, H), Two(Times, H, H)))) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 1) | Fault |
| GiveDouble(Two(Over, Whole(1), Whole(0))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(Two(Over, Whole(0), Whole(0))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(Two(Over, I, G)) | 5 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(One(Root, I)) | -4 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(One(Root, One(Negated, G))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Fault |
| GiveDouble(Two(Least, Whole(1), Two(Over, Whole(1), Whole(0)))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |
| GiveCompared(Less, Whole(1), Two(Over, Whole(1), Whole(0))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |
| GiveFits(One(Root, I)) | -4 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |
| GiveWhole(Floor, Two(Over, I, Whole(0))) | 1 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |

Too small is not a fault. Here g is 2^-149, the smallest f32 above zero.
Its fourth power is 2^-596. Its seventh is 2^-1043, below 2^-1022, and
is held as 2^31 of the smallest f64, 2^-1074. Its eighth is less than
half of that smallest f64 and is zero, with the sign it would have had.
The seventh power times 2^-31 is the smallest f64 itself, and times one
and a half that it is half way between one and two of them and goes to
two. One of them over two is half way to zero and goes there; three of
them over two go to two.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveDouble(Two(Times, Two(Times, G, G), Two(Times, G, G))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Double(447741952, 0)) |
| GiveDouble(Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), G))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Double(0, 2147483648)) |
| GiveDouble(Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G)))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Double(0, 0)) |
| GiveDouble(One(Negated, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), Two(Times, G, G))))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Double(2147483648, 0)) |
| GiveDouble(Two(Times, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), G)), H)) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 96, 0) | Gives(Double(0, 1)) |
| GiveDouble(Two(Times, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), G)), H)) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 96, 4194304) | Gives(Double(0, 2)) |
| GiveDouble(Two(Over, Two(Times, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), G)), H), Whole(2))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 96, 0) | Gives(Double(0, 0)) |
| GiveDouble(Two(Over, Two(Times, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), G)), H), Whole(2))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 97, 4194304) | Gives(Double(0, 2)) |
| GiveDouble(One(Root, Two(Times, Two(Times, Two(Times, G, G), Two(Times, G, G)), Two(Times, Two(Times, G, G), G)))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Double(525770910, 1719614413)) |

The nearest f32. 16777217 is half way between two f32s and goes to the
even one, 16777216, which is `Float(1266679808)`; 16777219 goes up to
16777220. A third is rounded once as an f64 and again as an f32. One and
2^-24 is half way to the next f32 after one, and goes back to one; a
little less does too, and a little more goes up. The last row is rounded
twice as well: 2^60 + 2^36 + 1 is first the f64
2^60 + 2^36, and that is half way between two f32s and goes down to
2^60, though the i64 itself was nearer the f32 above.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveSingle(I) | 16777216 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1266679808)) |
| GiveSingle(I) | 16777217 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1266679808)) |
| GiveSingle(I) | 16777218 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1266679809)) |
| GiveSingle(I) | 16777219 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1266679810)) |
| GiveSingle(I) | -16777219 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(3414163458)) |
| GiveSingle(G) | 0 | 0 | Parts(false, 123, 5033165) | Parts(false, 0, 0) | Gives(Float(1036831949)) |
| GiveSingle(G) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Float(2147483648)) |
| GiveSingle(Two(Over, Whole(1), Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1051372203)) |
| GiveSingle(Two(Over, Whole(1), Whole(10))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1036831949)) |
| GiveSingle(Two(Plus, G, H)) | 0 | 0 | Parts(false, 127, 0) | Parts(false, 102, 8388607) | Gives(Float(1065353216)) |
| GiveSingle(Two(Plus, G, H)) | 0 | 0 | Parts(false, 127, 0) | Parts(false, 103, 0) | Gives(Float(1065353216)) |
| GiveSingle(Two(Plus, G, H)) | 0 | 0 | Parts(false, 127, 0) | Parts(false, 103, 1) | Gives(Float(1065353217)) |
| GiveSingle(One(Root, Whole(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1068827891)) |
| GiveSingle(I) | 1152921573326323713 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Float(1568669696)) |

An f32 too small to hold in full. Here g is 2^-149, or three of them.
Half of one is half way to zero and goes there. Half of three goes to
two, and a quarter of three to one. The square of 2^-149 is zero, and
with a minus sign it is zero with its sign bit set.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveSingle(Two(Over, G, Whole(2))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Float(0)) |
| GiveSingle(Two(Over, G, Whole(2))) | 0 | 0 | Parts(false, 0, 3) | Parts(false, 0, 0) | Gives(Float(2)) |
| GiveSingle(Two(Over, G, Whole(4))) | 0 | 0 | Parts(false, 0, 3) | Parts(false, 0, 0) | Gives(Float(1)) |
| GiveSingle(Two(Times, G, Half(0))) | 0 | 0 | Parts(false, 1, 1) | Parts(false, 0, 0) | Gives(Float(4194304)) |
| GiveSingle(Two(Times, G, Half(0))) | 0 | 0 | Parts(false, 1, 3) | Parts(false, 0, 0) | Gives(Float(4194306)) |
| GiveSingle(Two(Times, G, G)) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Float(0)) |
| GiveSingle(One(Negated, Two(Times, G, G))) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Float(2147483648)) |
| GiveFits(Two(Times, G, G)) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Truth(true)) |

An f64 too large for an f32. The largest f32 is 2^128 less 2^104. Here g
is that, and h is 2^103 or just under. The largest and 2^103 are half
way to 2^128, which is the even one, so there is no nearest f32.
Anything less has one, the largest.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveFits(G) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveFits(Two(Plus, G, H)) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 230, 0) | Gives(Truth(false)) |
| GiveSingle(Two(Plus, G, H)) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 230, 0) | Fault |
| GiveFits(Two(Plus, G, H)) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 229, 8388607) | Gives(Truth(true)) |
| GiveSingle(Two(Plus, G, H)) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 229, 8388607) | Gives(Float(2139095039)) |
| GiveFits(Two(Minus, H, G)) | 0 | 0 | Parts(false, 254, 8388607) | Parts(true, 230, 0) | Gives(Truth(false)) |
| GiveSingle(Two(Minus, H, G)) | 0 | 0 | Parts(false, 254, 8388607) | Parts(true, 229, 8388607) | Gives(Float(4286578687)) |
| GiveFits(Two(Times, G, G)) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Gives(Truth(false)) |
| GiveSingle(Two(Times, G, G)) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(One(Through, Two(Times, G, G))) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Fault |
| GiveDouble(One(Through, Two(Over, Whole(1), Whole(3)))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Double(1070945621, 1610612736)) |
| GiveDouble(One(Through, G)) | 0 | 0 | Parts(false, 123, 5033165) | Parts(false, 0, 0) | Gives(Double(1069128089, 2684354560)) |
| GiveFits(I) | 9223372036854775807 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |

The Integer next to an f64: of 2.5, of minus 2.5, of 7 over 2, of
numbers with nothing after the point, and of the smallest f32 either
side of zero.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveWhole(Floor, Half(2)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(2)) |
| GiveWhole(Ceil, Half(2)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(3)) |
| GiveWhole(Trunc, Half(2)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(2)) |
| GiveWhole(Floor, One(Negated, Half(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-3)) |
| GiveWhole(Ceil, One(Negated, Half(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-2)) |
| GiveWhole(Trunc, One(Negated, Half(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-2)) |
| GiveWhole(Floor, Two(Over, Whole(7), Whole(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(3)) |
| GiveWhole(Floor, I) | -7 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-7)) |
| GiveWhole(Ceil, I) | -7 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-7)) |
| GiveWhole(Trunc, I) | 9007199254740993 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(9007199254740992)) |
| GiveWhole(Floor, G) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Ceil, G) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 0, 0) | Gives(Number(1)) |
| GiveWhole(Floor, G) | 0 | 0 | Parts(true, 0, 1) | Parts(false, 0, 0) | Gives(Number(-1)) |
| GiveWhole(Ceil, G) | 0 | 0 | Parts(true, 0, 1) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Trunc, G) | 0 | 0 | Parts(true, 0, 1) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Floor, G) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Ceil, Two(Over, Whole(1), Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(1)) |
| GiveWhole(Floor, Two(Minus, I, Half(0))) | 4503599627370496 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(4503599627370495)) |

The nearest Integer. A half goes away from zero, either side of it. A
third goes to zero and two thirds to one. In the sixth row g is 2^-54,
and a half less that is the largest f64 below a half: it goes to zero,
though adding a half to it and rounding down would give one. 2^52 less a
half is the largest f64 that is not an Integer, and goes up to 2^52.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveWhole(Round, Half(2)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(3)) |
| GiveWhole(Round, One(Negated, Half(2))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-3)) |
| GiveWhole(Round, Half(0)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(1)) |
| GiveWhole(Round, One(Negated, Half(0))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-1)) |
| GiveWhole(Round, Half(3)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(4)) |
| GiveWhole(Round, Two(Minus, Half(0), G)) | 0 | 0 | Parts(false, 73, 0) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Round, Two(Over, Whole(1), Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Round, Two(Over, Whole(2), Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(1)) |
| GiveWhole(Round, Two(Over, Whole(7), Whole(3))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(2)) |
| GiveWhole(Round, I) | -7 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-7)) |
| GiveWhole(Round, G) | 0 | 0 | Parts(true, 0, 1) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Round, G) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Number(0)) |
| GiveWhole(Round, Two(Minus, I, Half(0))) | 4503599627370496 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(4503599627370496)) |
| GiveWhole(Round, Two(Minus, Half(0), I)) | 4503599627370496 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-4503599627370496)) |

The Integer is of any size, so none of these is a fault. Here g is
2^62, then 2^63, then the f32 just below 2^63, then the f32 just past
-2^63. The largest i64 is 2^63 as an f64, which no i64 is. -2^63 is the
smallest i64, and half less than it is -2^63 again as an f64. The
largest f32 is an Integer of 39 digits, and 2^508 one of 153. Only a
fault inside is a fault.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveWhole(Floor, G) | 0 | 0 | Parts(false, 189, 0) | Parts(false, 0, 0) | Gives(Number(4611686018427387904)) |
| GiveWhole(Floor, G) | 0 | 0 | Parts(false, 190, 0) | Parts(false, 0, 0) | Gives(Number(9223372036854775808)) |
| GiveWhole(Ceil, G) | 0 | 0 | Parts(false, 189, 8388607) | Parts(false, 0, 0) | Gives(Number(9223371487098961920)) |
| GiveWhole(Trunc, G) | 0 | 0 | Parts(true, 190, 1) | Parts(false, 0, 0) | Gives(Number(-9223373136366403584)) |
| GiveWhole(Trunc, I) | 9223372036854775807 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(9223372036854775808)) |
| GiveWhole(Trunc, I) | 9223372036854775295 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(9223372036854774784)) |
| GiveWhole(Floor, I) | -9223372036854775807 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-9223372036854775808)) |
| GiveWhole(Floor, I) | -9223372036854775808 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Number(-9223372036854775808)) |
| GiveWhole(Trunc, G) | 0 | 0 | Parts(true, 190, 0) | Parts(false, 0, 0) | Gives(Number(-9223372036854775808)) |
| GiveWhole(Ceil, Two(Minus, G, Half(0))) | 0 | 0 | Parts(true, 190, 0) | Parts(false, 0, 0) | Gives(Number(-9223372036854775808)) |
| GiveWhole(Floor, G) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 0, 0) | Gives(Number(340282346638528859811704183484516925440)) |
| GiveWhole(Round, One(Negated, G)) | 0 | 0 | Parts(false, 254, 8388607) | Parts(false, 0, 0) | Gives(Number(-340282346638528859811704183484516925440)) |
| GiveWhole(Ceil, Two(Times, Two(Times, G, G), Two(Times, G, G))) | 0 | 0 | Parts(false, 254, 0) | Parts(false, 0, 0) | Gives(Number(837987995621412318723376562387865382967460363787024586107722590232610251879596686050117143635431464230626991136655378178359617675746660621652103062880256)) |
| GiveWhole(Round, One(Root, I)) | -4 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Fault |

Two f64s compared. A third as an f64 is a little less than a third as
an f32. 2^53 and 2^53 + 1 are the same f64. The two zeros are equal.

| body | i | j | g | h | result |
|---|---|---|---|---|---|
| GiveCompared(Less, I, J) | 3 | 4 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Less, I, J) | 4 | 4 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(false)) |
| GiveCompared(AtMost, I, J) | 4 | 4 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(More, I, J) | -3 | -4 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(AtLeast, I, J) | -5 | -4 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(false)) |
| GiveCompared(Less, Two(Over, Whole(1), Whole(3)), G) | 0 | 0 | Parts(false, 125, 2796203) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Equal, Two(Over, Whole(1), Whole(3)), G) | 0 | 0 | Parts(false, 125, 2796203) | Parts(false, 0, 0) | Gives(Truth(false)) |
| GiveCompared(Equal, Two(Over, Whole(1), Whole(2)), Half(0)) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Equal, I, J) | 9007199254740992 | 9007199254740993 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Unequal, I, J) | 9007199254740992 | 9007199254740994 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Equal, G, H) | 0 | 0 | Parts(false, 0, 0) | Parts(true, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Less, G, H) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Truth(false)) |
| GiveCompared(AtLeast, G, H) | 0 | 0 | Parts(true, 0, 0) | Parts(false, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Less, G, H) | 0 | 0 | Parts(true, 0, 1) | Parts(true, 0, 0) | Gives(Truth(true)) |
| GiveCompared(Less, G, H) | 0 | 0 | Parts(false, 0, 1) | Parts(false, 1, 0) | Gives(Truth(true)) |
| GiveCompared(More, Two(Times, G, G), Two(Times, H, H)) | 0 | 0 | Parts(false, 0, 1) | Parts(true, 0, 1) | Gives(Truth(false)) |
| GiveCompared(Equal, Two(Plus, Two(Over, Whole(1), Whole(10)), Two(Over, Whole(2), Whole(10))), Two(Over, Whole(3), Whole(10))) | 0 | 0 | Parts(false, 0, 0) | Parts(false, 0, 0) | Gives(Truth(false)) |

## What always holds

An f32 made into an f64 and back is the f32 it was, bit for bit.

```spec
define bits_of_parts(x: Single) -> integer
  = (if x.negative then 2147483648 else 0) + x.exponent * 8388608 + x.fraction

property for all g: Single:
  double_outcome(GiveSingle(G), 0, 0, g, g) == Gives(Float(bits_of_parts(g)))
```

An Integer from -2^53 to 2^53 made into an f64 is that Integer, so all
four ways of asking for an Integer give it back.

```spec
term Held: i64, -9007199254740992..9007199254740992

property for all i: Held:
  double_outcome(GiveWhole(Floor, I), i, 0, Parts(false, 0, 0), Parts(false, 0, 0)) == Gives(Number(i))
  and double_outcome(GiveWhole(Ceil, I), i, 0, Parts(false, 0, 0), Parts(false, 0, 0)) == Gives(Number(i))
  and double_outcome(GiveWhole(Trunc, I), i, 0, Parts(false, 0, 0), Parts(false, 0, 0)) == Gives(Number(i))
  and double_outcome(GiveWhole(Round, I), i, 0, Parts(false, 0, 0), Parts(false, 0, 0)) == Gives(Number(i))
```

Rounding an f64 that came from an i64 and an f32 is never a fault,
whatever the two are. The Integer at or below is never above the Integer
at or above, the two are at most one apart, and the other two lie
between them.

```spec
define whole_of(r: Rounding, i: Any, g: Single) -> integer
  = match double_outcome(GiveWhole(r, Two(Plus, I, G)), i, 0, g, g)
      | Gives(Number(n)) -> n
      | else             -> 0

property for all r: Rounding, i: Any, g: Single:
  double_outcome(GiveWhole(r, Two(Plus, I, G)), i, 0, g, g) != Fault

property for all i: Any, g: Single:
  whole_of(Floor, i, g) <= whole_of(Trunc, i, g) and whole_of(Trunc, i, g) <= whole_of(Ceil, i, g)
  and whole_of(Floor, i, g) <= whole_of(Round, i, g) and whole_of(Round, i, g) <= whole_of(Ceil, i, g)
  and whole_of(Ceil, i, g) - whole_of(Floor, i, g) <= 1
```

The order of a sum or of a product does not matter. A number less
itself is plain zero. Halving an f32 and doubling it again changes
nothing, since an f64 has the room.

```spec
property for all i: Any, g: Single:
  double_outcome(GiveDouble(Two(Plus, I, G)), i, 0, g, g) == double_outcome(GiveDouble(Two(Plus, G, I)), i, 0, g, g)
  and double_outcome(GiveDouble(Two(Times, I, G)), i, 0, g, g) == double_outcome(GiveDouble(Two(Times, G, I)), i, 0, g, g)

property for all g: Single:
  double_outcome(GiveDouble(Two(Minus, G, G)), 0, 0, g, g) == Gives(Double(0, 0))
  and double_outcome(GiveDouble(Two(Times, Two(Over, G, Whole(2)), Whole(2))), 0, 0, g, g)
      == double_outcome(GiveDouble(G), 0, 0, g, g)
```

The f32 nearest to an f64 is asked for without a fault exactly when
there is one. The product of two f32s is always an f64, but not always
near any f32.

```spec
property for all g: Single, h: Single:
  (double_outcome(GiveFits(Two(Times, G, H)), 0, 0, g, h) == Gives(Truth(false)))
  == (double_outcome(GiveSingle(Two(Times, G, H)), 0, 0, g, h) == Fault)
```

The square root of an Integer squared is that Integer without its sign,
as long as the square is short enough to be held exactly.

```spec
term Modest: i64, -67108864..67108864

property for all i: Modest:
  double_outcome(GiveWhole(Floor, One(Root, Two(Times, I, I))), i, 0, Parts(false, 0, 0), Parts(false, 0, 0))
  == Gives(Number(abs(i)))
```

## What the checker accepts

The trees above hold only what is sound. What else the checker accepts,
and what it refuses, is listed one by one. Each `Trial` is a spec of one
or two lines, which `double_trial` spells out, and `double_accepted`
says whether the checker accepts it. The tool is given those lines as a
whole spec and asked only whether it is one.

The rules are those of the numbers file, said here for an f64:

- The word f64 is a type wherever a type may be written: for a parameter
  and a result, of a definition and of a requirement, for a term, for
  the items of a list and for a value a case carries.
- `+`, `-`, `*` and `/` take two f64s and give an f64. The comparisons
  take two f64s and give a bool, `==` and `!=` among them. A minus sign
  in front of an f64 gives an f64. The four words for division that
  rounds take Integers only, so none takes an f64.
- The name f64 takes one number of any type: an i64, an Integer, an f32,
  a Real, or an f64, which it gives back. It takes a text too, as the
  conversions file says. It does not take a bool, or two values.
- The name f32 takes an f64, and an f32 as well.
- An f32 may be used where an f64 is needed, and an f64 where a Real is.
  Nothing else becomes an f64 by itself: a Real, an Integer and an i64
  are each refused where an f64 is needed, and an f64 where an f32 is.
  The name of the type is written.
- A written number takes on the type f64 when it meets one and an f64
  holds it: any number written with a point, and an Integer that an f64
  is equal to. So for an f64 d, `d + 1.5` and `d * 2` are a sum and a
  product of f64s, and 1.5 or 2 may be given where an f64 is the result.
  9007199254740993 has no f64 equal to it. It stays an Integer, and is
  refused as an f64 result.
- An f64 beside an f32 is an f64. An f64 beside an Integer, of a plain
  type or a sized one, is a Real, as it is beside a plain Real. The
  checker accepts it as a Real and refuses it as an f64.
- An f64 is compared with an f32, with an Integer and with a written
  number. `==` and `!=` are refused only beside a plain Real.
- `abs`, `min` and `max` take f64s and give an f64, and so do `min` and
  `max` of an f64 and an f32. `sqrt` gives an f64 for an f64, an f32 for
  an f32, and a Real for an Integer.
- `floor`, `ceil`, `trunc` and `round` take an f64 and give an Integer.
  It is a plain one, so it is refused as an i64 until that is written.
  The name of a sized type for an Integer is not written over an f64.
- The name for text takes an f64.
- A term may be an f64 with a range. The two ends are written numbers,
  with a point or without.
- A written number may not stand in a pattern where the value is an
  f64, with a point or without.
- The older function that made an f64 is no longer built in. Using its
  name is refused like any unknown name, and a spec may define its own.
  The name of the type is taken: no definition may be called f64.

```spec
term Trial:
  | Arithmetic
  | Compared
  | MinusInFront
  | FromSized
  | FromInteger
  | FromSingle
  | FromReal
  | FromDouble
  | FromText
  | FromNumbers
  | FromSingleTerm
  | BackToSingle
  | SingleFromSingle
  | AsksWhetherItFits
  | AbsMinMaxRoot
  | RootOfSingle
  | Roundings
  | RoundedToSized
  | WrittenOut
  | PlainTerm
  | RangedTerm
  | RangeOfIntegers
  | InRequirement
  | InList
  | InCase
  | NamedInPattern
  | WrittenAsDouble
  | WrittenIntegerAsDouble
  | SingleAsDouble
  | DoubleAsReal
  | BesideWritten
  | BesideWrittenInteger
  | BesideSingle
  | BesideInteger
  | BesideSized
  | ComparedWithSingle
  | ComparedWithWritten
  | ComparedWithInteger
  | EqualToSingle
  | EqualToInteger
  | MinOfDoubleAndSingle
  | OwnOldName
  | BesideIntegerAsDouble
  | BesideSizedAsDouble
  | BesideLongWritten
  | BesideSingleAsSingle
  | LongWrittenAsDouble
  | DoubleAsSingle
  | SizedAsDouble
  | IntegerAsDouble
  | RealAsDouble
  | RootOfIntegerAsDouble
  | RootAsSingle
  | EqualToReal
  | Remainder
  | RoundedAsSized
  | SizedOverDouble
  | MakeFromBool
  | MakeFromTwo
  | RealInPattern
  | IntegerInPattern
  | OldName
  | TypeTaken

requirement double_trial(trial: Trial) -> text
  = match trial
      | Arithmetic             -> "define h(a: f64, b: f64) -> f64 = a + b - a * b / a\n"
      | Compared               -> "define h(a: f64, b: f64) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b\n"
      | MinusInFront           -> "define h(a: f64) -> f64 = -a\n"
      | FromSized              -> "define h(i: i64) -> f64 = f64(i)\n"
      | FromInteger            -> "define h(n: integer) -> f64 = f64(n)\n"
      | FromSingle             -> "define h(x: f32) -> f64 = f64(x)\n"
      | FromReal               -> "define h(x: real) -> f64 = f64(x)\n"
      | FromDouble             -> "define h(a: f64) -> f64 = f64(a)\n"
      | FromText               -> "define h(t: text) -> f64 = f64(t)\n"
      | FromNumbers            -> "define h() -> f64 = f64(1.5) + f64(2)\n"
      | FromSingleTerm         -> "term Force: f32, 0.0..9.0\ndefine h(x: Force) -> f64 = f64(x)\n"
      | BackToSingle           -> "define h(a: f64) -> f32 = f32(a) + 1.0\n"
      | SingleFromSingle       -> "define h(x: f32) -> f32 = f32(x)\n"
      | AsksWhetherItFits      -> "define h(a: f64) -> bool = abs(a) < f64(340282356779733661637539395458142568448)\n"
      | AbsMinMaxRoot          -> "define h(a: f64, b: f64) -> f64 = abs(min(a, max(a, sqrt(b))))\n"
      | RootOfSingle           -> "define h(x: f32) -> f32 = sqrt(x)\n"
      | Roundings              -> "define h(a: f64) -> integer = floor(a) + ceil(a) + trunc(a) + round(a)\n"
      | RoundedToSized         -> "define h(a: f64) -> i64 = i64(floor(a))\n"
      | WrittenOut             -> "define h(a: f64) -> text = text(a)\n"
      | PlainTerm              -> "term Ratio: f64\ndefine h(r: Ratio) -> f64 = r * r\n"
      | RangedTerm             -> "term Ratio: f64, 0.0..1.5\ndefine h(r: Ratio) -> f64 = r + f64(1)\n"
      | RangeOfIntegers        -> "term Ratio: f64, 0..1\ndefine h(r: Ratio) -> f64 = r\n"
      | InRequirement          -> "requirement h(a: f64) -> f64 = a\n"
      | InList                 -> "define h(l: list of f64) -> f64 = at(l, 0) + at([f64(1)], 0)\n"
      | InCase                 -> "term Pair: Both(a: f64, b: f64)\ndefine h(p: Pair) -> f64 = p.a * p.b\n"
      | NamedInPattern         -> "term Box: Holds(f64)\ndefine h(b: Box) -> f64 = match b | Holds(d) -> d\n"
      | WrittenAsDouble        -> "define h() -> f64 = 1.5\n"
      | WrittenIntegerAsDouble -> "define h() -> f64 = 2\n"
      | SingleAsDouble         -> "define h(x: f32) -> f64 = x\n"
      | DoubleAsReal           -> "define h(a: f64) -> real = a\n"
      | BesideWritten          -> "define h(a: f64) -> f64 = a + 1.5\n"
      | BesideWrittenInteger   -> "define h(a: f64) -> f64 = a * 2\n"
      | BesideSingle           -> "define h(a: f64, x: f32) -> f64 = a + x\n"
      | BesideInteger          -> "define h(a: f64, n: integer) -> real = a + n\n"
      | BesideSized            -> "define h(a: f64, i: i64) -> real = a + i\n"
      | ComparedWithSingle     -> "define h(a: f64, x: f32) -> bool = a < x\n"
      | ComparedWithWritten    -> "define h(a: f64) -> bool = a < 0.0\n"
      | ComparedWithInteger    -> "define h(a: f64, n: integer) -> bool = a < n\n"
      | EqualToSingle          -> "define h(a: f64, x: f32) -> bool = a == x\n"
      | EqualToInteger         -> "define h(a: f64, n: integer) -> bool = a == n\n"
      | MinOfDoubleAndSingle   -> "define h(a: f64, x: f32) -> f64 = min(a, x)\n"
      | OwnOldName             -> "define to_f64(i: i64) -> f64 = f64(i)\ndefine h(i: i64) -> f64 = to_f64(i)\n"
      | BesideIntegerAsDouble  -> "define h(a: f64, n: integer) -> f64 = a + n\n"
      | BesideSizedAsDouble    -> "define h(a: f64, i: i64) -> f64 = a + i\n"
      | BesideLongWritten      -> "define h(a: f64) -> f64 = a + 9007199254740993\n"
      | BesideSingleAsSingle   -> "define h(a: f64, x: f32) -> f32 = a + x\n"
      | LongWrittenAsDouble    -> "define h() -> f64 = 9007199254740993\n"
      | DoubleAsSingle         -> "define h(a: f64) -> f32 = a\n"
      | SizedAsDouble          -> "define h(i: i64) -> f64 = i\n"
      | IntegerAsDouble        -> "define h(n: integer) -> f64 = n\n"
      | RealAsDouble           -> "define h(x: real) -> f64 = x\n"
      | RootOfIntegerAsDouble  -> "define h(n: integer) -> f64 = sqrt(n)\n"
      | RootAsSingle           -> "define h(a: f64) -> f32 = sqrt(a)\n"
      | EqualToReal            -> "define h(a: f64, x: real) -> bool = a == x\n"
      | Remainder              -> "define h(a: f64, b: f64) -> f64 = a rem b\n"
      | RoundedAsSized         -> "define h(a: f64) -> i64 = floor(a)\n"
      | SizedOverDouble        -> "define h(a: f64) -> i64 = i64(a)\n"
      | MakeFromBool           -> "define h(c: bool) -> f64 = f64(c)\n"
      | MakeFromTwo            -> "define h(i: i64) -> f64 = f64(i, i)\n"
      | RealInPattern          -> "term Box: Holds(f64)\ndefine h(b: Box) -> integer = match b | Holds(1.5) -> 1 | else -> 2\n"
      | IntegerInPattern       -> "term Box: Holds(f64)\ndefine h(b: Box) -> integer = match b | Holds(1) -> 1 | else -> 2\n"
      | OldName                -> "define h(i: i64) -> f64 = to_f64(i)\n"
      | TypeTaken              -> "define f64(i: i64) -> i64 = i\n"

requirement double_accepted(trial: Trial) -> bool
  = match trial
      | Arithmetic | Compared | MinusInFront | FromSized -> true
      | FromInteger | FromSingle | FromReal | FromDouble -> true
      | FromText | FromNumbers | FromSingleTerm | BackToSingle -> true
      | SingleFromSingle | AsksWhetherItFits | AbsMinMaxRoot | RootOfSingle -> true
      | Roundings | RoundedToSized | WrittenOut | PlainTerm -> true
      | RangedTerm | RangeOfIntegers | InRequirement | InList -> true
      | InCase | NamedInPattern | WrittenAsDouble | WrittenIntegerAsDouble -> true
      | SingleAsDouble | DoubleAsReal | BesideWritten | BesideWrittenInteger -> true
      | BesideSingle | BesideInteger | BesideSized | ComparedWithSingle -> true
      | ComparedWithWritten | ComparedWithInteger | EqualToSingle | EqualToInteger -> true
      | MinOfDoubleAndSingle | OwnOldName -> true
      | else -> false
```

## Examples: double_accepted

| trial | result |
|---|---|
| Arithmetic | true |
| FromSized | true |
| FromInteger | true |
| FromSingle | true |
| FromDouble | true |
| BackToSingle | true |
| SingleFromSingle | true |
| AsksWhetherItFits | true |
| Roundings | true |
| RoundedToSized | true |
| WrittenOut | true |
| RangedTerm | true |
| RangeOfIntegers | true |
| InRequirement | true |
| WrittenAsDouble | true |
| SingleAsDouble | true |
| BesideWritten | true |
| BesideWrittenInteger | true |
| BesideSingle | true |
| BesideInteger | true |
| ComparedWithWritten | true |
| EqualToSingle | true |
| EqualToInteger | true |
| OwnOldName | true |
| BesideIntegerAsDouble | false |
| BesideSizedAsDouble | false |
| BesideLongWritten | false |
| BesideSingleAsSingle | false |
| LongWrittenAsDouble | false |
| DoubleAsSingle | false |
| SizedAsDouble | false |
| RealAsDouble | false |
| RootOfIntegerAsDouble | false |
| EqualToReal | false |
| Remainder | false |
| RoundedAsSized | false |
| SizedOverDouble | false |
| MakeFromBool | false |
| RealInPattern | false |
| IntegerInPattern | false |
| OldName | false |
| TypeTaken | false |

## Terms, and what implementations are sent

A term may be an f64, with or without a range:

```
term Ratio: f64
term Share: f64, 0.0..1.0
```

Each end of the range is the f64 nearest to what was written. An
argument outside the range is rejected.

An f64 goes to an implementation, and comes back, as its raw 64 bits in
hex, sixteen digits, in an object with one key, so that no number parser
can alter it:

```
{"f64": "0x3ff8000000000000"}
```

That is one and a half. An f32 is sent the same way in eight digits.

An i64 and an Integer are sent as a JSON number when within 2^53 of
zero, and as their digits in a JSON string otherwise:

```
42
"9223372036854775807"
```

So the two i64s of a question here arrive either way, and the Integer
that `GiveWhole` answers goes back either way.

For an f64, generated inputs are numbers with nothing after the point,
those and a half, the ends of the range when there is one, and numbers
spread between. Some are the f64 next above or below one of those.
Without a range a few are very large or very small, and both zeros are
among them.

None of this is checked here. See below.

## Not checked

- Arithmetic on an f64 that came from nowhere. Every f64 here is made
  from i64s, f32s and small written numbers by the operations above.
  Those reach every part of the range, but not every f64.
- An f64 beside another type. The numbers file says what an f64 with an
  f32, an Integer or a Real gives. Here only whether the checker accepts
  it is asked.
- A written number that an f64 has to round, such as 0.1. The numbers
  file asks that.
- A text read as an f64, and the bits of an f64 as an Integer. The
  conversions file asks those.
- That an argument outside the range of an f64 term is rejected, and
  what an f64 looks like on the wire. Nothing in these files checks what
  implementations are sent, for any type.
- Which f64s are generated.
- Expressions more than a few operations deep.
- What the checker says when it refuses a spec. Only that it does.

Nothing about rounding is left to trust. The answers above are worked
out in Integers, digit by digit, and share nothing with the processor's
own arithmetic, which is what the tool uses.

## Open questions

- [x] What is an f64? IEEE 754 double precision, each operation rounded on its own, to nearest, ties to even. An infinity and not-a-number are faults, as for an f32.
- [x] How is an f64 written in a spec? As any number is. A written number takes on the type f64 when it meets one, and the name f64 over a number makes it one.
- [x] May an f64 be mixed with an f32 or an Integer? Yes. With an f32 the answer is an f64, since an f64 holds every f32. With an Integer it is a Real, and is an f64 again only when that is written.
- [x] What is the function from an f32 or an Integer to an f64 called? It is the name of the type, as for every sized type.
- [x] What turns an f64 back into an f32? The name f32. It rounds once, and is a fault when the nearest f32 would be too large.
- [x] When is there no nearest f32? When rounding to 24 binary digits would give 2^128 or more. Every f64 nearer zero than that has one, and one too small to hold becomes zero.
- [x] How is it asked whether there is one? With a comparison: the size of the f64 is below 2^128 less 2^103. An f64 is equal to that number, so the comparison is exact.
- [x] Is a result too small to hold a fault? No. It is rounded, to zero if need be, as for an f32.
- [x] When is rounding an f64 to an Integer a fault? Never. The Integer is of any size. It has to fit in 64 bits only where the name i64 is written over it.
- [x] Which way does `round` take a half? Away from zero, as the numbers file says.
- [x] Are the two zeros equal? Yes, in every comparison, as for an f32. They differ in their bits and in the sign of what is divided by them, which is a fault anyway.
- [x] May a requirement take and give back an f64? Yes. It is a type like any other.
- [x] May an f64 term have a range? Yes, with its ends written numbers.
- [x] How does an f64 cross the wire? As `{"f64": "0x"}` followed by sixteen hex digits.
- [x] How can a spec say what f64 arithmetic gives without using it? By doing it in Integers: a size is an Integer times a power of two, the exact answer is worked out with room to spare, and one definition rounds it.
- [x] How is an f64 answer compared? By its 64 bits, given as two numbers of 32 bits each: the sign and the power of two are in the first, and the low digits in the second.
