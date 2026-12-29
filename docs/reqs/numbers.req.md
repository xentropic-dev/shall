# Numbers

A requirement should read like the pseudocode in a textbook. Its author
writes that something is a number and says nothing more, or says exactly
as much about size and precision as the requirement needs.

```
number                              any number
├── integer                         no fractional part, any size
│   ├── natural                     zero or more, any size
│   │   └── u64 ⊃ u32 ⊃ u16 ⊃ u8    zero or more, limited size
│   └── i64 ⊃ i32 ⊃ i16 ⊃ i8        negatives too, limited size
└── real                            may have a fractional part
    └── f64 ⊃ f32                   a stated precision
```

The four words from mathematics are the plain types. They say what kind
of number a value is and nothing about how a machine holds it. The rest
are the sized types. Each states a size or a precision, and is a
narrower kind of one plain type.

An Integer is exact at any size. A Real is held approximately, and when
its precision is not stated it is worked out in 64 bits. The two are
kept apart: a Real is never an Integer, however whole its value.

This file gives a small spec that works with numbers and a question to
put to it, and says what the answer is. Everything from the source text
to the answer is the tool's real code: the tokenizer, the parser, the
checker and the evaluator.

## A spec as a tree

Every spec here is one requirement of two numbers. Their types, the
result type and the body are left open:

```
requirement f(a: TYPE, b: TYPE) -> RESULT
  = BODY
```

A `Kind` is one of the fourteen types, and the rest of this file calls
each type by it: `U8` is the type written u8, and `Real` the one written
real.

```spec
term Kind:
  | Number | Integer | Natural | Real
  | I8 | I16 | I32 | I64
  | U8 | U16 | U32 | U64
  | F32 | F64
```

A `Written` is a number written out in the spec. `Count` is written
without a point and `Fraction` with one: `Fraction(2, "5")` is 2.5.
Three more are numbers chosen for where they fall. `Long` is 16777217,
the first Integer that 32 bits of precision cannot hold. `Huge` is
9007199254740993, the first that 64 bits cannot. `Midway` is
1.0000000596046447753906251, a hair above the point halfway between two
neighbours in 32 bits.

```spec
term Small:  int, 0..300
term Digits: text, 1..3 chars of "5012"

term Written:
  | Count(Small)
  | Long
  | Huge
  | Fraction(Small, Digits)
  | Midway
```

A body is at most two steps deep. A `Leaf` is one of the two arguments or
a written number. A `Part` does one thing to leaves, and an `Expr` does
one thing to parts.

```spec
term Leaf: A | B | Lit(Written)

term Operator: Plus | Minus | Times | Over | Div | Mod | Quot | Rem

term Rounding: Floor | Ceil | Trunc | Round

term Part:
  | Just(Leaf)
  | Opposite(Leaf)
  | Op(Operator, Leaf, Leaf)
  | Whole(Rounding, Leaf)
  | To(Kind, Leaf)

term Expr:
  | Only(Part)
  | Negated(Part)
  | Two(Operator, Part, Part)
  | Rounded(Rounding, Part)
  | As(Kind, Part)

term Comparison: Equal | Unequal | Less | AtMost | More | AtLeast

term Body:
  | Give(Expr)
  | GiveAs(Kind, Expr)
  | Compare(Comparison, Part, Part)
```

`Opposite` and `Negated` put a minus sign in front. `Whole` and `Rounded`
round to an Integer. `To` and `As` hand their inside to the name of a
type, as in u8(a). `Give` gives its expression as a number, `GiveAs` as
the type it names, and `Compare` gives whether a comparison holds.

## The source text

Each tree stands for a fixed piece of source, which `number_source`
spells out. An operator and its two sides are always in parentheses, and
so is a minus sign with what it is in front of, since how operators bind
is the business of the expressions file. The four kinds of division that
round are words, written between their two sides as an operator is.

```spec
define kind_text(k: Kind) -> text
  = match k
      | Number  -> "number"
      | Integer -> "integer"
      | Natural -> "natural"
      | Real    -> "real"
      | I8      -> "i8"
      | I16     -> "i16"
      | I32     -> "i32"
      | I64     -> "i64"
      | U8      -> "u8"
      | U16     -> "u16"
      | U32     -> "u32"
      | U64     -> "u64"
      | F32     -> "f32"
      | F64     -> "f64"

define written_text(w: Written) -> text
  = match w
      | Count(n)       -> to_text(n)
      | Long           -> "16777217"
      | Huge           -> "9007199254740993"
      | Fraction(n, d) -> to_text(n) ++ "." ++ d
      | Midway         -> "1.0000000596046447753906251"

define operator_text(o: Operator) -> text
  = match o
      | Plus  -> "+"
      | Minus -> "-"
      | Times -> "*"
      | Over  -> "/"
      | Div   -> "div"
      | Mod   -> "mod"
      | Quot  -> "quot"
      | Rem   -> "rem"

define rounding_text(r: Rounding) -> text
  = match r
      | Floor -> "floor"
      | Ceil  -> "ceil"
      | Trunc -> "trunc"
      | Round -> "round"

define comparison_text(c: Comparison) -> text
  = match c
      | Equal   -> "=="
      | Unequal -> "!="
      | Less    -> "<"
      | AtMost  -> "<="
      | More    -> ">"
      | AtLeast -> ">="

define leaf_text(l: Leaf) -> text
  = match l
      | A      -> "a"
      | B      -> "b"
      | Lit(w) -> written_text(w)

define part_text(p: Part) -> text
  = match p
      | Just(l)      -> leaf_text(l)
      | Opposite(l)  -> "(-" ++ leaf_text(l) ++ ")"
      | Op(o, l, r)  -> "(" ++ leaf_text(l) ++ " " ++ operator_text(o) ++ " " ++ leaf_text(r) ++ ")"
      | Whole(r, l)  -> rounding_text(r) ++ "(" ++ leaf_text(l) ++ ")"
      | To(k, l)     -> kind_text(k) ++ "(" ++ leaf_text(l) ++ ")"

define expr_text(e: Expr) -> text
  = match e
      | Only(p)       -> part_text(p)
      | Negated(p)    -> "(-" ++ part_text(p) ++ ")"
      | Two(o, l, r)  -> "(" ++ part_text(l) ++ " " ++ operator_text(o) ++ " " ++ part_text(r) ++ ")"
      | Rounded(r, p) -> rounding_text(r) ++ "(" ++ part_text(p) ++ ")"
      | As(k, p)      -> kind_text(k) ++ "(" ++ part_text(p) ++ ")"

define outline(a: Kind, b: Kind, result: text, body: text) -> text
  = "requirement f(a: " ++ kind_text(a) ++ ", b: " ++ kind_text(b) ++ ") -> " ++ result ++ "\n"
    ++ "  = " ++ body ++ "\n"

requirement number_source(body: Body, a: Kind, b: Kind) -> text
  = match body
      | Give(e)          -> outline(a, b, "number", expr_text(e))
      | GiveAs(k, e)     -> outline(a, b, kind_text(k), expr_text(e))
      | Compare(c, l, r) -> outline(a, b, "bool", part_text(l) ++ " " ++ comparison_text(c) ++ " " ++ part_text(r))
```

```spec
example number_source(Give(Two(Plus, Just(A), Just(Lit(Count(300))))), U8, Real)
  = "requirement f(a: u8, b: real) -> number\n  = (a + 300)\n"

example number_source(GiveAs(F32, As(F32, Op(Times, A, B))), F32, Integer)
  = "requirement f(a: f32, b: integer) -> f32\n  = f32((a * b))\n"

example number_source(Give(Rounded(Floor, Op(Over, A, B))), I64, I64)
  = "requirement f(a: i64, b: i64) -> number\n  = floor((a / b))\n"

example number_source(Give(Two(Mod, Opposite(Lit(Count(7))), Just(Lit(Count(2))))), Number, Number)
  = "requirement f(a: number, b: number) -> number\n  = ((-7) mod 2)\n"

example number_source(Give(Negated(Whole(Round, Lit(Fraction(2, "5"))))), Natural, Natural)
  = "requirement f(a: natural, b: natural) -> number\n  = (-round(2.5))\n"

example number_source(Compare(AtMost, Just(A), Just(Lit(Count(4)))), F32, F32)
  = "requirement f(a: f32, b: f32) -> bool\n  = a <= 4\n"

example number_source(Compare(Equal, To(U8, Lit(Long)), Op(Quot, A, Lit(Midway))), I16, U32)
  = "requirement f(a: i16, b: u32) -> bool\n  = u8(16777217) == (a quot 1.0000000596046447753906251)\n"
```

## The types

A value belongs to every type whose values include it.

| Value | Types it belongs to |
|---|---|
| 200 | every type for an Integer but the one of 8 bits with a sign |
| -5 | the four sized types with a sign, Integer and Number |
| ten to the power thirty | Natural, Integer and Number |
| 1.5 | both sized types for a Real, Real and Number |
| the Real nearest to 0.1 | the 64-bit type, Real and Number. The nearest in 32 bits is another number. |

In this file a number is held as one of two things: an Integer, or a
Real in 64 bits. A Real of 32 bits is held the same way, as the Real it
is equal to.

```spec
term Val: Int(big) | Flt(f64)

define width(k: Kind) -> int
  = match k
      | I8 | U8   -> 8
      | I16 | U16 -> 16
      | I32 | U32 -> 32
      | I64 | U64 -> 64
      | else      -> 0

define signed(k: Kind) -> bool
  = match k
      | Natural | U8 | U16 | U32 | U64 -> false
      | else                           -> true

define is_real(k: Kind) -> bool
  = match k
      | Real | F32 | F64 -> true
      | else             -> false

define is_sized(k: Kind) -> bool
  = width(k) > 0 or k == F32 or k == F64

define high(k: Kind) -> big
  = match k
      | I8   -> to_big(127)
      | I16  -> to_big(32767)
      | I32  -> to_big(2147483647)
      | I64  -> to_big(9223372036854775807)
      | U8   -> to_big(255)
      | U16  -> to_big(65535)
      | U32  -> to_big(4294967295)
      | U64  -> big_of("18446744073709551615")
      | else -> to_big(0)

define low(k: Kind) -> big
  = if width(k) > 0 and signed(k) then -high(k) - to_big(1) else to_big(0)

define admits(k: Kind, v: Val) -> bool
  = match v
      | Int(n) -> if width(k) > 0 then low(k) <= n and n <= high(k)
                  else if k == Natural then n >= to_big(0)
                  else k == Integer or k == Number
      | Flt(d) -> if k == F32 then fits_f32(d) and to_f64(to_f32(d)) == d
                  else k == Real or k == F64 or k == Number
```

`admits` says whether a value belongs to a type. An Integer never
belongs to a type for a Real, nor a Real to a type for an Integer. A
Real belongs to the 32-bit type when 32 bits hold it exactly.

## Written numbers

How a number is written says which kind it is. Written without a point
it is an Integer, of any size. Written with one it is a Real: the Real
nearest to what was written.

A written number takes on a sized type when it meets one, if it can:

- An Integer takes on a sized type for an Integer when it fits. 200
  beside a `U8` is a `U8`. 300 is not, and stays an Integer.
- An Integer takes on a sized type for a Real when that type holds it
  exactly. 4 beside an `F32` is an `F32`. 16777217 is not.
- A Real takes on a sized type for a Real. It becomes the number of that
  precision nearest to what was written, in one step from the digits.
  0.1 beside an `F32` is the `F32` nearest to one tenth. That is not the
  64-bit Real nearest to one tenth, rounded a second time: for the
  number called `Midway` the two differ.
- A Real never takes on a type for an Integer. 1.5 beside an `I32` stays
  a Real.

A written number that does not take on the type it meets stays what it
was written as, and the two types then meet as any two do.

A minus sign in front of a written number is part of it: -5 is a
written number, and so is -(-5).

```spec
define is_counted(w: Written) -> bool
  = match w
      | Count(_) | Long | Huge -> true
      | else                   -> false

define counted(w: Written) -> big
  where is_counted(w)
  = match w
      | Count(n) -> to_big(n)
      | Long     -> to_big(16777217)
      | else     -> to_big(9007199254740993)

define tens(k: int) -> int
  where 1 <= k and k <= 3
  = if k == 1 then 10 else if k == 2 then 100 else 1000

-- The Real nearest to a written number. A written number of at most
-- fifteen digits is an Integer count of tenths, hundredths or thousandths,
-- and one division gives the nearest Real to that.
define wide(w: Written) -> f64
  where w != Huge
  = match w
      | Count(n)       -> to_f64(n)
      | Fraction(n, d) -> to_f64(n * tens(len(d)) + to_int(big_of(d))) / to_f64(tens(len(d)))
      | Midway         -> to_f64(16777217) / to_f64(16777216)
      | else           -> to_f64(16777217)

-- The number of 32 bits nearest to a written number.
define narrow(w: Written) -> f64
  where not is_counted(w) or w != Long and w != Huge
  = match w
      | Count(n)       -> to_f64(n)
      | Fraction(n, d) -> to_f64(f32_of(to_text(n) ++ "." ++ d))
      | else           -> to_f64(f32_from_bits(1065353217))

define signed_whole(n: big, negative: bool) -> big
  = if negative then -n else n

define signed_real(d: f64, negative: bool) -> f64
  = if negative then -d else d

define takes_on(w: Written, negative: bool, k: Kind) -> bool
  = if width(k) > 0 then is_counted(w) and admits(k, Int(signed_whole(counted(w), negative)))
    else if k == F32 then w != Long and w != Huge
    else if k == F64 then w != Huge
    else false

define taken(w: Written, negative: bool, k: Kind) -> Val
  where takes_on(w, negative, k)
  = if width(k) > 0 then Int(signed_whole(counted(w), negative))
    else if k == F32 then Flt(signed_real(narrow(w), negative))
    else Flt(signed_real(wide(w), negative))

define own_kind(w: Written) -> Kind
  = if is_counted(w) then Integer else Real

define own(w: Written, negative: bool) -> Val
  = if is_counted(w) then Int(signed_whole(counted(w), negative))
    else Flt(signed_real(wide(w), negative))
```

## What is known of an expression

Working through a tree, four things can be known of a piece of it. The
checker refuses it. It is a written number, which has yet to meet a
type. It has a type and working it out is a fault. Or it has a type and
a value.

```spec
term Seen:
  | Refuses
  | Wrote(number: Written, negative: bool)
  | Fails(Kind)
  | Is(Kind, Val)

term Got: Wrong | Gave(Val)

define done(k: Kind, got: Got) -> Seen
  = match got
      | Gave(v) -> Is(k, v)
      | Wrong   -> Fails(k)

define kind_seen(x: Seen) -> Kind
  where x != Refuses
  = match x
      | Wrote(w, _) -> own_kind(w)
      | Fails(k)    -> k
      | Is(k, _)    -> k
      | else        -> Number

-- A written number meets a type. Anything else is left as it is.
define settled(x: Seen, beside: Kind) -> Seen
  = let Wrote(w, negative) = x else x in
    if takes_on(w, negative, beside) then Is(beside, taken(w, negative, beside))
    else Is(own_kind(w), own(w, negative))
```

The definitions below are only asked about values a tree here can
reach: a value that belongs to its type, and that is not so large or so
small that 64 bits could not hold what is made of it. `sane` says so.

```spec
define vast() -> f64
  = let p = to_f64(1152921504606846976) in p * p * p * p * p

define far() -> big
  = let p = big_of("18446744073709551616") in p * p * p * p * p

define sane(x: Seen) -> bool
  = let Is(k, v) = x else true in
    admits(k, v) and (match v
                        | Int(n) -> abs(n) < far()
                        | Flt(d) -> d == to_f64(0) or (abs(d) < vast() and abs(d) > to_f64(1) / vast()))
```

A question starts from numbers that are more modest still, so that
whatever two steps make of them is within those bounds.

```spec
define modest(x: Seen) -> bool
  = let Is(k, v) = x else true in
    admits(k, v) and (match v
                        | Int(n) -> abs(n) < to_big(4096) * big_of("18446744073709551616") * big_of("18446744073709551616")
                        | Flt(d) -> d == to_f64(0) or (abs(d) < to_f64(1048576) * to_f64(1152921504606846976) * to_f64(1152921504606846976)
                                                      and abs(d) > to_f64(1) / to_f64(1152921504606846976)))
```

## Two types meeting

When two different types meet, both move up the tree until they meet,
and the arithmetic is done there.

| Meeting | Done as |
|---|---|
| two sized types for an Integer, one inside the other | the wider one |
| the two sized types for a Real | the 64-bit one |
| any other two types for an Integer | plain Integers, or Naturals when neither can be below zero |
| a type for an Integer and a type for a Real | a Real, in 64 bits |
| a plain Real and a sized one | a Real, in 64 bits |
| a Number and anything | a Number: as Integers when both values are Integers, as Reals otherwise |

```spec
define meet(x: Kind, y: Kind) -> Kind
  = if x == y then x
    else if x == Number or y == Number then Number
    else if is_real(x) and is_real(y) then (if x == Real or y == Real then Real else F64)
    else if is_real(x) or is_real(y) then Real
    else if width(x) > 0 and width(y) > 0 and signed(x) == signed(y) then (if width(x) > width(y) then x else y)
    else if not signed(x) and not signed(y) then Natural
    else Integer
```

To have the answer in a narrower type again, it is written: the name of
the type, with the expression in parentheses.

## Arithmetic

- Integer with Integer is exact. `+`, `-` and `*` give an Integer, and
  can never be too large.
- Natural minus Natural is an Integer: 3 - 5 is -2.
- Integer with Real gives a Real. The Integer becomes a Real by itself.
  If no Real is equal to it, that is a fault: nothing loses precision
  without it being written.
- In a sized type the answer must still fit. In a `U8`, 3 - 5 is a
  fault, and so is 200 + 100.
- In a sized type for a Real each operation is rounded on its own to
  that precision. An answer too large for it is a fault.

A minus sign in front of anything but a written number is zero minus it,
in its own type. So for a Natural it gives an Integer, and for a sized
type without a sign it is a fault unless the number is zero. For a Real
it changes the sign and nothing else.

```spec
define fitted(k: Kind, n: big) -> Got
  = if width(k) > 0 and not admits(k, Int(n)) then Wrong else Gave(Int(n))

define kept(k: Kind, d: f64) -> Got
  = if k != F32 then Gave(Flt(d))
    else if fits_f32(d) then Gave(Flt(to_f64(to_f32(d))))
    else Wrong

define limit() -> big
  = let p = big_of("18446744073709551616") in
    let q = p * p * p * p in
    q * q * q * q

-- The Real equal to an Integer, when there is one.
define exact_real(n: big) -> Got
  = if abs(n) < to_big(9007199254740992) then Gave(Flt(to_f64(to_int(n))))
    else if n % to_big(2) != to_big(0) or abs(n) >= limit() then Wrong
    else let Gave(Flt(d)) = exact_real(n / to_big(2)) else Wrong in
         Gave(Flt(d * to_f64(2)))

define result_kind(o: Operator, m: Kind) -> Kind
  = if o == Minus and m == Natural then Integer
    else if o == Over and not is_real(m) then Number
    else m
```

## Division

`/` gives the true quotient.

- An Integer divided by an Integer is an Integer when it divides exactly
  and a Real when it does not: 6 / 2 is 3 and 7 / 2 is 3.5. The Real is
  the one nearest to the true quotient, however large the two Integers.
- It means the same on sized types for an Integer. The Integer it gives
  is a plain one, so nothing has to fit.
- With a Real on either side it is a division of Reals, and gives a
  Real even when the quotient is whole: 6.0 / 2 is 3.0.
- Division that rounds is written out, as `floor` of a quotient, or with
  one of four words. The first two round down, so -7 div 2 is -4 and
  -7 mod 2 is 1. The other two round toward zero, so -7 quot 2 is -3
  and -7 rem 2 is -1. What is left over is always the first number less
  the quotient times the second.
- The four words take Integers only, and stay in the type where their
  two sides meet. In a sized type the answer must fit.
- Dividing by zero is a fault, whichever way it is written.

```spec
define floored(p: big, q: big) -> big
  where q != to_big(0)
  = if p % q != to_big(0) and (p < to_big(0)) != (q < to_big(0)) then p / q - to_big(1)
    else p / q

term Scaling: Scale(top: big, bottom: big, power: int)

-- Doubles one or the other until the quotient has 53 binary digits.
define scaling(a: big, b: big) -> Scaling
  where a > to_big(0) and b > to_big(0)
  = if a < b * to_big(4503599627370496) then (let s = scaling(a * to_big(2), b) in s with power = s.power - 1)
    else if a >= b * to_big(9007199254740992) then (let s = scaling(a, b * to_big(2)) in s with power = s.power + 1)
    else Scale(a, b, 0)

-- The Integer nearest to a over b, a half going to the even one.
define half_even(a: big, b: big) -> big
  where a >= to_big(0) and b > to_big(0)
  = let twice = a % b * to_big(2) in
    if twice > b or (twice == b and a / b % to_big(2) == to_big(1)) then a / b + to_big(1)
    else a / b

term Shift: int, -400..400

define raised(d: f64, k: Shift) -> f64
  where abs(d) <= to_f64(9007199254740992)
  = if k == 0 then d
    else if k > 0 then raised(d, k - 1) * to_f64(2)
    else raised(d, k + 1) / to_f64(2)

-- The Real nearest to p over q.
define nearest(p: big, q: big) -> f64
  where q != to_big(0)
  = if p == to_big(0) then to_f64(0)
    else let s = scaling(abs(p), abs(q)) in
         signed_real(raised(to_f64(to_int(half_even(s.top, s.bottom))), s.power), (p < to_big(0)) != (q < to_big(0)))

define whole_worked(o: Operator, m: Kind, p: big, q: big) -> Got
  = match o
      | Plus  -> fitted(m, p + q)
      | Minus -> fitted(m, p - q)
      | Times -> fitted(m, p * q)
      | else  -> if q == to_big(0) then Wrong
                 else (match o
                         | Over -> if p % q == to_big(0) then Gave(Int(p / q)) else Gave(Flt(nearest(p, q)))
                         | Div  -> fitted(m, floored(p, q))
                         | Mod  -> fitted(m, p - floored(p, q) * q)
                         | Quot -> fitted(m, p / q)
                         | else -> fitted(m, p % q))

define real_worked(o: Operator, m: Kind, p: f64, q: f64) -> Got
  where sane(Is(Real, Flt(p))) and sane(Is(Real, Flt(q)))
  = match o
      | Plus  -> kept(m, p + q)
      | Minus -> kept(m, p - q)
      | Times -> kept(m, p * q)
      | Over  -> if q == to_f64(0) then Wrong else kept(m, p / q)
      | else  -> Wrong

define worked(o: Operator, m: Kind, a: Val, b: Val) -> Got
  where sane(Is(Number, a)) and sane(Is(Number, b))
  = match a
      | Int(p) -> (match b
                     | Int(q) -> whole_worked(o, m, p, q)
                     | Flt(q) -> (let Gave(Flt(d)) = exact_real(p) else Wrong in real_worked(o, Real, d, q)))
      | Flt(p) -> (match b
                     | Flt(q) -> real_worked(o, m, p, q)
                     | Int(q) -> (let Gave(Flt(d)) = exact_real(q) else Wrong in real_worked(o, Real, p, d)))

define whole_only(o: Operator) -> bool
  = match o
      | Div | Mod | Quot | Rem -> true
      | else                   -> false

define two(o: Operator, x: Seen, y: Seen) -> Seen
  where sane(x) and sane(y)
  = if x == Refuses or y == Refuses then Refuses
    else let l = settled(x, kind_seen(y)) in
         let r = settled(y, kind_seen(x)) in
         let m = meet(kind_seen(l), kind_seen(r)) in
         if whole_only(o) and is_real(m) then Refuses
         else let Is(_, a) = l else Fails(result_kind(o, m)) in
              let Is(_, b) = r else Fails(result_kind(o, m)) in
              done(result_kind(o, m), worked(o, m, a, b))

define negated(x: Seen) -> Seen
  where sane(x)
  = match x
      | Wrote(w, negative) -> Wrote(w, not negative)
      | Fails(k)           -> Fails(if k == Natural then Integer else k)
      | Is(k, Int(n))      -> done(if k == Natural then Integer else k, fitted(k, -n))
      | Is(k, Flt(d))      -> Is(k, Flt(-d))
      | else               -> Refuses
```

## Rounding

`floor`, `ceil`, `trunc` and round each give an Integer, of whatever
size it takes. Of an Integer each gives that Integer.

| Word | Gives | 2.5 | -2.5 |
|---|---|---|---|
| `floor` | the Integer at or below | 2 | -3 |
| `ceil` | the Integer at or above | 3 | -2 |
| `trunc` | the Integer toward zero | 2 | -2 |
| round | the nearest Integer, a half going away from zero | 3 | -3 |

```spec
-- The Integer toward zero.
define whole_part(d: f64) -> big
  = if abs(d) < to_f64(4611686018427387904) then to_big(trunc(d))
    else whole_part(d / to_f64(2)) * to_big(2)

define integral(d: f64) -> bool
  = abs(d) >= to_f64(9007199254740992) or to_f64(trunc(d)) == d

define whole(r: Rounding, d: f64) -> big
  = let t = whole_part(d) in
    if integral(d) then t
    else match r
      | Floor -> if d < to_f64(0) then t - to_big(1) else t
      | Ceil  -> if d > to_f64(0) then t + to_big(1) else t
      | Trunc -> t
      | Round -> if abs(d - to_f64(trunc(d))) < to_f64(0.5) then t
                 else if d < to_f64(0) then t - to_big(1)
                 else t + to_big(1)

define rounded(r: Rounding, x: Seen) -> Seen
  = match settled(x, Number)
      | Refuses       -> Refuses
      | Is(_, Int(n)) -> Is(Integer, Int(n))
      | Is(_, Flt(d)) -> Is(Integer, Int(whole(r, d)))
      | else          -> Fails(Integer)
```

## Moving between types

- Up the tree happens by itself. A `U8` may be used as a wider type
  without a sign, a Natural, an Integer or a Number. An `F32` may be
  used as an `F64` or a Real.
- Down among the plain types is checked by the value. A Number may be
  used where an Integer is needed, and an Integer where a Natural is.
  If the value turns out not to be one, that is a fault. A Real is not
  an Integer, so the Real 3.0 is a fault where an Integer is needed, as
  3.5 is.
- An Integer may be used where a Real is needed, as it may in
  arithmetic. It becomes the Real equal to it, and it is a fault when
  there is none.
- A type for a Real is never used where an Integer is needed. The
  checker refuses it. One of the four rounding words says which Integer
  is meant.
- To a sized type is written, with the name of the type. Without it the
  checker refuses.

What the name of a sized type does with what it is handed:

- A sized type for an Integer takes an Integer, and it is a fault when
  it does not fit. A Number is checked by its value. A type for a Real
  is refused.
- A sized type for a Real takes any number and gives the nearest number
  of that precision. This rounds, as it was written to. It is a fault
  when the nearest would be too large to hold.
- A written number handed straight to the name of a type takes that
  type on if it can, in one step.
- The plain types are not written this way over a number. The checker
  refuses.

```spec
-- An Integer too long for 64 bits, cut to 53 binary digits with the
-- last one set if anything was cut off. Rounding that to 32 bits gives
-- what rounding the Integer itself would.
define to_odd(n: big) -> f64
  where n >= to_big(0) and n < limit()
  = if n < to_big(9007199254740992) then to_f64(to_int(n))
    else let q = n / to_big(2) in
         to_odd(if n % to_big(2) == to_big(1) and q % to_big(2) == to_big(0) then q + to_big(1) else q) * to_f64(2)

define converted(k: Kind, v: Val) -> Got
  where is_sized(k) and sane(Is(Number, v))
  = match v
      | Int(n) -> if k == F32 then kept(F32, signed_real(to_odd(abs(n)), n < to_big(0)))
                  else if k == F64 then Gave(Flt(nearest(n, to_big(1))))
                  else fitted(k, n)
      | Flt(d) -> if is_real(k) then kept(k, d) else Wrong

define moved(k: Kind, x: Seen) -> Seen
  where sane(x)
  = if x == Refuses or not is_sized(k) then Refuses
    else let s = settled(x, k) in
         if width(k) > 0 and is_real(kind_seen(s)) then Refuses
         else let Is(_, v) = s else Fails(k) in
              done(k, converted(k, v))

define usable(k: Kind, need: Kind) -> bool
  = k == need
    or need == Number
    or need == Real
    or ((need == Integer or need == Natural) and not is_real(k))
    or (width(need) > width(k) and width(k) > 0 and signed(k) == signed(need))
    or (need == F64 and k == F32)

define handed(need: Kind, v: Val) -> Got
  = match v
      | Int(n) -> if need == Real then exact_real(n)
                  else if need == Natural and n < to_big(0) then Wrong
                  else Gave(Int(n))
      | Flt(d) -> if need == Integer or need == Natural then Wrong else Gave(Flt(d))

define used(need: Kind, x: Seen) -> Seen
  = if x == Refuses then Refuses
    else let s = settled(x, need) in
         if not usable(kind_seen(s), need) then Refuses
         else let Is(_, v) = s else Fails(need) in
              done(need, handed(need, v))
```

## Comparison

`<`, `<=`, `>` and `>=` take any two numbers and are exact. An Integer
and a Real are compared as the two numbers they are, with no rounding,
even when no Real is equal to the Integer.

`==` and `!=` are refused when either side is a plain Real. They are
allowed between Integers and between sized types, of either sort. A
Number is checked by its value: if it turns out to be a Real, that is a
fault. The two zeros of a sized type for a Real are equal.

A written number beside a sized type takes it on here too. So for an
`F32` called x, `x <= 4` compares two `F32`s, and `x == 0.1` asks whether
x is the `F32` nearest to one tenth.

```spec
term Order: Below | Level | Above

-- How an Integer stands to a Real.
define beside(n: big, d: f64) -> Order
  = let t = whole_part(d) in
    if n < t then Below
    else if n > t then Above
    else if integral(d) then Level
    else if d > to_f64(0) then Below
    else Above

define order(a: Val, b: Val) -> Order
  = match a
      | Int(p) -> (match b
                     | Int(q) -> if p < q then Below else if p > q then Above else Level
                     | Flt(q) -> beside(p, q))
      | Flt(p) -> (match b
                     | Flt(q) -> if p < q then Below else if p > q then Above else Level
                     | Int(q) -> (match beside(q, p)
                                    | Below -> Above
                                    | Above -> Below
                                    | Level -> Level))

define holds(c: Comparison, o: Order) -> bool
  = match c
      | Equal   -> o == Level
      | Unequal -> o != Level
      | Less    -> o == Below
      | AtMost  -> o != Above
      | More    -> o == Above
      | AtLeast -> o != Below
```

## The answer to a question

A question is f asked with two numbers. A `Given` names a number, and
each parameter is handed the value of its own type that the number comes
to:

- `Beside` is an Integer a step or two from a centre. The centres are
  zero, the two ends of each sized type, and the last Integers that 64
  and 32 bits of precision count without a gap.
- `Ratio` is one Integer over another.
- `Power` is two to a power.

A parameter for an Integer is handed the number rounded down to an
Integer, and then brought inside its type: one too large becomes the
largest the type holds, one too small the smallest. A parameter for a
Real is handed the Real nearest to the number, and a `F32` that Real
rounded to 32 bits, or the largest `F32` when it is beyond them all. A
`Number` is handed a `Beside` or a `Power` as an Integer and a `Ratio`
as a Real, even one that is whole.

So every argument belongs to the type of its parameter. Which values a
type turns away is asked on its own, further down.

```spec
term Centre: Nought | Low(Kind) | High(Kind) | Limit53 | Limit24
term Step:   int, -2..2

term Top:      int, -4096..4096
term Bottom:   int, 1..10
term Exponent: int, 0..130

term Given:
  | Beside(Centre, Step)
  | Ratio(Top, Bottom)
  | Power(Exponent)

define centre(c: Centre) -> big
  = match c
      | Nought  -> to_big(0)
      | Low(k)  -> low(k)
      | High(k) -> high(k)
      | Limit53 -> to_big(9007199254740992)
      | Limit24 -> to_big(16777216)

define doubled(k: Exponent) -> big
  = if k == 0 then to_big(1) else to_big(2) * doubled(k - 1)

-- An Integer brought inside a type for one.
define brought(k: Kind, n: big) -> big
  = if width(k) > 0 then max(low(k), min(high(k), n))
    else if k == Natural then max(to_big(0), n)
    else n

-- A Real brought to a type for one.
define real_for(k: Kind, d: f64) -> f64
  = if k != F32 then d
    else if fits_f32(d) then to_f64(to_f32(d))
    else signed_real(to_f64(f32_from_bits(2139095039)), d < to_f64(0))

define handed_to(k: Kind, g: Given) -> Val
  = match g
      | Beside(c, s) -> if is_real(k) then Flt(real_for(k, nearest(centre(c) + to_big(s), to_big(1))))
                        else Int(brought(k, centre(c) + to_big(s)))
      | Ratio(t, b)  -> if is_real(k) or k == Number then Flt(real_for(k, to_f64(t) / to_f64(b)))
                        else Int(brought(k, floored(to_big(t), to_big(b))))
      | Power(e)     -> if is_real(k) then Flt(real_for(k, raised(to_f64(1), e)))
                        else Int(brought(k, doubled(e)))
```

The tool is given the source that `number_source` gives, and asked for f
of the two numbers. There are three answers:

- `Refused`: the checker does not accept the spec.
- `Fault`: working the answer out is an error in the spec.
- `Gives`: the answer. A number is given as an Integer, in digits, or as
  a Real in 64 bits. A Real of 32 bits is given as the Real it is equal
  to.

A parameter that is a Number is asked with Integers and with Reals, and
the kind of the answer follows the values: for a Number times 2, 3 gives
the Integer 6 and 1.5 gives the Real 3.0.

```spec
term Value: AnInteger(text) | AReal(f64) | Truth(bool)

term Outcome: Refused | Fault | Gives(Value)

term Asked: Question(a: Seen, b: Seen)

define leaf_seen(l: Leaf, q: Asked) -> Seen
  = match l
      | A      -> q.a
      | B      -> q.b
      | Lit(w) -> Wrote(w, false)

define part_seen(p: Part, q: Asked) -> Seen
  where modest(q.a) and modest(q.b)
  = match p
      | Just(l)     -> leaf_seen(l, q)
      | Opposite(l) -> negated(leaf_seen(l, q))
      | Op(o, l, r) -> two(o, leaf_seen(l, q), leaf_seen(r, q))
      | Whole(r, l) -> rounded(r, leaf_seen(l, q))
      | To(k, l)    -> moved(k, leaf_seen(l, q))

define expr_seen(e: Expr, q: Asked) -> Seen
  where modest(q.a) and modest(q.b)
  = match e
      | Only(p)       -> part_seen(p, q)
      | Negated(p)    -> negated(part_seen(p, q))
      | Two(o, l, r)  -> two(o, part_seen(l, q), part_seen(r, q))
      | Rounded(r, p) -> rounded(r, part_seen(p, q))
      | As(k, p)      -> moved(k, part_seen(p, q))

define shown(x: Seen) -> Outcome
  = match x
      | Refuses       -> Refused
      | Is(_, Int(n)) -> Gives(AnInteger(to_text(n)))
      | Is(_, Flt(d)) -> Gives(AReal(d))
      | else          -> Fault

define is_equality(c: Comparison) -> bool
  = c == Equal or c == Unequal

define loose(x: Seen) -> bool
  = match x
      | Is(Number, Flt(_)) -> true
      | else               -> false

define compared(c: Comparison, x: Seen, y: Seen) -> Outcome
  = if x == Refuses or y == Refuses then Refused
    else let l = settled(x, kind_seen(y)) in
         let r = settled(y, kind_seen(x)) in
         if is_equality(c) and (kind_seen(l) == Real or kind_seen(r) == Real) then Refused
         else let Is(_, a) = l else Fault in
              let Is(_, b) = r else Fault in
              if is_equality(c) and (loose(l) or loose(r)) then Fault
              else Gives(Truth(holds(c, order(a, b))))

define answer(body: Body, q: Asked) -> Outcome
  where modest(q.a) and modest(q.b)
  = match body
      | Give(e)          -> shown(used(Number, expr_seen(e, q)))
      | GiveAs(k, e)     -> shown(used(k, expr_seen(e, q)))
      | Compare(c, l, r) -> compared(c, part_seen(l, q), part_seen(r, q))

requirement number_outcome(body: Body, a: Kind, b: Kind, x: Given, y: Given) -> Outcome
  = answer(body, Question(Is(a, handed_to(a, x)), Is(b, handed_to(b, y))))
```

Whether a spec is refused has nothing to do with the numbers asked: the
same body with the same types is refused for every question or for none.

## Examples: number_outcome

In these tables `Ratio(3, 1)` is 3 to a parameter for an Integer and 3.0
to one for a Real. A Real in an answer is written here from numbers that
64 bits hold exactly: `to_f64(4.5)`, or one such number over another.

Integers are exact at any size. A Natural less a Natural is an Integer.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Plus, A, B))) | Integer | Integer | Beside(High(I64), 0) | Ratio(1, 1) | Gives(AnInteger("9223372036854775808")) |
| Give(Only(Op(Times, A, B))) | Integer | Integer | Power(64) | Power(64) | Gives(AnInteger("340282366920938463463374607431768211456")) |
| Give(Only(Op(Minus, A, B))) | Natural | Natural | Ratio(3, 1) | Ratio(5, 1) | Gives(AnInteger("-2")) |
| Give(Only(Op(Plus, A, B))) | I64 | U64 | Beside(High(I64), 0) | Beside(High(U64), 0) | Gives(AnInteger("27670116110564327422")) |

In a sized type the answer must still fit. Two sized types, one inside
the other, meet in the wider.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Minus, A, B))) | U8 | U8 | Ratio(3, 1) | Ratio(5, 1) | Fault |
| Give(Only(Op(Plus, A, B))) | U8 | U8 | Ratio(200, 1) | Ratio(100, 1) | Fault |
| Give(Only(Op(Plus, A, B))) | U8 | U8 | Ratio(200, 1) | Ratio(55, 1) | Gives(AnInteger("255")) |
| Give(Only(Op(Plus, A, B))) | U8 | U16 | Ratio(200, 1) | Ratio(100, 1) | Gives(AnInteger("300")) |
| Give(Only(Op(Times, A, B))) | I8 | I8 | Ratio(16, 1) | Ratio(8, 1) | Fault |
| Give(Only(Op(Times, A, B))) | I8 | I8 | Ratio(-16, 1) | Ratio(8, 1) | Gives(AnInteger("-128")) |
| Give(Only(Op(Plus, A, B))) | I32 | I64 | Ratio(1, 1) | Beside(High(I64), 0) | Fault |
| Give(Only(Op(Plus, A, B))) | I32 | I64 | Beside(High(I32), 0) | Beside(High(I32), 0) | Gives(AnInteger("4294967294")) |
| Give(Only(Op(Plus, A, B))) | I32 | I32 | Beside(High(I32), 0) | Ratio(1, 1) | Fault |

A minus sign in front is zero minus the number, in its own type.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Opposite(A))) | Natural | Natural | Ratio(5, 1) | Ratio(0, 1) | Gives(AnInteger("-5")) |
| Give(Only(Opposite(A))) | I8 | I8 | Beside(Low(I8), 0) | Ratio(0, 1) | Fault |
| Give(Only(Opposite(A))) | I8 | I8 | Beside(High(I8), 0) | Ratio(0, 1) | Gives(AnInteger("-127")) |
| Give(Only(Opposite(A))) | U8 | U8 | Ratio(1, 1) | Ratio(0, 1) | Fault |
| Give(Only(Opposite(A))) | U8 | U8 | Ratio(0, 1) | Ratio(0, 1) | Gives(AnInteger("0")) |
| Give(Only(Opposite(A))) | Real | Real | Ratio(5, 2) | Ratio(0, 1) | Gives(AReal(to_f64(-2.5))) |

An Integer with a Real gives a Real, and so does anything that came
through a Real: 1.5 times 2 is the Real 3.0. 9007199254740993 has no
Real equal to it, and the Integer one more has.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Times, A, B))) | Integer | Real | Ratio(3, 1) | Ratio(3, 2) | Gives(AReal(to_f64(4.5))) |
| Give(Only(Op(Times, Lit(Fraction(1, "5")), Lit(Count(2))))) | Integer | Integer | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(3.0))) |
| Give(Only(Op(Plus, A, B))) | Integer | Real | Beside(Limit53, 1) | Ratio(1, 1) | Fault |
| Give(Only(Op(Plus, A, B))) | Integer | Real | Beside(Limit53, 2) | Ratio(0, 1) | Gives(AReal(to_f64(9007199254740994))) |
| Give(Only(Op(Plus, A, Lit(Huge)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Fault |
| Give(Only(Op(Plus, A, Lit(Huge)))) | I64 | I64 | Ratio(1, 1) | Ratio(0, 1) | Gives(AnInteger("9007199254740994")) |

A Number is asked with Integers and with Reals, and the answer follows.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Times, A, Lit(Count(2))))) | Number | Number | Beside(Nought, 2) | Ratio(0, 1) | Gives(AnInteger("4")) |
| Give(Only(Op(Times, A, Lit(Count(2))))) | Number | Number | Ratio(3, 2) | Ratio(0, 1) | Gives(AReal(to_f64(3.0))) |
| Give(Only(Op(Plus, A, B))) | Number | Number | Beside(Nought, 2) | Ratio(1, 2) | Gives(AReal(to_f64(2.5))) |
| Give(Only(Op(Plus, A, B))) | Number | U8 | Beside(High(U8), 0) | Beside(High(U8), 0) | Gives(AnInteger("510")) |

In a sized type for a Real each operation is rounded on its own. In 32
bits 16777216 and 1 make 16777216, and a tenth and a fifth make the
number nearest to three tenths. Twice two to the power 127 is too large.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Plus, A, B))) | F32 | F32 | Power(24) | Ratio(1, 1) | Gives(AReal(to_f64(16777216))) |
| Give(Only(Op(Plus, A, B))) | F64 | F64 | Power(24) | Ratio(1, 1) | Gives(AReal(to_f64(16777217))) |
| Give(Only(Op(Plus, A, B))) | F32 | F64 | Power(24) | Ratio(1, 1) | Gives(AReal(to_f64(16777217))) |
| Give(Only(Op(Plus, A, B))) | F32 | F32 | Ratio(1, 10) | Ratio(1, 5) | Gives(AReal(to_f64(0.3))) |
| Give(Only(Op(Times, A, B))) | F32 | F32 | Power(127) | Ratio(2, 1) | Fault |
| Give(Only(Op(Times, A, B))) | F32 | F64 | Power(127) | Ratio(2, 1) | Gives(AReal(to_f64(170141180000000000000000000000000000000.0) * to_f64(2))) |
| Give(Only(Op(Times, A, B))) | F32 | Integer | Power(24) | Beside(Limit24, 1) | Gives(AReal(to_f64(16777216) * to_f64(16777217))) |
| Give(As(F32, Op(Times, A, B))) | F32 | Integer | Ratio(1, 2) | Ratio(3, 1) | Gives(AReal(to_f64(1.5))) |

A written number takes on the sized type it meets, if it can. 55 beside a
`U8` is one, so the sum must fit. 300 is not, so the sum is of plain
Integers. So is -5.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Plus, A, Lit(Count(55))))) | U8 | U8 | Ratio(200, 1) | Ratio(0, 1) | Gives(AnInteger("255")) |
| Give(Only(Op(Plus, A, Lit(Count(56))))) | U8 | U8 | Ratio(200, 1) | Ratio(0, 1) | Fault |
| Give(Only(Op(Plus, A, Lit(Count(300))))) | U8 | U8 | Ratio(200, 1) | Ratio(0, 1) | Gives(AnInteger("500")) |
| Give(Two(Plus, Just(A), Opposite(Lit(Count(5))))) | U8 | U8 | Ratio(3, 1) | Ratio(0, 1) | Gives(AnInteger("-2")) |
| Give(Two(Plus, Just(A), Opposite(Lit(Count(5))))) | I8 | I8 | Ratio(3, 1) | Ratio(0, 1) | Gives(AnInteger("-2")) |
| Give(Two(Plus, Just(A), Opposite(Lit(Count(5))))) | I8 | I8 | Beside(Low(I8), 2) | Ratio(0, 1) | Fault |
| Give(Only(Op(Times, A, Lit(Fraction(1, "5"))))) | I32 | I32 | Ratio(3, 1) | Ratio(0, 1) | Gives(AReal(to_f64(4.5))) |
| Give(Only(Op(Plus, A, Lit(Count(1))))) | F32 | F32 | Power(24) | Ratio(0, 1) | Gives(AReal(to_f64(16777216))) |
| Give(Only(Op(Plus, A, Lit(Long)))) | F32 | F32 | Ratio(1, 1) | Ratio(0, 1) | Gives(AReal(to_f64(16777218))) |

A written Real becomes the nearest number of the type it meets in one
step. `Midway` is nearer to the 32-bit number above 1 than to 1. The
64-bit Real nearest to it is exactly halfway, and rounding that again
gives 1. Written as two steps, it is two steps. In the last row the
written tenth has met a `F32`, so it is one, and is not below it.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(To(F32, Lit(Midway)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(1.0000001))) |
| Give(Only(Just(Lit(Midway)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(16777217) / to_f64(16777216))) |
| Give(As(F32, To(F64, Lit(Midway)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(1.0))) |
| Give(Only(Op(Minus, A, Lit(Midway)))) | F32 | F32 | Ratio(1, 1) | Ratio(0, 1) | Gives(AReal(to_f64(-0.00000011920929))) |
| Give(Only(Op(Minus, A, Lit(Midway)))) | F64 | F64 | Ratio(1, 1) | Ratio(0, 1) | Gives(AReal(to_f64(-0.000000059604645))) |
| GiveAs(F32, Only(Just(Lit(Midway)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(1.0000001))) |
| Give(Only(To(F32, Lit(Fraction(0, "1"))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(0.1))) |
| Give(Only(Just(Lit(Fraction(0, "1"))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(1) / to_f64(10))) |
| Compare(Equal, Just(A), Just(Lit(Fraction(0, "1")))) | F32 | F32 | Ratio(1, 10) | Ratio(0, 1) | Gives(Truth(true)) |
| Compare(Less, Just(A), To(F32, A)) | Real | Real | Ratio(1, 10) | Ratio(0, 1) | Gives(Truth(true)) |
| Compare(Less, Just(Lit(Fraction(0, "1"))), To(F32, A)) | Real | Real | Ratio(1, 10) | Ratio(0, 1) | Gives(Truth(false)) |

Division gives the true quotient: an Integer when it divides exactly and
a Real when it does not, on plain and on sized types alike.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Over, A, B))) | Integer | Integer | Ratio(6, 1) | Ratio(2, 1) | Gives(AnInteger("3")) |
| Give(Only(Op(Over, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(2, 1) | Gives(AReal(to_f64(3.5))) |
| Give(Only(Op(Over, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(2, 1) | Gives(AReal(to_f64(-3.5))) |
| Give(Only(Op(Over, A, B))) | Integer | Integer | Ratio(1, 1) | Ratio(10, 1) | Gives(AReal(to_f64(1) / to_f64(10))) |
| Give(Only(Op(Over, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(0, 1) | Fault |
| Give(Only(Op(Over, A, B))) | I64 | I64 | Beside(Low(I64), 0) | Ratio(-1, 1) | Gives(AnInteger("9223372036854775808")) |
| Give(Only(Op(Over, A, B))) | U8 | U8 | Ratio(7, 1) | Ratio(2, 1) | Gives(AReal(to_f64(3.5))) |
| Give(Only(Op(Over, A, B))) | U8 | I64 | Ratio(6, 1) | Ratio(-2, 1) | Gives(AnInteger("-3")) |
| Give(Only(Op(Over, A, B))) | Integer | Integer | Beside(Limit53, 1) | Ratio(2, 1) | Gives(AReal(to_f64(4503599627370496))) |
| Give(Only(Op(Over, A, B))) | Integer | Integer | Power(100) | Ratio(3, 1) | Gives(AReal(to_f64(6004799503160661) * to_f64(70368744177664))) |
| Give(Only(Op(Over, A, B))) | Integer | Integer | Power(100) | Power(98) | Gives(AnInteger("4")) |
| Give(Only(Op(Over, Lit(Fraction(7, "0")), Lit(Count(2))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(3.5))) |
| Give(Only(Op(Over, Lit(Fraction(6, "0")), Lit(Count(2))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(3.0))) |
| Give(Only(Op(Over, A, B))) | Real | Integer | Ratio(6, 1) | Ratio(0, 1) | Fault |
| Give(Only(Op(Over, A, B))) | F32 | F32 | Ratio(1, 1) | Ratio(3, 1) | Gives(AReal(to_f64(0.33333334))) |
| Give(Only(Op(Over, A, B))) | Number | Number | Beside(Nought, 2) | Beside(Nought, 1) | Gives(AnInteger("2")) |
| Give(Only(Op(Over, A, B))) | Number | Number | Ratio(2, 1) | Beside(Nought, 1) | Gives(AReal(to_f64(2.0))) |

Two to the power 100 over 3 is 6004799503160661 and a third, times two
to the power 46, and the third is rounded away.

Division that rounds. The first two words round down and the other two
toward zero.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Div, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(2, 1) | Gives(AnInteger("-4")) |
| Give(Only(Op(Mod, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(2, 1) | Gives(AnInteger("1")) |
| Give(Only(Op(Quot, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(2, 1) | Gives(AnInteger("-3")) |
| Give(Only(Op(Rem, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(2, 1) | Gives(AnInteger("-1")) |
| Give(Only(Op(Div, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(-2, 1) | Gives(AnInteger("-4")) |
| Give(Only(Op(Mod, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(-2, 1) | Gives(AnInteger("-1")) |
| Give(Only(Op(Quot, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(-2, 1) | Gives(AnInteger("-3")) |
| Give(Only(Op(Rem, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(-2, 1) | Gives(AnInteger("1")) |
| Give(Only(Op(Div, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(-2, 1) | Gives(AnInteger("3")) |
| Give(Only(Op(Mod, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(-2, 1) | Gives(AnInteger("-1")) |
| Give(Only(Op(Div, A, B))) | Integer | Integer | Ratio(6, 1) | Ratio(2, 1) | Gives(AnInteger("3")) |
| Give(Only(Op(Mod, A, B))) | Integer | Integer | Ratio(6, 1) | Ratio(2, 1) | Gives(AnInteger("0")) |
| Give(Only(Op(Div, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(0, 1) | Fault |
| Give(Only(Op(Mod, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(0, 1) | Fault |
| Give(Only(Op(Quot, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(0, 1) | Fault |
| Give(Only(Op(Rem, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(0, 1) | Fault |
| Give(Rounded(Floor, Op(Over, A, B))) | Integer | Integer | Ratio(-7, 1) | Ratio(2, 1) | Gives(AnInteger("-4")) |
| Give(Rounded(Floor, Op(Over, A, B))) | Integer | Integer | Ratio(6, 1) | Ratio(2, 1) | Gives(AnInteger("3")) |

The words stay in the sized type, so the answer must fit. They take
Integers only: a type for a Real is refused, and a Number that turns out
to be a Real is a fault.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Op(Div, A, B))) | I8 | I8 | Beside(Low(I8), 0) | Ratio(-1, 1) | Fault |
| Give(Only(Op(Quot, A, B))) | I8 | I8 | Beside(Low(I8), 0) | Ratio(-1, 1) | Fault |
| Give(Only(Op(Mod, A, B))) | I8 | I8 | Beside(Low(I8), 0) | Ratio(-1, 1) | Gives(AnInteger("0")) |
| Give(Only(Op(Div, A, B))) | I8 | I16 | Beside(Low(I8), 0) | Ratio(-1, 1) | Gives(AnInteger("128")) |
| Give(Only(Op(Div, A, Lit(Count(2))))) | U8 | U8 | Ratio(255, 1) | Ratio(0, 1) | Gives(AnInteger("127")) |
| Give(Only(Op(Div, A, B))) | Real | Integer | Ratio(7, 1) | Ratio(2, 1) | Refused |
| Give(Only(Op(Mod, A, B))) | F32 | F32 | Ratio(7, 1) | Ratio(2, 1) | Refused |
| Give(Only(Op(Rem, A, Lit(Fraction(2, "5"))))) | Integer | Integer | Ratio(7, 1) | Ratio(2, 1) | Refused |
| Give(Only(Op(Div, A, B))) | Number | Number | Power(3) | Beside(Nought, 2) | Gives(AnInteger("4")) |
| Give(Only(Op(Div, A, B))) | Number | Number | Ratio(8, 1) | Beside(Nought, 2) | Fault |

Rounding to an Integer.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(Whole(Floor, A))) | Real | Real | Ratio(5, 2) | Ratio(0, 1) | Gives(AnInteger("2")) |
| Give(Only(Whole(Ceil, A))) | Real | Real | Ratio(5, 2) | Ratio(0, 1) | Gives(AnInteger("3")) |
| Give(Only(Whole(Trunc, A))) | Real | Real | Ratio(5, 2) | Ratio(0, 1) | Gives(AnInteger("2")) |
| Give(Only(Whole(Round, A))) | Real | Real | Ratio(5, 2) | Ratio(0, 1) | Gives(AnInteger("3")) |
| Give(Only(Whole(Floor, A))) | Real | Real | Ratio(-5, 2) | Ratio(0, 1) | Gives(AnInteger("-3")) |
| Give(Only(Whole(Ceil, A))) | Real | Real | Ratio(-5, 2) | Ratio(0, 1) | Gives(AnInteger("-2")) |
| Give(Only(Whole(Trunc, A))) | Real | Real | Ratio(-5, 2) | Ratio(0, 1) | Gives(AnInteger("-2")) |
| Give(Only(Whole(Round, A))) | Real | Real | Ratio(-5, 2) | Ratio(0, 1) | Gives(AnInteger("-3")) |
| Give(Only(Whole(Round, A))) | Real | Real | Ratio(1, 2) | Ratio(0, 1) | Gives(AnInteger("1")) |
| Give(Only(Whole(Round, A))) | Real | Real | Ratio(-1, 2) | Ratio(0, 1) | Gives(AnInteger("-1")) |
| Give(Only(Whole(Round, A))) | Real | Real | Ratio(7, 2) | Ratio(0, 1) | Gives(AnInteger("4")) |
| Give(Only(Whole(Round, A))) | Real | Real | Ratio(12, 5) | Ratio(0, 1) | Gives(AnInteger("2")) |
| Give(Only(Whole(Round, A))) | F32 | F32 | Ratio(13, 5) | Ratio(0, 1) | Gives(AnInteger("3")) |
| Give(Only(Whole(Round, A))) | Real | Real | Ratio(3, 1) | Ratio(0, 1) | Gives(AnInteger("3")) |
| Give(Only(Whole(Round, A))) | Integer | Integer | Ratio(3, 1) | Ratio(0, 1) | Gives(AnInteger("3")) |
| Give(Only(Whole(Floor, A))) | Real | Real | Power(100) | Ratio(0, 1) | Gives(AnInteger("1267650600228229401496703205376")) |
| Give(Negated(Whole(Round, Lit(Fraction(2, "5"))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AnInteger("-3")) |
| Give(Only(Whole(Round, A))) | Number | Number | Ratio(5, 2) | Ratio(0, 1) | Gives(AnInteger("3")) |

The name of a sized type, over a number.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Give(Only(To(U8, Lit(Count(200))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AnInteger("200")) |
| Give(Only(To(U8, Lit(Count(300))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Fault |
| Give(Only(To(U8, A))) | Integer | Integer | Ratio(255, 1) | Ratio(0, 1) | Gives(AnInteger("255")) |
| Give(Only(To(U8, A))) | Integer | Integer | Ratio(256, 1) | Ratio(0, 1) | Fault |
| Give(Only(To(U8, A))) | Integer | Integer | Ratio(-1, 1) | Ratio(0, 1) | Fault |
| Give(Only(To(I64, A))) | Integer | Integer | Beside(High(I64), 1) | Ratio(0, 1) | Fault |
| Give(Only(To(I64, A))) | U64 | U64 | Beside(High(I64), 0) | Ratio(0, 1) | Gives(AnInteger("9223372036854775807")) |
| Give(Only(To(I8, A))) | U8 | U8 | Ratio(128, 1) | Ratio(0, 1) | Fault |
| Give(Only(To(U8, A))) | Number | Number | Beside(Nought, 2) | Ratio(0, 1) | Gives(AnInteger("2")) |
| Give(Only(To(U8, A))) | Number | Number | Ratio(2, 1) | Ratio(0, 1) | Fault |
| Give(Only(To(U8, A))) | Real | Real | Ratio(2, 1) | Ratio(0, 1) | Refused |
| Give(Only(To(U8, Lit(Fraction(2, "5"))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Refused |
| Give(As(U8, Whole(Round, A))) | Real | Real | Ratio(5, 2) | Ratio(0, 1) | Gives(AnInteger("3")) |
| Give(Only(To(F32, A))) | Real | Real | Ratio(1, 10) | Ratio(0, 1) | Gives(AReal(to_f64(0.1))) |
| Give(Only(To(F32, A))) | Integer | Integer | Beside(Limit24, 1) | Ratio(0, 1) | Gives(AReal(to_f64(16777216))) |
| Give(Only(To(F32, A))) | Integer | Integer | Beside(Limit24, 2) | Ratio(0, 1) | Gives(AReal(to_f64(16777218))) |
| Give(Only(To(F32, Lit(Long)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(16777216))) |
| Give(Only(To(F32, Lit(Huge)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(9007199254740992))) |
| Give(Only(To(F32, A))) | Real | Real | Power(127) | Ratio(0, 1) | Gives(AReal(to_f64(170141180000000000000000000000000000000.0))) |
| Give(Only(To(F32, A))) | Real | Real | Power(128) | Ratio(0, 1) | Fault |
| Give(Only(To(F32, A))) | Integer | Integer | Power(128) | Ratio(0, 1) | Fault |
| Give(Only(To(F64, A))) | Integer | Integer | Beside(Limit53, 1) | Ratio(0, 1) | Gives(AReal(to_f64(9007199254740992))) |
| Give(Only(To(F64, A))) | Integer | Integer | Beside(Limit53, 2) | Ratio(1, 1) | Gives(AReal(to_f64(9007199254740994))) |
| Give(Only(To(F64, A))) | Real | Real | Ratio(1, 10) | Ratio(0, 1) | Gives(AReal(to_f64(1) / to_f64(10))) |
| Give(Only(To(Integer, A))) | Number | Number | Beside(Nought, 2) | Ratio(0, 1) | Refused |
| Give(Only(To(Real, A))) | Integer | Integer | Ratio(2, 1) | Ratio(0, 1) | Refused |
| Give(Only(To(Natural, A))) | Integer | Integer | Ratio(2, 1) | Ratio(0, 1) | Refused |
| Give(Only(To(Number, A))) | Integer | Integer | Ratio(2, 1) | Ratio(0, 1) | Refused |

A number used where another type is needed. Here the result type is the
type needed.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| GiveAs(Integer, Only(Op(Over, A, B))) | Integer | Integer | Ratio(6, 1) | Ratio(2, 1) | Gives(AnInteger("3")) |
| GiveAs(Integer, Only(Op(Over, A, B))) | Integer | Integer | Ratio(7, 1) | Ratio(2, 1) | Fault |
| GiveAs(Integer, Only(Just(A))) | Number | Number | Beside(Nought, 2) | Ratio(0, 1) | Gives(AnInteger("2")) |
| GiveAs(Integer, Only(Just(A))) | Number | Number | Ratio(3, 1) | Ratio(0, 1) | Fault |
| GiveAs(Integer, Only(Just(A))) | Real | Real | Ratio(3, 1) | Ratio(0, 1) | Refused |
| GiveAs(Integer, Only(Just(A))) | F32 | F32 | Ratio(3, 1) | Ratio(0, 1) | Refused |
| GiveAs(Integer, Only(Just(Lit(Fraction(7, "0"))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Refused |
| GiveAs(Integer, Only(Just(A))) | U8 | U8 | Ratio(3, 1) | Ratio(0, 1) | Gives(AnInteger("3")) |
| GiveAs(Natural, Only(Op(Minus, A, B))) | Natural | Natural | Ratio(5, 1) | Ratio(3, 1) | Gives(AnInteger("2")) |
| GiveAs(Natural, Only(Op(Minus, A, B))) | Natural | Natural | Ratio(3, 1) | Ratio(5, 1) | Fault |
| GiveAs(Natural, Only(Just(A))) | I8 | I8 | Ratio(-1, 1) | Ratio(0, 1) | Fault |
| GiveAs(Natural, Only(Opposite(Lit(Count(1))))) | I8 | I8 | Ratio(0, 1) | Ratio(0, 1) | Fault |
| GiveAs(Real, Only(Just(A))) | Integer | Integer | Ratio(3, 1) | Ratio(0, 1) | Gives(AReal(to_f64(3.0))) |
| GiveAs(Real, Only(Just(A))) | Integer | Integer | Beside(Limit53, 1) | Ratio(0, 1) | Fault |
| GiveAs(Real, Only(Op(Over, A, B))) | Integer | Integer | Ratio(6, 1) | Ratio(2, 1) | Gives(AReal(to_f64(3.0))) |
| GiveAs(Real, Only(Just(Lit(Count(5))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(5.0))) |
| GiveAs(Real, Only(Just(A))) | F32 | F32 | Ratio(1, 10) | Ratio(0, 1) | Gives(AReal(to_f64(0.1))) |
| GiveAs(U8, Only(Just(Lit(Count(200))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AnInteger("200")) |
| GiveAs(U8, Only(Just(Lit(Count(300))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Refused |
| GiveAs(U8, Only(Just(A))) | Integer | Integer | Ratio(3, 1) | Ratio(0, 1) | Refused |
| GiveAs(U8, Only(Just(A))) | Number | Number | Beside(Nought, 2) | Ratio(0, 1) | Refused |
| GiveAs(U8, Only(Just(A))) | U16 | U16 | Ratio(3, 1) | Ratio(0, 1) | Refused |
| GiveAs(U16, Only(Just(A))) | U8 | U8 | Ratio(3, 1) | Ratio(0, 1) | Gives(AnInteger("3")) |
| GiveAs(I16, Only(Just(A))) | U8 | U8 | Ratio(3, 1) | Ratio(0, 1) | Refused |
| GiveAs(I16, Only(To(I16, A))) | U8 | U8 | Ratio(3, 1) | Ratio(0, 1) | Gives(AnInteger("3")) |
| GiveAs(I64, Only(Op(Plus, A, B))) | I64 | U64 | Ratio(3, 1) | Ratio(3, 1) | Refused |
| GiveAs(I32, Only(Just(Lit(Fraction(1, "5"))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Refused |
| GiveAs(F32, Only(Just(Lit(Fraction(0, "1"))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(0.1))) |
| GiveAs(F32, Only(Just(Lit(Count(4))))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Gives(AReal(to_f64(4.0))) |
| GiveAs(F32, Only(Just(Lit(Long)))) | Real | Real | Ratio(0, 1) | Ratio(0, 1) | Refused |
| GiveAs(F64, Only(Just(A))) | F32 | F32 | Ratio(1, 10) | Ratio(0, 1) | Gives(AReal(to_f64(0.1))) |
| GiveAs(F32, Only(Just(A))) | F64 | F64 | Ratio(1, 2) | Ratio(0, 1) | Refused |
| GiveAs(F64, Only(Just(A))) | Real | Real | Ratio(1, 2) | Ratio(0, 1) | Refused |
| GiveAs(F64, Only(To(F64, A))) | Real | Real | Ratio(1, 2) | Ratio(0, 1) | Gives(AReal(to_f64(0.5))) |
| GiveAs(F32, Only(Op(Times, A, B))) | F32 | Integer | Ratio(1, 2) | Ratio(3, 1) | Refused |
| GiveAs(F32, As(F32, Op(Times, A, B))) | F32 | Integer | Ratio(1, 2) | Ratio(3, 1) | Gives(AReal(to_f64(1.5))) |

Comparison is exact. Two to the power 53 as a Real is below the Integer
one more, though no Real is equal to that Integer.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Compare(Less, Just(A), Just(B)) | Real | Integer | Power(53) | Beside(Limit53, 1) | Gives(Truth(true)) |
| Compare(AtLeast, Just(A), Just(B)) | Real | Integer | Power(53) | Beside(Limit53, 1) | Gives(Truth(false)) |
| Compare(AtMost, Just(A), Just(B)) | Integer | Real | Beside(Limit53, 0) | Power(53) | Gives(Truth(true)) |
| Compare(More, Just(A), Just(B)) | Integer | Real | Ratio(3, 1) | Ratio(5, 2) | Gives(Truth(true)) |
| Compare(Less, Just(A), Just(B)) | Integer | Real | Ratio(-3, 1) | Ratio(-5, 2) | Gives(Truth(true)) |
| Compare(Less, Just(A), Just(B)) | Integer | Real | Ratio(-2, 1) | Ratio(-5, 2) | Gives(Truth(false)) |
| Compare(AtMost, Just(A), Just(Lit(Count(4)))) | F32 | F32 | Ratio(4, 1) | Ratio(0, 1) | Gives(Truth(true)) |
| Compare(Less, Just(A), Just(B)) | F32 | F64 | Ratio(1, 10) | Ratio(1, 10) | Gives(Truth(false)) |
| Compare(More, Just(A), Just(B)) | F32 | F64 | Ratio(1, 10) | Ratio(1, 10) | Gives(Truth(true)) |

Equality is refused beside a plain Real, written or not. It is allowed
between Integers and between sized types, and a Number is checked by its
value.

| body | a | b | x | y | result |
|---|---|---|---|---|---|
| Compare(Equal, Just(A), Just(B)) | Real | Real | Ratio(1, 2) | Ratio(1, 2) | Refused |
| Compare(Unequal, Just(A), Just(B)) | Real | Real | Ratio(1, 2) | Ratio(1, 2) | Refused |
| Compare(Equal, Just(A), Just(B)) | Real | Integer | Ratio(3, 1) | Ratio(3, 1) | Refused |
| Compare(Equal, Just(A), Just(B)) | Real | F64 | Ratio(3, 1) | Ratio(3, 1) | Refused |
| Compare(Equal, Just(A), Just(Lit(Fraction(3, "0")))) | Integer | Integer | Ratio(3, 1) | Ratio(0, 1) | Refused |
| Compare(Equal, Just(A), Just(Lit(Count(3)))) | Real | Real | Ratio(3, 1) | Ratio(0, 1) | Refused |
| Compare(Equal, Op(Times, A, B), Just(A)) | F32 | Integer | Ratio(3, 1) | Ratio(1, 1) | Refused |
| Compare(Equal, Just(A), Just(B)) | Integer | U8 | Ratio(3, 1) | Ratio(3, 1) | Gives(Truth(true)) |
| Compare(Unequal, Just(A), Just(B)) | I8 | U64 | Ratio(3, 1) | Ratio(3, 1) | Gives(Truth(false)) |
| Compare(Equal, Just(A), Just(B)) | F32 | F32 | Ratio(1, 10) | Ratio(1, 10) | Gives(Truth(true)) |
| Compare(Equal, Just(A), Just(B)) | F32 | F64 | Ratio(1, 10) | Ratio(1, 10) | Gives(Truth(false)) |
| Compare(Equal, Just(A), Just(B)) | F32 | F64 | Ratio(1, 2) | Ratio(1, 2) | Gives(Truth(true)) |
| Compare(Equal, Just(A), Just(B)) | F64 | Integer | Power(53) | Beside(Limit53, 1) | Gives(Truth(false)) |
| Compare(Equal, Just(A), Just(B)) | F64 | Integer | Power(53) | Beside(Limit53, 0) | Gives(Truth(true)) |
| Compare(Equal, Just(A), Just(Lit(Fraction(0, "5")))) | F32 | F32 | Ratio(1, 2) | Ratio(0, 1) | Gives(Truth(true)) |
| Compare(Equal, Opposite(A), Just(A)) | F64 | F64 | Ratio(0, 1) | Ratio(0, 1) | Gives(Truth(true)) |
| Compare(Equal, Just(A), Just(Lit(Count(2)))) | Number | Number | Beside(Nought, 2) | Ratio(0, 1) | Gives(Truth(true)) |
| Compare(Equal, Just(A), Just(Lit(Count(2)))) | Number | Number | Ratio(2, 1) | Ratio(0, 1) | Fault |
| Compare(Equal, Op(Over, A, B), Just(Lit(Count(3)))) | Integer | Integer | Ratio(6, 1) | Ratio(2, 1) | Gives(Truth(true)) |
| Compare(Equal, Op(Over, A, B), Just(Lit(Count(3)))) | Integer | Integer | Ratio(7, 1) | Ratio(2, 1) | Fault |

## What always holds

What is left over is the first number less the quotient times the
second, for the pair that rounds down and for the pair that rounds
toward zero, and it is smaller than the second. Dividing by zero is a
fault each way. These are asked of Integers a step or two from a centre.

```spec
define all_digits(t: text) -> bool
  = len(t) == 0 or (contains("0123456789", char_at(t, 0)) and all_digits(slice(t, 1, len(t))))

define is_whole_answer(o: Outcome) -> bool
  = match o
      | Gives(AnInteger(t)) -> if starts_with(t, "-") then len(t) > 1 and all_digits(slice(t, 1, len(t)))
                               else len(t) > 0 and all_digits(t)
      | else                -> false

-- The Integer an answer gives.
define read_back(o: Outcome) -> big
  where is_whole_answer(o)
  = match o
      | Gives(AnInteger(t)) -> if starts_with(t, "-") then -big_of(slice(t, 1, len(t))) else big_of(t)
      | else                -> to_big(0)

define integer_given(g: Given) -> big
  = match handed_to(Integer, g)
      | Int(n) -> n
      | Flt(_) -> to_big(0)

define divides_back(quotient: Operator, rest: Operator, x: Given, y: Given) -> bool
  = let q = number_outcome(Give(Only(Op(quotient, A, B))), Integer, Integer, x, y) in
    let r = number_outcome(Give(Only(Op(rest, A, B))), Integer, Integer, x, y) in
    if integer_given(y) == to_big(0) then q == Fault and r == Fault
    else is_whole_answer(q) and is_whole_answer(r)
         and read_back(q) * integer_given(y) + read_back(r) == integer_given(x)
         and abs(read_back(r)) < abs(integer_given(y))

property for all c: Centre, s: Step, d: Centre, t: Step:
  divides_back(Div, Mod, Beside(c, s), Beside(d, t))

property for all c: Centre, s: Step, d: Centre, t: Step:
  divides_back(Quot, Rem, Beside(c, s), Beside(d, t))
```

What is left after rounding down is never on the other side of zero from
the second number. What is left after rounding toward zero is never on
the other side from the first.

```spec
define same_side(x: big, y: big) -> bool
  = x == to_big(0) or (x < to_big(0)) == (y < to_big(0))

define left_over(rest: Operator, x: Given, y: Given) -> big
  where (rest == Mod or rest == Rem) and integer_given(y) != to_big(0)
  = read_back(number_outcome(Give(Only(Op(rest, A, B))), Integer, Integer, x, y))

property for all c: Centre, s: Step, d: Centre, t: Step:
  integer_given(Beside(d, t)) == to_big(0)
  or (same_side(left_over(Mod, Beside(c, s), Beside(d, t)), integer_given(Beside(d, t)))
      and same_side(left_over(Rem, Beside(c, s), Beside(d, t)), integer_given(Beside(c, s))))
```

A product divided by one of its two numbers gives the other back, as an
Integer. The body here is `((a * b) / b)`.

```spec
property for all c: Centre, s: Step, d: Centre, t: Step:
  number_outcome(Give(Two(Over, Op(Times, A, B), Just(B))), Integer, Integer, Beside(c, s), Beside(d, t))
  == (if integer_given(Beside(d, t)) == to_big(0) then Fault
      else Gives(AnInteger(to_text(integer_given(Beside(c, s))))))
```

A Real is never below the Integer it rounds down to, nor above the one
it rounds up to, and rounding toward zero never takes it further from
zero. The bodies are `floor(a) <= a`, `ceil(a) >= a` and the like.

```spec
term Few: int, -40..40

define truly(c: Comparison, r: Rounding, t: Few, b: Bottom) -> bool
  = number_outcome(Compare(c, Whole(r, A), Just(A)), Real, Real, Ratio(t, b), Ratio(0, 1)) == Gives(Truth(true))

property for all t: Few, b: Bottom:
  truly(AtMost, Floor, t, b) and truly(AtLeast, Ceil, t, b)
  and (if t < 0 then truly(AtLeast, Trunc, t, b) else truly(AtMost, Trunc, t, b))
```

A Natural less a Natural is never a fault. In a `U8` it is one exactly
when the second is the larger. Both are proved for every pair up to 40.

```spec
term Byte: int, 0..40

property for all m: Byte, n: Byte:
  number_outcome(Give(Only(Op(Minus, A, B))), Natural, Natural, Ratio(m, 1), Ratio(n, 1))
  == Gives(AnInteger(to_text(m - n)))

property for all m: Byte, n: Byte:
  number_outcome(Give(Only(Op(Minus, A, B))), U8, U8, Ratio(m, 1), Ratio(n, 1))
  == (if m < n then Fault else Gives(AnInteger(to_text(m - n))))
```

Whether a spec is refused does not depend on the numbers asked.

```spec
property for all body: Body, a: Kind, b: Kind, x: Given, y: Given:
  (number_outcome(body, a, b, x, y) == Refused)
  == (number_outcome(body, a, b, Ratio(0, 1), Ratio(0, 1)) == Refused)
```

## Which values a type admits

An argument that does not belong to the type of its parameter is
rejected, as one outside the range of a term is. The tool is given this
spec, with the type written in:

```
requirement f(a: TYPE) -> TYPE
  = a
```

It is asked for f of a number, handed over as the Integer or the Real it
is, and `number_admitted` says whether the number is let in. An `Offer`
is the number:

- `Exactly` is a small Integer, and `Edge` an Integer a step or two from
  a centre. `TwoTo` is two to a power, as an Integer.
- `Share` is the Real nearest to one Integer over another. It is a
  Real even when it is whole: `Share(4, 2)` is 2.0. `RealTwoTo` is two to
  a power, as a Real.

```spec
term Reach: int, -300..300

term Offer:
  | Exactly(Reach)
  | Edge(Centre, Step)
  | TwoTo(Exponent)
  | Share(Top, Bottom)
  | RealTwoTo(Exponent)

define offered(o: Offer) -> Val
  = match o
      | Exactly(n)   -> Int(to_big(n))
      | Edge(c, s)   -> Int(centre(c) + to_big(s))
      | TwoTo(k)     -> Int(doubled(k))
      | Share(t, b)  -> Flt(to_f64(t) / to_f64(b))
      | RealTwoTo(k) -> Flt(raised(to_f64(1), k))

requirement number_admitted(kind: Kind, offer: Offer) -> bool
  = admits(kind, offered(offer))
```

## Examples: number_admitted

| kind | offer | result |
|---|---|---|
| U8 | Exactly(200) | true |
| U16 | Exactly(200) | true |
| U64 | Exactly(200) | true |
| Natural | Exactly(200) | true |
| I8 | Exactly(200) | false |
| I16 | Exactly(200) | true |
| Integer | Exactly(200) | true |
| Number | Exactly(200) | true |
| Real | Exactly(200) | false |
| F64 | Exactly(200) | false |
| F32 | Exactly(200) | false |
| I8 | Exactly(-5) | true |
| I64 | Exactly(-5) | true |
| Integer | Exactly(-5) | true |
| Number | Exactly(-5) | true |
| Natural | Exactly(-5) | false |
| U8 | Exactly(-5) | false |
| U64 | Exactly(-5) | false |
| Natural | TwoTo(100) | true |
| Integer | TwoTo(100) | true |
| Number | TwoTo(100) | true |
| U64 | TwoTo(100) | false |
| I64 | TwoTo(100) | false |
| U8 | Exactly(255) | true |
| U8 | Exactly(256) | false |
| I8 | Exactly(-128) | true |
| I8 | Exactly(-129) | false |
| I8 | Exactly(127) | true |
| I8 | Exactly(128) | false |
| I64 | Edge(High(I64), 0) | true |
| I64 | Edge(High(I64), 1) | false |
| I64 | Edge(Low(I64), -1) | false |
| U64 | Edge(High(U64), 0) | true |
| U64 | Edge(High(U64), 1) | false |
| U64 | TwoTo(63) | true |
| I64 | TwoTo(63) | false |
| F32 | Share(3, 2) | true |
| F64 | Share(3, 2) | true |
| Real | Share(3, 2) | true |
| Number | Share(3, 2) | true |
| Integer | Share(3, 2) | false |
| Integer | Share(4, 2) | false |
| Natural | Share(4, 2) | false |
| U8 | Share(4, 2) | false |
| F32 | Share(1, 10) | false |
| F64 | Share(1, 10) | true |
| Real | Share(1, 10) | true |
| Number | Share(1, 10) | true |
| F32 | RealTwoTo(127) | true |
| F32 | RealTwoTo(128) | false |
| F64 | RealTwoTo(128) | true |
| F32 | Share(0, 1) | true |

## What the checker accepts

Each `Trial` is a spec of one or two lines, which `number_trial` spells
out, and `number_accepted` says whether the checker accepts it. The tool
is given those lines as a whole spec and asked only whether it is one.

The rules, beyond those above:

- The fourteen names are the types for a number. The three older names
  for an Integer are no longer types, and a spec that uses one is
  refused.
- A term may be any of the fourteen, with or without a range. The two
  ends of a range are written numbers, and each must be one the type
  could take on: an Integer inside the type for a type for an Integer,
  and any written number for a type for a Real. A range may reach as far
  as its type does, so a range on an Integer may be of any length.
- A number of any length may be written.
- The four words for division that rounds are reserved, and so are the
  names of the fourteen types. None can be the name of anything. `%` is
  no longer an operator.
- The fourth rounding word is a built-in function beside `floor`, `ceil`
  and `trunc`, and no definition may take its name.
- A written Integer may stand in a pattern where the value is of a type
  for an Integer, whatever its length. A written Real may not stand in a
  pattern, since that would be an equality.

```spec
term Trial:
  | PlainTypes
  | SignedTypes
  | UnsignedTypes
  | RealTypes
  | RangedInteger
  | RangedNatural
  | RangedReal
  | RangedRealWithPoints
  | RangedSized
  | RangedSingle
  | LongRange
  | LongNumber
  | WrittenAsSized
  | WrittenAsSingle
  | WrittenCountAsSingle
  | CountAsReal
  | SingleBesideCount
  | NaturalLess
  | NaturalLessAsNatural
  | MinusOneAsNatural
  | SizedMeet
  | RealsMeet
  | SignsMeet
  | SingleTimesCount
  | NarrowedAgain
  | FourWords
  | WordsBind
  | TrueQuotient
  | QuotientAsPosition
  | FloorOfQuotient
  | FourRoundings
  | OrderOfIntegerAndReal
  | EqualSingles
  | EqualSizedReals
  | EqualIntegerAndSized
  | EqualNumber
  | IntegerInPattern
  | LongInPattern
  | OldInt
  | OldBig
  | OldBigint
  | NarrowUnwritten
  | IntegerAsSized
  | NumberAsSized
  | DoubleAsSingle
  | RealAsDouble
  | SingleTimesCountAsSingle
  | UnsignedAsSigned
  | SignsMeetAsSized
  | RealAsInteger
  | RealAsPosition
  | WrittenRealAsInteger
  | TooLargeForSized
  | FractionAsSized
  | EqualReals
  | UnequalReals
  | EqualRealAndCount
  | EqualIntegerAndWrittenReal
  | EqualRoots
  | WordOnReals
  | WordOnSingles
  | PercentSign
  | WordAsName
  | WordAsDefinition
  | TypeAsName
  | TypeAsDefinition
  | RoundAsDefinition
  | RangeOutsideSized
  | RangeBelowNatural
  | RangeOfFractionsOnInteger
  | RealInPattern
  | TooLargeInPattern

requirement number_trial(trial: Trial) -> text
  = match trial
      | PlainTypes                 -> "define h(a: number, b: integer, c: natural, d: real) -> number = a + b + c + d\n"
      | SignedTypes                -> "define h(a: i8, b: i16, c: i32, d: i64) -> i64 = a + b + c + d\n"
      | UnsignedTypes              -> "define h(a: u8, b: u16, c: u32, d: u64) -> u64 = a + b + c + d\n"
      | RealTypes                  -> "define h(a: f32, b: f64) -> f64 = a * b\n"
      | RangedInteger              -> "term Index: integer, 0..90\ndefine h(i: Index) -> integer = i + 1\n"
      | RangedNatural              -> "term Count: natural, 1..12\ndefine h(c: Count) -> natural = c * 2\n"
      | RangedReal                 -> "term Pixels: real, -4096..4096\ndefine h(p: Pixels) -> real = p * p\n"
      | RangedRealWithPoints       -> "term Share: real, 0.0..1.5\ndefine h(s: Share) -> real = s + s\n"
      | RangedSized                -> "term Level: u8, 0..200\ndefine h(l: Level) -> u8 = l\n"
      | RangedSingle               -> "term Force: f32, 0..4.5\ndefine h(x: Force) -> f32 = x\n"
      | LongRange                  -> "term Count: integer, 0..99999999999999999999\ndefine h(c: Count) -> integer = c\n"
      | LongNumber                 -> "define h() -> integer = 340282366920938463463374607431768211456\n"
      | WrittenAsSized             -> "define h() -> u8 = 200\n"
      | WrittenAsSingle            -> "define h() -> f32 = 0.1\n"
      | WrittenCountAsSingle       -> "define h() -> f32 = 4\n"
      | CountAsReal                -> "define h(n: integer) -> real = n\n"
      | SingleBesideCount          -> "define h(distance: f32) -> bool = distance <= 4\n"
      | NaturalLess                -> "define h(a: natural, b: natural) -> integer = a - b\n"
      | NaturalLessAsNatural       -> "define h(a: natural, b: natural) -> natural = a - b\n"
      | MinusOneAsNatural          -> "define h() -> natural = -1\n"
      | SizedMeet                  -> "define h(a: i32, b: i64) -> i64 = a + b\n"
      | RealsMeet                  -> "define h(a: f32, b: f64) -> f64 = a * b\n"
      | SignsMeet                  -> "define h(a: i64, b: u64) -> integer = a + b\n"
      | SingleTimesCount           -> "define h(speed: f32, count: integer) -> real = speed * count\n"
      | NarrowedAgain              -> "define h(speed: f32, count: integer) -> f32 = f32(speed * count)\n"
      | FourWords                  -> "define h(a: integer, b: integer) -> integer = a div b + a mod b + a quot b + a rem b\n"
      | WordsBind                  -> "define h(a: integer, b: integer) -> integer = a + b div 2 * 3 mod 5\n"
      | TrueQuotient               -> "define h(a: integer, b: integer) -> number = a / b\n"
      | QuotientAsPosition         -> "define h(l: list of integer, n: natural) -> integer = at(l, n / 2)\n"
      | FloorOfQuotient            -> "define h(low: integer, high: integer) -> integer = floor((low + high) / 2)\n"
      | FourRoundings              -> "define h(x: real) -> integer = floor(x) + ceil(x) + trunc(x) + round(x)\n"
      | OrderOfIntegerAndReal      -> "define h(n: integer, x: real) -> bool = n < x or x <= n or n > x or x >= n\n"
      | EqualSingles               -> "define h(a: f32, b: f32) -> bool = a == b or a != b\n"
      | EqualSizedReals            -> "define h(a: f32, b: f64) -> bool = a == b\n"
      | EqualIntegerAndSized       -> "define h(a: integer, b: u8) -> bool = a == b\n"
      | EqualNumber                -> "define h(a: number) -> bool = a == 3\n"
      | IntegerInPattern           -> "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(0) -> 1 | else -> 2\n"
      | LongInPattern              -> "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(99999999999999999999) -> 1 | else -> 2\n"
      | OldInt                     -> "define h(a: int) -> int = a\n"
      | OldBig                     -> "define h(a: big) -> big = a\n"
      | OldBigint                  -> "define h(a: bigint) -> bigint = a\n"
      | NarrowUnwritten            -> "define h(a: i64) -> i32 = a\n"
      | IntegerAsSized             -> "define h(a: integer) -> i64 = a\n"
      | NumberAsSized              -> "define h(a: number) -> u8 = a\n"
      | DoubleAsSingle             -> "define h(a: f64) -> f32 = a\n"
      | RealAsDouble               -> "define h(x: real) -> f64 = x\n"
      | SingleTimesCountAsSingle   -> "define h(speed: f32, count: integer) -> f32 = speed * count\n"
      | UnsignedAsSigned           -> "define h(a: u8) -> i16 = a\n"
      | SignsMeetAsSized           -> "define h(a: i64, b: u64) -> i64 = a + b\n"
      | RealAsInteger              -> "define h(x: real) -> integer = x\n"
      | RealAsPosition             -> "define h(l: list of integer, x: real) -> integer = at(l, x)\n"
      | WrittenRealAsInteger       -> "define h() -> integer = 7.0\n"
      | TooLargeForSized           -> "define h() -> u8 = 300\n"
      | FractionAsSized            -> "define h() -> i32 = 1.5\n"
      | EqualReals                 -> "define h(x: real, y: real) -> bool = x == y\n"
      | UnequalReals               -> "define h(x: real, y: real) -> bool = x != y\n"
      | EqualRealAndCount          -> "define h(x: real) -> bool = x == 3\n"
      | EqualIntegerAndWrittenReal -> "define h(n: integer) -> bool = n == 3.0\n"
      | EqualRoots                 -> "define h(x: real) -> bool = sqrt(x) * sqrt(x) == x\n"
      | WordOnReals                -> "define h(x: real, y: real) -> real = x div y\n"
      | WordOnSingles              -> "define h(x: f32, y: f32) -> f32 = x mod y\n"
      | PercentSign                -> "define h(a: integer, b: integer) -> integer = a % b\n"
      | WordAsName                 -> "define h(div: integer) -> integer = div\n"
      | WordAsDefinition           -> "define rem(a: integer) -> integer = a\n"
      | TypeAsName                 -> "define h(real: integer) -> integer = real\n"
      | TypeAsDefinition           -> "define natural(a: integer) -> integer = a\n"
      | RoundAsDefinition          -> "define round(a: integer) -> integer = a\n"
      | RangeOutsideSized          -> "term Level: u8, 0..300\ndefine h(l: Level) -> u8 = l\n"
      | RangeBelowNatural          -> "term Count: natural, -1..5\ndefine h(c: Count) -> natural = c\n"
      | RangeOfFractionsOnInteger  -> "term Index: integer, 0.5..2\ndefine h(i: Index) -> integer = i\n"
      | RealInPattern              -> "term Box: Holds(real)\ndefine h(b: Box) -> integer = match b | Holds(1.5) -> 1 | else -> 2\n"
      | TooLargeInPattern          -> "term Box: Holds(u8)\ndefine h(b: Box) -> integer = match b | Holds(300) -> 1 | else -> 2\n"

requirement number_accepted(trial: Trial) -> bool
  = match trial
      | PlainTypes | SignedTypes | UnsignedTypes | RealTypes -> true
      | RangedInteger | RangedNatural | RangedReal | RangedRealWithPoints -> true
      | RangedSized | RangedSingle | LongRange | LongNumber -> true
      | WrittenAsSized | WrittenAsSingle | WrittenCountAsSingle | CountAsReal -> true
      | SingleBesideCount | NaturalLess | NaturalLessAsNatural | MinusOneAsNatural -> true
      | SizedMeet | RealsMeet | SignsMeet | SingleTimesCount | NarrowedAgain -> true
      | FourWords | WordsBind | TrueQuotient | QuotientAsPosition | FloorOfQuotient -> true
      | FourRoundings | OrderOfIntegerAndReal -> true
      | EqualSingles | EqualSizedReals | EqualIntegerAndSized | EqualNumber -> true
      | IntegerInPattern | LongInPattern -> true
      | else -> false
```

## Examples: number_accepted

| trial | result |
|---|---|
| PlainTypes | true |
| RangedReal | true |
| LongRange | true |
| LongNumber | true |
| WrittenAsSingle | true |
| CountAsReal | true |
| SingleBesideCount | true |
| NaturalLessAsNatural | true |
| MinusOneAsNatural | true |
| SingleTimesCount | true |
| NarrowedAgain | true |
| FourWords | true |
| QuotientAsPosition | true |
| EqualSizedReals | true |
| EqualNumber | true |
| OldInt | false |
| OldBig | false |
| OldBigint | false |
| NarrowUnwritten | false |
| IntegerAsSized | false |
| RealAsDouble | false |
| SingleTimesCountAsSingle | false |
| UnsignedAsSigned | false |
| RealAsInteger | false |
| RealAsPosition | false |
| WrittenRealAsInteger | false |
| TooLargeForSized | false |
| FractionAsSized | false |
| EqualReals | false |
| EqualRealAndCount | false |
| EqualIntegerAndWrittenReal | false |
| EqualRoots | false |
| WordOnReals | false |
| PercentSign | false |
| WordAsName | false |
| TypeAsName | false |
| RoundAsDefinition | false |
| RangeOutsideSized | false |
| RangeBelowNatural | false |
| RealInPattern | false |

`MinusOneAsNatural` is accepted because going down among the plain types
is checked by the value: the checker lets it through, and asking for it
is a fault.

## Inputs made up for each type

`shall hold` and `shall match` invent the inputs they try. This is how
they are meant to be made up. The generator has no one right answer, so
none of it is asked here: see below.

- An Integer or a Natural without a range: mostly small numbers, with
  zero, one and minus one often among them; some at the two ends of each
  sized type and a step past them; some at and around the last Integer
  that 64 bits of precision count without a gap; and a few of many
  digits. A Natural is never below zero.
- An Integer or a Natural with a range: its two ends and the numbers
  next to them often, zero when it is inside, and the rest spread over
  the range. When there are few enough values, every one is tried.
- A sized type for an Integer: its two ends and the numbers next to
  them, zero, one and minus one, and the rest spread over the type.
- A Real: Reals with nothing after the point, those and a half, the two ends of the range
  when there is one, numbers spread between, and some the next Real
  above or below one of those. Without a range, a few very large and
  very small ones. Never an infinity and never not a number.
- A sized type for a Real: as for a Real, at its own precision, with the
  largest and the smallest it holds among them, and both zeros.
- A Number: an Integer about half the time and a Real the other half,
  each made up as above. A Real that happens to be whole is offered as a
  Real.

## Not checked

- Which inputs are generated. A test should check that every generated
  value belongs to its type, as `number_admitted` has it; that a Number
  parameter is offered both Integers and Reals within a few hundred
  tries; that an Integer without a range is offered a number past the
  ends of 64 bits; and that a value made to break a type breaks it.
- A Real too large for 64 bits to hold. It is a fault, as it is for an
  `f64` today, and nothing in these trees reaches it. Nor do they reach
  a quotient too small to hold, which is rounded like any other.
- A written Real too large for 64 bits. The checker refuses it.
- Bodies more than two steps deep.
- `abs`, `min`, `max` and `sqrt`. They follow the rules here. `abs` gives
  the type it was given, and in a sized type its answer must fit. `min`
  and `max` give one of their two numbers, in the type where the two
  meet. `sqrt` takes a Real, or an Integer that becomes one, and gives a
  Real of the same precision.
- A range on a term for a Number.
- That an argument outside the range of a term is rejected, and what a
  number looks like on the way to an implementation. Nothing in these
  files checks what implementations are sent, for any type.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] What type has a written number that meets no sized type? Without a point an Integer, of any size. With one a plain Real, the nearest in 64 bits.
- [x] What when a written number cannot take on the sized type it meets? It stays the plain Integer or Real it was written as, and the two types meet as any two do. So a `U8` plus 300 is a sum of plain Integers, and an `I32` times 1.5 is a Real. Where there is no meeting to fall back on, as when 300 is given as a `U8` result, the checker refuses.
- [x] Does a written Integer take on a sized type for a Real? Yes, when that type holds it exactly, so that comparing an `F32` with 4 compares two of them. One it cannot hold exactly stays an Integer.
- [x] Is a minus sign part of a written number? Yes, however many there are.
- [x] What is a minus sign in front of a Natural? An Integer. In front of a sized type without a sign it stays in that type, and is a fault unless the number is zero.
- [x] What is a Natural plus a written number below zero? A sum of Integers, since the written number is no Natural.
- [x] Is 300 handed to the name of an 8-bit type refused, or a fault? A fault. The checker looks at types, and only a written number used straight as a sized type is checked by it.
- [x] May the name of a sized type for an Integer be handed a Real? No, the checker refuses. A rounding word says which Integer is meant.
- [x] Does the name of a sized type for a Real round? Yes, an Integer and a Real alike, since it is written. It is a fault only when the nearest would be too large to hold.
- [x] Is a plain type's name written over a number? No. Up the tree happens by itself and down is checked by the value, so there is nothing for it to do.
- [x] Is the Real 3.0 an Integer where one is needed? No. It is a fault, as 3.5 is.
- [x] May an Integer be used where a Real is needed? Yes, as in arithmetic. It becomes the Real equal to it, or is a fault.
- [x] May a signed type be used where a Natural is needed? Yes, checked by the value, like an Integer.
- [x] Which Real is an inexact quotient of two Integers? The one nearest to the true quotient, however large they are. The two are not first made into Reals.
- [x] What is 7.0 / 2? The Real 3.5, and 6.0 / 2 is the Real 3.0.
- [x] Is the exact quotient of two sized Integers sized? No. It is a plain Integer.
- [x] Do the four division words take a Real? No. They are refused for a type for a Real, and a Number that turns out to be one is a fault.
- [x] What sign has what is left over? With the pair that rounds down, that of the second number. With the pair that rounds toward zero, that of the first.
- [x] Is `%` kept? No. It meant one thing in C and another in Python, and the two words say which.
- [x] Is rounding a Real too large for 64 bits of Integer a fault? No. A rounding word gives a plain Integer of whatever size.
- [x] What does a rounding word give for an Integer? That Integer.
- [x] May a Number be compared for equality? Yes, with an Integer or a sized type. If it turns out to be a Real, that is a fault.
- [x] May the two sized types for a Real be compared for equality with each other? Yes. Both are sized, and the comparison is of the two numbers they are.
- [x] What may the ends of a range be? Written numbers that the type could take on.
- [x] How are inputs made up for each type? As set out above.
