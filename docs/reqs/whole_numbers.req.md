# Whole numbers of any size

An `int` stops at 9223372036854775807, and a sum that goes past it is an
error in the spec. Some things cannot be said inside that limit: what a
decimal number ninety digits long is worth, for one. A big is a whole
number with no limit. It is a base type, written big, beside `int`,
`f32`, `text` and `bool`:

```
term Count: big

define twice(n: big) -> big
  = n + n
```

The arithmetic is that of an int, without the overflow. A big is never
mixed with an int, as an f32 is not, and no number written in a spec is
a big. One is made from an int, or from a text of digits:

```
to_big(i)        the big equal to an int
big_of("123")    the big written out in a text of digits
to_int(n)        the int equal to a big, a fault when there is none
fits_int(n)      whether there is one
to_text(n)       a big written out in digits
```

This file gives a small spec that uses bigs and a question to put to it,
and says what the answer is. Everything from the source text to the
answer is the tool's real code: the tokenizer, the parser, the checker
and the evaluator.

## A spec as a tree

Every spec here is one requirement, with its result type and its body
left open:

```
requirement f(x: big, y: big, i: int) -> RESULT
  = BODY
```

A `BigExpr` is an expression that gives a big, and an `IntExpr` one that
gives an int. They are two terms, so a tree can only be built with the
right kind in each place. What the checker makes of the wrong kind comes
later, under [What the checker accepts](#what-the-checker-accepts).

```spec
term Small:  int, 0..9
term Digits: text, 1..20 chars of "1234567890"
term Odd:    text, 0..3 chars of "1-. a"

term Unary:  Negated | Size

term Binary: Plus | Minus | Times | Over | Rest | Least | Most

term BigExpr:
  | X
  | Y
  | OfInt(IntExpr)
  | Read(Digits)
  | ReadOdd(Odd)
  | One(Unary, BigExpr)
  | Two(Binary, BigExpr, BigExpr)

term IntExpr:
  | I
  | Lit(Small)
  | ToInt(BigExpr)

term Comparison: Equal | Unequal | Less | AtMost | More | AtLeast

term Body:
  | GiveBig(BigExpr)
  | GiveInt(IntExpr)
  | GiveText(BigExpr)
  | GiveFits(BigExpr)
  | GiveCompared(Comparison, BigExpr, BigExpr)
```

`Read` and `ReadOdd` are both a text handed to the function that reads
digits. The text of a `Read` is always digits, and that of a `ReadOdd`
seldom is. `Over` is a division and `Rest` its remainder. `Size`,
`Least` and `Most` are `abs`, `min` and `max`. `GiveText` asks for its
big written out, `GiveFits` whether it is an int, and `GiveCompared` how
two bigs stand to each other.

Each stands for a fixed piece of source, which `big_source` spells out.
An operator and its two sides are always in parentheses, and so is a
minus sign with what it is in front of, since how operators bind is the
business of the expressions file.

```spec
define unary_text(u: Unary, inner: text) -> text
  = match u
      | Negated -> "(-" ++ inner ++ ")"
      | Size    -> "abs(" ++ inner ++ ")"

define binary_text(o: Binary, left: text, right: text) -> text
  = match o
      | Plus  -> "(" ++ left ++ " + " ++ right ++ ")"
      | Minus -> "(" ++ left ++ " - " ++ right ++ ")"
      | Times -> "(" ++ left ++ " * " ++ right ++ ")"
      | Over  -> "(" ++ left ++ " / " ++ right ++ ")"
      | Rest  -> "(" ++ left ++ " % " ++ right ++ ")"
      | Least -> "min(" ++ left ++ ", " ++ right ++ ")"
      | Most  -> "max(" ++ left ++ ", " ++ right ++ ")"

define big_text(e: BigExpr) -> text
  = match e
      | X            -> "x"
      | Y            -> "y"
      | OfInt(n)     -> "to_big(" ++ int_text(n) ++ ")"
      | Read(t)      -> "big_of(\"" ++ t ++ "\")"
      | ReadOdd(t)   -> "big_of(\"" ++ t ++ "\")"
      | One(u, a)    -> unary_text(u, big_text(a))
      | Two(o, a, b) -> binary_text(o, big_text(a), big_text(b))

define int_text(e: IntExpr) -> text
  = match e
      | I        -> "i"
      | Lit(v)   -> to_text(v)
      | ToInt(a) -> "to_int(" ++ big_text(a) ++ ")"

define comparison_text(c: Comparison) -> text
  = match c
      | Equal   -> "=="
      | Unequal -> "!="
      | Less    -> "<"
      | AtMost  -> "<="
      | More    -> ">"
      | AtLeast -> ">="

define result_type(body: Body) -> text
  = match body
      | GiveBig(_)            -> "big"
      | GiveInt(_)            -> "int"
      | GiveText(_)           -> "text"
      | GiveFits(_)           -> "bool"
      | GiveCompared(_, _, _) -> "bool"

define body_text(body: Body) -> text
  = match body
      | GiveBig(a)            -> big_text(a)
      | GiveInt(n)            -> int_text(n)
      | GiveText(a)           -> "to_text(" ++ big_text(a) ++ ")"
      | GiveFits(a)           -> "fits_int(" ++ big_text(a) ++ ")"
      | GiveCompared(c, a, b) -> big_text(a) ++ " " ++ comparison_text(c) ++ " " ++ big_text(b)

requirement big_source(body: Body) -> text
  = "requirement f(x: big, y: big, i: int) -> " ++ result_type(body) ++ "\n"
    ++ "  = " ++ body_text(body) ++ "\n"
```

```spec
example big_source(GiveBig(Two(Plus, X, Y)))
  = "requirement f(x: big, y: big, i: int) -> big\n  = (x + y)\n"

example big_source(GiveBig(Two(Rest, Two(Over, X, OfInt(I)), One(Negated, Read("10")))))
  = "requirement f(x: big, y: big, i: int) -> big\n  = ((x / to_big(i)) % (-big_of(\"10\")))\n"

example big_source(GiveBig(One(Size, Two(Least, X, Two(Most, Y, OfInt(Lit(3)))))))
  = "requirement f(x: big, y: big, i: int) -> big\n  = abs(min(x, max(y, to_big(3))))\n"

example big_source(GiveBig(One(Negated, One(Negated, ReadOdd("-1")))))
  = "requirement f(x: big, y: big, i: int) -> big\n  = (-(-big_of(\"-1\")))\n"

example big_source(GiveInt(ToInt(Two(Times, X, OfInt(ToInt(Y))))))
  = "requirement f(x: big, y: big, i: int) -> int\n  = to_int((x * to_big(to_int(y))))\n"

example big_source(GiveText(Two(Minus, X, Y)))
  = "requirement f(x: big, y: big, i: int) -> text\n  = to_text((x - y))\n"

example big_source(GiveFits(One(Negated, X)))
  = "requirement f(x: big, y: big, i: int) -> bool\n  = fits_int((-x))\n"

example big_source(GiveCompared(AtMost, Two(Times, X, X), Y))
  = "requirement f(x: big, y: big, i: int) -> bool\n  = (x * x) <= y\n"
```

## The answer to a question

A question is f asked with two bigs and an int. Each big is given here
as its digits, and as whether it is above zero or below: `Below("12")`
is minus twelve. The digits may start with zeros, which change nothing,
and `Below("0")` is zero. The tool is given the source that `big_source`
gives for the body, and asked for f of those three. Every such spec is
sound and every argument satisfies its type, so the answer is either a
value or a fault.

A big in an answer is given in digits too: `Big("-12")`. It has a minus
sign in front when it is below zero, and no zeros in front.

```spec
term Given: Above(Digits) | Below(Digits)

term Any: int, -9223372036854775807..9223372036854775807

term Value: Big(text) | Number(int) | Wording(text) | Truth(bool)

term Outcome: Fault | Gives(Value)
```

The rules:

- A big is a whole number: zero, or any number of ones above or below
  it. There is one zero, and it is not below zero.
- `+`, `-` and `*` on two bigs give the sum, the difference and the
  product, however large. Nothing overflows.
- `/` rounds toward zero and `%` takes the sign of its left side, as
  they do for an int. So `(a / b) * b + a % b` is always a. Dividing by
  zero is a fault, and so is its remainder.
- A minus sign in front gives the number as far the other side of zero.
  `abs` gives it at or above zero. `min` and `max` give the smaller and
  the larger of two.
- `==` and `!=` ask whether two bigs are the same number, and `<`, `<=`,
  `>` and `>=` which is the smaller.
- Turning an int into a big gives the same number. Every int has one.
- A text of digits read as a big is its digits in base ten. Zeros in
  front change nothing. The text must be one or more of the digits 0 to
  9 and nothing else: an empty text, a minus sign, a dot or a space is a
  fault.
- Turning a big into an int gives the same number, when it is from
  -9223372036854775808 to 9223372036854775807. For any other big it is a
  fault. Asking whether a big fits never is.
- `to_text` of a big is its digits in base ten, with a minus sign in
  front when it is below zero and no zeros in front. Zero is "0".
- A fault anywhere in an expression is a fault of the whole.

### Sums on paper

The definitions below work every answer out the way it is done on paper,
one digit at a time. They use no number larger than 99.

The size of a number is a list of its digits, the ones first: 907 is
`[7, 0, 9]`. Zeros at the top change nothing, so `[7, 0, 9, 0]` is 907
as well, and an empty list is zero. `trimmed` takes them off.

```spec
term Digit: int, 0..9

-- All but the ones.
define rest(a: list of Digit) -> list of Digit
  where len(a) > 0
  = slice(a, 1, len(a))

define trimmed(a: list of Digit) -> list of Digit
  = if len(a) == 0 or at(a, len(a) - 1) != 0 then a
    else trimmed(slice(a, 0, len(a) - 1))
```

Two sizes are put in order by their length once trimmed, and when that
is the same, by the first digit from the top that differs.

```spec
term Order: Smaller | Same | Larger

define order_from_top(a: list of Digit, b: list of Digit) -> Order
  where len(a) == len(b)
  = if len(a) == 0 then Same
    else if at(a, len(a) - 1) < at(b, len(a) - 1) then Smaller
    else if at(a, len(a) - 1) > at(b, len(a) - 1) then Larger
    else order_from_top(slice(a, 0, len(a) - 1), slice(b, 0, len(a) - 1))

define order_trimmed(a: list of Digit, b: list of Digit) -> Order
  = if len(a) < len(b) then Smaller
    else if len(a) > len(b) then Larger
    else order_from_top(a, b)

define order(a: list of Digit, b: list of Digit) -> Order
  = order_trimmed(trimmed(a), trimmed(b))
```

A sum is worked from the ones up, carrying one whenever a column comes
to ten or more. A number that has run out of digits counts as zero. A
difference borrows one whenever a column comes to less than nothing;
`less` is only asked for a second number that is not the larger. A
product is the first number times each digit of the second, each a place
further up than the one before.

```spec
term Carry:  int, 0..9
term Borrow: int, 0..1

define sum(a: list of Digit, b: list of Digit, carry: Carry) -> list of Digit
  = if len(a) == 0 and len(b) == 0 then (if carry == 0 then [] else [carry])
    else if len(a) == 0 then sum([0], b, carry)
    else if len(b) == 0 then sum(a, [0], carry)
    else let column = at(a, 0) + at(b, 0) + carry in
         [column % 10] ++ sum(rest(a), rest(b), column / 10)

define difference(a: list of Digit, b: list of Digit, borrow: Borrow) -> list of Digit
  = if len(a) == 0 then []
    else if len(b) == 0 then difference(a, [0], borrow)
    else let column = at(a, 0) - at(b, 0) - borrow in
         if column < 0 then [column + 10] ++ difference(rest(a), rest(b), 1)
         else [column] ++ difference(rest(a), rest(b), 0)

define less(a: list of Digit, b: list of Digit) -> list of Digit
  where order(a, b) != Smaller
  = trimmed(difference(a, b, 0))

define times_digit(a: list of Digit, d: Digit, carry: Carry) -> list of Digit
  = if len(a) == 0 then (if carry == 0 then [] else [carry])
    else let column = at(a, 0) * d + carry in
         [column % 10] ++ times_digit(rest(a), d, column / 10)

define product(a: list of Digit, b: list of Digit) -> list of Digit
  = if len(b) == 0 then []
    else sum(times_digit(a, at(b, 0), 0), [0] ++ product(a, rest(b)), 0)
```

A long division takes the digits of the first number from the top. At
each one, what was left over so far moves up a place and the digit joins
it; the second number is taken from that as often as it will go, which
is never more than nine times. The count is the next digit of the
answer.

```spec
term Taken:  Took(count: int, left: list of Digit)
term Shared: Share(quotient: list of Digit, left: list of Digit)

-- b taken from r as often as it will go, for an r less than ten times b.
define take(r: list of Digit, b: list of Digit) -> Taken
  where order(r, [0] ++ b) == Smaller
  = if order(r, b) == Smaller then Took(0, trimmed(r))
    else let after = take(less(r, b), b) in
         Took(after.count + 1, after.left)

define shared(a: list of Digit, b: list of Digit) -> Shared
  where len(trimmed(b)) > 0
  = if len(a) == 0 then Share([], [])
    else let above = shared(rest(a), b) in
         let here = take([at(a, 0)] ++ above.left, b) in
         Share([here.count] ++ above.quotient, here.left)
```

### With a sign

A `Whole` is a size and which side of zero it is on. `whole` makes one,
taking off the zeros at the top and never putting zero below zero.

```spec
term Whole: Signed(negative: bool, digits: list of Digit)

define whole(negative: bool, digits: list of Digit) -> Whole
  = let size = trimmed(digits) in
    Signed(negative and len(size) > 0, size)

define is_zero(a: Whole) -> bool
  = len(trimmed(a.digits)) == 0

define opposite(a: Whole) -> Whole
  = whole(not a.negative, a.digits)

-- Two numbers on the same side of zero add up. Two on different sides
-- leave the difference, on the side of the one with the larger size.
define plus(a: Whole, b: Whole) -> Whole
  = if a.negative == b.negative then whole(a.negative, sum(a.digits, b.digits, 0))
    else if order(a.digits, b.digits) == Smaller then whole(b.negative, less(b.digits, a.digits))
    else whole(a.negative, less(a.digits, b.digits))

define is_less(a: Whole, b: Whole) -> bool
  = plus(a, opposite(b)).negative
```

A product is below zero when one of the two is. A division rounds toward
zero: the sizes are divided and the sign is put on after. What is left
over is on the same side of zero as the number divided.

```spec
term BigFound: BigIs(Whole) | BigFault

define one(u: Unary, a: Whole) -> Whole
  = match u
      | Negated -> opposite(a)
      | Size    -> whole(false, a.digits)

define two(o: Binary, a: Whole, b: Whole) -> BigFound
  = match o
      | Plus  -> BigIs(plus(a, b))
      | Minus -> BigIs(plus(a, opposite(b)))
      | Times -> BigIs(whole(a.negative != b.negative, product(a.digits, b.digits)))
      | Over  -> if is_zero(b) then BigFault
                 else BigIs(whole(a.negative != b.negative, shared(a.digits, b.digits).quotient))
      | Rest  -> if is_zero(b) then BigFault
                 else BigIs(whole(a.negative, shared(a.digits, b.digits).left))
      | Least -> BigIs(if is_less(b, a) then b else a)
      | Most  -> BigIs(if is_less(a, b) then b else a)
```

### To and from ints and text

The digits of an int are found by dividing by ten until nothing is left.
That works below zero too, since an int's remainder has the sign of its
left side.

A big is an int when it is no further from zero than an int goes:
9223372036854775808 below, and one less than that above. Its value is
built below zero, where an int has room for one more.

```spec
term Numerals: text, 0..20 chars of "1234567890"

define digits_of(n: int) -> list of Digit
  = if n == 0 then [] else [abs(n % 10)] ++ digits_of(n / 10)

define whole_of(n: int) -> Whole
  = whole(n < 0, digits_of(n))

-- The digits of a text, the last one first.
define read(t: Numerals) -> list of Digit
  = if len(t) == 0 then []
    else [code(char_at(t, len(t) - 1)) - code("0")] ++ read(slice(t, 0, len(t) - 1))

define all_digits(t: text) -> bool
  = len(t) == 0
    or (code("0") <= code(char_at(t, 0)) and code(char_at(t, 0)) <= code("9")
        and all_digits(slice(t, 1, len(t))))

define is_digits(t: text) -> bool
  = len(t) > 0 and all_digits(t)

define fits(a: Whole) -> bool
  = if a.negative then order(a.digits, read("9223372036854775808")) != Larger
    else order(a.digits, read("9223372036854775808")) == Smaller

-- Minus the number a size stands for.
define below_zero(a: list of Digit) -> int
  = if len(a) == 0 then 0 else below_zero(rest(a)) * 10 - at(a, 0)

define int_of(a: Whole) -> int
  = if a.negative then below_zero(a.digits) else -below_zero(a.digits)

-- The digits of a size as text, the top one first.
define in_digits(a: list of Digit) -> text
  = if len(a) == 0 then "" else in_digits(rest(a)) ++ to_text(at(a, 0))

define shown(a: Whole) -> text
  = if is_zero(a) then "0"
    else (if a.negative then "-" else "") ++ in_digits(trimmed(a.digits))
```

### The answer

The three arguments travel together as an `Asked`. `big_worth` and
`int_worth` give what an expression is worth, or say that it meets a
fault. The two sides of an operator are both worked out, the left one
first, and a fault in either is a fault of the whole.

```spec
term Asked: Question(x: Whole, y: Whole, i: int)

term IntFound: IntIs(int) | IntFault

define given(g: Given) -> Whole
  = match g
      | Above(digits) -> whole(false, read(digits))
      | Below(digits) -> whole(true, read(digits))

define big_worth(e: BigExpr, q: Asked) -> BigFound
  = match e
      | X            -> BigIs(q.x)
      | Y            -> BigIs(q.y)
      | OfInt(n)     -> let IntIs(v) = int_worth(n, q) else BigFault in
                        BigIs(whole_of(v))
      | Read(t)      -> BigIs(whole(false, read(t)))
      | ReadOdd(t)   -> if is_digits(t) then BigIs(whole(false, read(t))) else BigFault
      | One(u, a)    -> let BigIs(v) = big_worth(a, q) else BigFault in
                        BigIs(one(u, v))
      | Two(o, a, b) -> let BigIs(v) = big_worth(a, q) else BigFault in
                        let BigIs(w) = big_worth(b, q) else BigFault in
                        two(o, v, w)

define int_worth(e: IntExpr, q: Asked) -> IntFound
  = match e
      | I        -> IntIs(q.i)
      | Lit(v)   -> IntIs(v)
      | ToInt(a) -> let BigIs(v) = big_worth(a, q) else IntFault in
                    if fits(v) then IntIs(int_of(v)) else IntFault

define compared(c: Comparison, a: Whole, b: Whole) -> bool
  = match c
      | Equal   -> a == b
      | Unequal -> a != b
      | Less    -> is_less(a, b)
      | AtMost  -> not is_less(b, a)
      | More    -> is_less(b, a)
      | AtLeast -> not is_less(a, b)

define answer(body: Body, q: Asked) -> Outcome
  = match body
      | GiveBig(a)  -> let BigIs(v) = big_worth(a, q) else Fault in Gives(Big(shown(v)))
      | GiveInt(n)  -> let IntIs(v) = int_worth(n, q) else Fault in Gives(Number(v))
      | GiveText(a) -> let BigIs(v) = big_worth(a, q) else Fault in Gives(Wording(shown(v)))
      | GiveFits(a) -> let BigIs(v) = big_worth(a, q) else Fault in Gives(Truth(fits(v)))
      | GiveCompared(c, a, b)
          -> let BigIs(v) = big_worth(a, q) else Fault in
             let BigIs(w) = big_worth(b, q) else Fault in
             Gives(Truth(compared(c, v, w)))

requirement big_outcome(body: Body, x: Given, y: Given, i: Any) -> Outcome
  = answer(body, Question(given(x), given(y), i))
```

## Examples: big_outcome

Sums, differences and products go past the largest int, 9223372036854775807,
and past twice that, as if nothing were there.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveBig(Two(Plus, X, Y)) | Above("9223372036854775807") | Above("1") | 0 | Gives(Big("9223372036854775808")) |
| GiveBig(Two(Plus, X, X)) | Above("9223372036854775808") | Above("0") | 0 | Gives(Big("18446744073709551616")) |
| GiveBig(Two(Plus, X, Y)) | Above("18446744073709551615") | Above("1") | 0 | Gives(Big("18446744073709551616")) |
| GiveBig(Two(Minus, X, Y)) | Below("9223372036854775808") | Above("1") | 0 | Gives(Big("-9223372036854775809")) |
| GiveBig(Two(Minus, X, Y)) | Above("1") | Above("18446744073709551616") | 0 | Gives(Big("-18446744073709551615")) |
| GiveBig(Two(Times, X, Y)) | Above("4294967296") | Above("4294967296") | 0 | Gives(Big("18446744073709551616")) |
| GiveBig(Two(Times, X, Y)) | Above("3037000500") | Above("3037000500") | 0 | Gives(Big("9223372037000250000")) |
| GiveBig(Two(Times, X, X)) | Above("18446744073709551616") | Above("0") | 0 | Gives(Big("340282366920938463463374607431768211456")) |
| GiveBig(Two(Times, Two(Times, X, X), Two(Times, X, X))) | Above("18446744073709551616") | Above("0") | 0 | Gives(Big("115792089237316195423570985008687907853269984665640564039457584007913129639936")) |
| GiveBig(Two(Times, X, Y)) | Below("99999999999999999999") | Above("99999999999999999999") | 0 | Gives(Big("-9999999999999999999800000000000000000001")) |
| GiveBig(Two(Times, X, Y)) | Below("99999999999999999999") | Below("99999999999999999999") | 0 | Gives(Big("9999999999999999999800000000000000000001")) |

Numbers on different sides of zero, and zero itself. There is one zero.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveBig(Two(Plus, X, Y)) | Above("5") | Below("7") | 0 | Gives(Big("-2")) |
| GiveBig(Two(Plus, X, Y)) | Below("5") | Above("7") | 0 | Gives(Big("2")) |
| GiveBig(Two(Plus, X, Y)) | Above("18446744073709551616") | Below("18446744073709551616") | 0 | Gives(Big("0")) |
| GiveBig(Two(Minus, X, Y)) | Above("10000000000000000000") | Above("1") | 0 | Gives(Big("9999999999999999999")) |
| GiveBig(Two(Minus, X, Y)) | Above("5") | Below("7") | 0 | Gives(Big("12")) |
| GiveBig(Two(Minus, X, X)) | Below("5") | Above("0") | 0 | Gives(Big("0")) |
| GiveBig(X) | Below("0") | Above("0") | 0 | Gives(Big("0")) |
| GiveBig(X) | Below("007") | Above("0") | 0 | Gives(Big("-7")) |
| GiveBig(One(Negated, X)) | Above("0") | Above("0") | 0 | Gives(Big("0")) |
| GiveBig(One(Negated, X)) | Above("5") | Above("0") | 0 | Gives(Big("-5")) |
| GiveBig(One(Negated, One(Negated, X))) | Above("5") | Above("0") | 0 | Gives(Big("5")) |
| GiveBig(Two(Times, X, Y)) | Below("5") | Above("0") | 0 | Gives(Big("0")) |
| GiveBig(One(Size, X)) | Below("18446744073709551616") | Above("0") | 0 | Gives(Big("18446744073709551616")) |
| GiveBig(One(Size, X)) | Above("5") | Above("0") | 0 | Gives(Big("5")) |
| GiveBig(Two(Least, X, Y)) | Below("5") | Above("3") | 0 | Gives(Big("-5")) |
| GiveBig(Two(Most, X, Y)) | Below("5") | Above("3") | 0 | Gives(Big("3")) |
| GiveBig(Two(Least, X, Y)) | Below("18446744073709551616") | Below("18446744073709551617") | 0 | Gives(Big("-18446744073709551617")) |
| GiveBig(Two(Most, X, Y)) | Above("18446744073709551616") | Above("18446744073709551617") | 0 | Gives(Big("18446744073709551617")) |

A division rounds toward zero, and what is left over is on the same side
of zero as the number divided.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveBig(Two(Over, X, Y)) | Above("7") | Above("2") | 0 | Gives(Big("3")) |
| GiveBig(Two(Over, X, Y)) | Below("7") | Above("2") | 0 | Gives(Big("-3")) |
| GiveBig(Two(Over, X, Y)) | Above("7") | Below("2") | 0 | Gives(Big("-3")) |
| GiveBig(Two(Over, X, Y)) | Below("7") | Below("2") | 0 | Gives(Big("3")) |
| GiveBig(Two(Rest, X, Y)) | Above("7") | Above("2") | 0 | Gives(Big("1")) |
| GiveBig(Two(Rest, X, Y)) | Below("7") | Above("2") | 0 | Gives(Big("-1")) |
| GiveBig(Two(Rest, X, Y)) | Above("7") | Below("2") | 0 | Gives(Big("1")) |
| GiveBig(Two(Rest, X, Y)) | Below("7") | Below("2") | 0 | Gives(Big("-1")) |
| GiveBig(Two(Over, X, Y)) | Above("6") | Above("7") | 0 | Gives(Big("0")) |
| GiveBig(Two(Rest, X, Y)) | Below("6") | Above("7") | 0 | Gives(Big("-6")) |
| GiveBig(Two(Over, X, Y)) | Above("0") | Below("7") | 0 | Gives(Big("0")) |
| GiveBig(Two(Over, X, Y)) | Above("99999999999999999999") | Above("3") | 0 | Gives(Big("33333333333333333333")) |
| GiveBig(Two(Over, X, Y)) | Above("10000000000000000000") | Above("9999999999") | 0 | Gives(Big("1000000000")) |
| GiveBig(Two(Rest, X, Y)) | Above("10000000000000000000") | Above("9999999999") | 0 | Gives(Big("1000000000")) |
| GiveBig(Two(Over, Two(Times, X, X), Y)) | Above("18446744073709551616") | Above("3") | 0 | Gives(Big("113427455640312821154458202477256070485")) |
| GiveBig(Two(Rest, Two(Times, X, X), Y)) | Above("18446744073709551616") | Above("3") | 0 | Gives(Big("1")) |
| GiveBig(Two(Over, Two(Times, X, X), Y)) | Below("18446744073709551616") | Below("9223372036854775808") | 0 | Gives(Big("-36893488147419103232")) |
| GiveBig(Two(Rest, Two(Times, X, X), Y)) | Above("18446744073709551616") | Below("18446744073709551615") | 0 | Gives(Big("1")) |
| GiveBig(Two(Plus, Two(Times, Two(Over, X, Y), Y), Two(Rest, X, Y))) | Below("12345678901234567890") | Above("987654321") | 0 | Gives(Big("-12345678901234567890")) |

Dividing by zero is a fault, and a fault inside is a fault of the whole.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveBig(Two(Over, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveBig(Two(Rest, X, Y)) | Above("7") | Below("0") | 0 | Fault |
| GiveBig(Two(Over, X, Y)) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(Two(Over, X, Two(Minus, Y, Y))) | Above("7") | Above("18446744073709551616") | 0 | Fault |
| GiveBig(Two(Times, Y, Two(Over, X, Y))) | Above("7") | Above("0") | 0 | Fault |
| GiveBig(Two(Least, X, Two(Rest, X, Y))) | Above("7") | Above("0") | 0 | Fault |
| GiveText(Two(Over, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveFits(Two(Over, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveCompared(Equal, Two(Over, X, Y), Two(Over, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveInt(ToInt(Two(Over, X, Y))) | Above("7") | Above("0") | 0 | Fault |

From an int. The smallest int is one below the smallest here.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveBig(OfInt(I)) | Above("0") | Above("0") | 0 | Gives(Big("0")) |
| GiveBig(OfInt(I)) | Above("0") | Above("0") | -12 | Gives(Big("-12")) |
| GiveBig(OfInt(I)) | Above("0") | Above("0") | 9223372036854775807 | Gives(Big("9223372036854775807")) |
| GiveBig(OfInt(I)) | Above("0") | Above("0") | -9223372036854775807 | Gives(Big("-9223372036854775807")) |
| GiveBig(Two(Plus, OfInt(I), OfInt(Lit(1)))) | Above("0") | Above("0") | 9223372036854775807 | Gives(Big("9223372036854775808")) |
| GiveBig(Two(Minus, OfInt(I), OfInt(Lit(2)))) | Above("0") | Above("0") | -9223372036854775807 | Gives(Big("-9223372036854775809")) |
| GiveBig(Two(Times, OfInt(I), OfInt(I))) | Above("0") | Above("0") | -9223372036854775807 | Gives(Big("85070591730234615847396907784232501249")) |
| GiveBig(Two(Plus, X, OfInt(Lit(9)))) | Above("99999999999999999999") | Above("0") | 0 | Gives(Big("100000000000000000008")) |

From a text of digits. Zeros in front change nothing. Anything but
digits is a fault, and so is no digits at all.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveBig(Read("123")) | Above("0") | Above("0") | 0 | Gives(Big("123")) |
| GiveBig(Read("007")) | Above("0") | Above("0") | 0 | Gives(Big("7")) |
| GiveBig(Read("0")) | Above("0") | Above("0") | 0 | Gives(Big("0")) |
| GiveBig(Read("000")) | Above("0") | Above("0") | 0 | Gives(Big("0")) |
| GiveBig(Read("18446744073709551616")) | Above("0") | Above("0") | 0 | Gives(Big("18446744073709551616")) |
| GiveBig(Two(Times, Read("99999999999999999999"), Read("00000000000000000100"))) | Above("0") | Above("0") | 0 | Gives(Big("9999999999999999999900")) |
| GiveBig(ReadOdd("11")) | Above("0") | Above("0") | 0 | Gives(Big("11")) |
| GiveBig(ReadOdd("")) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(ReadOdd("-1")) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(ReadOdd("1.1")) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(ReadOdd(" 1")) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(ReadOdd("1 ")) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(ReadOdd("1a")) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(ReadOdd("-")) | Above("0") | Above("0") | 0 | Fault |
| GiveBig(Two(Plus, X, ReadOdd("1-1"))) | Above("0") | Above("0") | 0 | Fault |

To an int, and whether there is one. The last int above zero is
9223372036854775807, and the last below is one further out.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInt(ToInt(X)) | Above("12") | Above("0") | 0 | Gives(Number(12)) |
| GiveInt(ToInt(X)) | Below("12") | Above("0") | 0 | Gives(Number(-12)) |
| GiveInt(ToInt(X)) | Above("9223372036854775807") | Above("0") | 0 | Gives(Number(9223372036854775807)) |
| GiveInt(ToInt(X)) | Above("9223372036854775808") | Above("0") | 0 | Fault |
| GiveInt(ToInt(Two(Plus, X, Y))) | Below("9223372036854775808") | Above("1") | 0 | Gives(Number(-9223372036854775807)) |
| GiveInt(ToInt(X)) | Below("9223372036854775809") | Above("0") | 0 | Fault |
| GiveInt(ToInt(X)) | Above("18446744073709551616") | Above("0") | 0 | Fault |
| GiveInt(ToInt(X)) | Below("99999999999999999999") | Above("0") | 0 | Fault |
| GiveInt(ToInt(Two(Minus, Two(Plus, X, Y), Y))) | Above("5") | Above("18446744073709551616") | 0 | Gives(Number(5)) |
| GiveInt(ToInt(Two(Over, Two(Times, X, X), X))) | Above("4294967296") | Above("0") | 0 | Gives(Number(4294967296)) |
| GiveInt(ToInt(OfInt(I))) | Above("0") | Above("0") | -9223372036854775807 | Gives(Number(-9223372036854775807)) |
| GiveBig(OfInt(ToInt(Two(Plus, X, Y)))) | Above("9223372036854775807") | Above("1") | 0 | Fault |
| GiveFits(X) | Above("9223372036854775807") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(X) | Above("9223372036854775808") | Above("0") | 0 | Gives(Truth(false)) |
| GiveFits(X) | Below("9223372036854775808") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(X) | Below("9223372036854775809") | Above("0") | 0 | Gives(Truth(false)) |
| GiveFits(X) | Above("0") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(Two(Times, X, X)) | Above("3037000499") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(Two(Times, X, X)) | Above("3037000500") | Above("0") | 0 | Gives(Truth(false)) |
| GiveFits(Two(Times, X, Y)) | Below("4294967296") | Above("2147483648") | 0 | Gives(Truth(true)) |
| GiveFits(Two(Times, X, Y)) | Above("4294967296") | Above("2147483648") | 0 | Gives(Truth(false)) |

Written out.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveText(X) | Above("12") | Above("0") | 0 | Gives(Wording("12")) |
| GiveText(X) | Below("12") | Above("0") | 0 | Gives(Wording("-12")) |
| GiveText(X) | Above("0012") | Above("0") | 0 | Gives(Wording("12")) |
| GiveText(X) | Below("0") | Above("0") | 0 | Gives(Wording("0")) |
| GiveText(Two(Times, X, Y)) | Below("18446744073709551616") | Above("10") | 0 | Gives(Wording("-184467440737095516160")) |
| GiveText(OfInt(I)) | Above("0") | Above("0") | -9223372036854775807 | Gives(Wording("-9223372036854775807")) |

Two bigs compared.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveCompared(Less, X, Y) | Above("5") | Above("7") | 0 | Gives(Truth(true)) |
| GiveCompared(Less, X, Y) | Above("7") | Above("7") | 0 | Gives(Truth(false)) |
| GiveCompared(AtMost, X, Y) | Above("7") | Above("7") | 0 | Gives(Truth(true)) |
| GiveCompared(More, X, Y) | Above("7") | Above("7") | 0 | Gives(Truth(false)) |
| GiveCompared(AtLeast, X, Y) | Above("7") | Above("7") | 0 | Gives(Truth(true)) |
| GiveCompared(Less, X, Y) | Below("7") | Above("5") | 0 | Gives(Truth(true)) |
| GiveCompared(Less, X, Y) | Below("7") | Below("5") | 0 | Gives(Truth(true)) |
| GiveCompared(Less, X, Y) | Below("5") | Below("7") | 0 | Gives(Truth(false)) |
| GiveCompared(Equal, X, Y) | Above("0") | Below("0") | 0 | Gives(Truth(true)) |
| GiveCompared(Equal, X, Y) | Above("007") | Above("7") | 0 | Gives(Truth(true)) |
| GiveCompared(Equal, X, Y) | Above("7") | Below("7") | 0 | Gives(Truth(false)) |
| GiveCompared(Unequal, X, Y) | Above("7") | Below("7") | 0 | Gives(Truth(true)) |
| GiveCompared(Less, X, Y) | Above("18446744073709551616") | Above("18446744073709551617") | 0 | Gives(Truth(true)) |
| GiveCompared(More, X, Y) | Above("18446744073709551616") | Above("9999999999999999999") | 0 | Gives(Truth(true)) |
| GiveCompared(Less, X, Y) | Above("20000000000000000000") | Above("10000000000000000001") | 0 | Gives(Truth(false)) |
| GiveCompared(Equal, Two(Times, X, X), Two(Plus, Two(Times, Y, Y), OfInt(Lit(1)))) | Above("18446744073709551616") | Above("18446744073709551616") | 0 | Gives(Truth(false)) |
| GiveCompared(AtLeast, Two(Times, X, X), Two(Plus, Two(Times, Y, Y), OfInt(Lit(1)))) | Above("18446744073709551616") | Above("18446744073709551616") | 0 | Gives(Truth(false)) |
| GiveCompared(Equal, Two(Minus, X, Y), OfInt(I)) | Above("18446744073709551616") | Above("18446744073709551619") | -3 | Gives(Truth(true)) |


## What always holds

Adding a number and taking it away again changes nothing, however far
past an int the sum went. The order of a sum does not matter.

```spec
property for all x: Given, y: Given:
  big_outcome(GiveBig(Two(Minus, Two(Plus, X, Y), Y)), x, y, 0)
  == big_outcome(GiveBig(X), x, y, 0)

property for all x: Given, y: Given:
  big_outcome(GiveCompared(Equal, Two(Plus, X, Y), Two(Plus, Y, X)), x, y, 0) == Gives(Truth(true))
```

A number divided, multiplied back and given what was left over is the
number it was, and what was left over is smaller in size than the number
divided by. Only dividing by zero is a fault. The numbers divided by
here have up to ten digits.

```spec
term Short: text, 1..10 chars of "1234567890"

property for all x: Given, y: Short:
  if is_zero(given(Above(y)))
  then big_outcome(GiveBig(Two(Over, X, Y)), x, Below(y), 0) == Fault
       and big_outcome(GiveBig(Two(Rest, X, Y)), x, Below(y), 0) == Fault
  else big_outcome(GiveBig(Two(Plus, Two(Times, Two(Over, X, Y), Y), Two(Rest, X, Y))), x, Below(y), 0)
         == big_outcome(GiveBig(X), x, Below(y), 0)
       and big_outcome(GiveCompared(Less, One(Size, Two(Rest, X, Y)), One(Size, Y)), x, Below(y), 0)
         == Gives(Truth(true))
```

An int made into a big and back is the int, and it is written out as
the int is. A big is asked for as an int without a fault exactly when it
fits. Two numbers of ten digits have a product on either side of the
largest int.

```spec
property for all i: Any:
  big_outcome(GiveInt(ToInt(OfInt(I))), Above("0"), Above("0"), i) == Gives(Number(i))
  and big_outcome(GiveText(OfInt(I)), Above("0"), Above("0"), i) == Gives(Wording(to_text(i)))

property for all x: Short, y: Short:
  (big_outcome(GiveFits(Two(Times, X, Y)), Above(x), Below(y), 0) == Gives(Truth(true)))
  == (big_outcome(GiveInt(ToInt(Two(Times, X, Y))), Above(x), Below(y), 0) != Fault)
```

Where an int can hold the answer, a big gives the same one: the
product, the difference, and the division and remainder with their
signs.

```spec
term Modest: int, -30000..30000

property for all i: Modest, d: Small:
  big_outcome(GiveInt(ToInt(Two(Times, OfInt(I), OfInt(I)))), Above("0"), Above("0"), i) == Gives(Number(i * i))
  and big_outcome(GiveInt(ToInt(Two(Minus, OfInt(I), OfInt(Lit(d))))), Above("0"), Above("0"), i) == Gives(Number(i - d))

property for all i: Modest, d: Small:
  d == 0
  or (big_outcome(GiveInt(ToInt(Two(Over, OfInt(I), One(Negated, OfInt(Lit(d)))))), Above("0"), Above("0"), i)
        == Gives(Number(i / -d))
      and big_outcome(GiveInt(ToInt(Two(Rest, OfInt(I), One(Negated, OfInt(Lit(d)))))), Above("0"), Above("0"), i)
        == Gives(Number(i % -d)))
```

## What the checker accepts

The trees above hold only what is sound. What the checker refuses is
listed one by one. Each `Trial` is a spec of one or two lines, which
`big_trial` spells out, and `big_accepted` says whether the checker
accepts it. The tool is given those lines as a whole spec and asked only
whether it is one.

The rules:

- The word big is a type wherever a type may be written: for a
  parameter and a result, of a definition and of a requirement, for a
  term, for the items of a list and for a value a case carries.
- `+`, `-`, `*`, `/` and `%` take two bigs and give a big. The
  comparisons take two bigs and give a bool. A minus sign in front of a
  big gives a big.
- A big and an int are never mixed, in arithmetic or in a comparison,
  and neither will do where the other is wanted. A number written in a
  spec is an int or an f32, never a big, so `n + 1` is refused for a big
  n. A big and an f32 are not mixed either.
- The function that makes a big from an int takes one int and nothing
  else: not a big, a text or an f32. The one that reads digits takes one
  text. The two that go back to an int take one big.
- `to_text`, `abs`, `min` and `max` take bigs as they take ints. `abs`,
  `min` and `max` give a big. No other function takes a big; none turns
  one straight into an f32.
- A term may be a big with a range. The two ends are written as ints
  are, so a range cannot reach past an int. The values of such a term
  are still bigs.
- A big may not be written in a pattern, as an f32 may not: a number in
  a pattern is an int.
- The names of the four new functions are taken, like that of every
  built-in function. A spec may not define its own.

```spec
term Trial:
  | Arithmetic
  | Compared
  | MinusInFront
  | FromInt
  | FromIntTerm
  | FromText
  | BackToInt
  | AsksWhetherItFits
  | WrittenOut
  | AbsMinMax
  | PlainTerm
  | RangedTerm
  | InRequirement
  | InList
  | InCase
  | NamedInPattern
  | MixedWithInt
  | MixedWithNumber
  | MixedWithFloat
  | NumberAsBig
  | IntAsBig
  | BigAsInt
  | ComparedWithNumber
  | EqualToInt
  | MinOfBigAndInt
  | MakeFromBig
  | MakeFromText
  | MakeFromFloat
  | MakeFromTwo
  | ReadFromInt
  | BackFromInt
  | FitsOfInt
  | LengthOfBig
  | BigToFloat
  | RangeTooLong
  | RangeOfFloats
  | NumberInPattern
  | MakeTaken
  | ReadTaken
  | BackTaken
  | FitsTaken

requirement big_trial(trial: Trial) -> text
  = match trial
      | Arithmetic         -> "define h(a: big, b: big) -> big = a + b - a * b / a % b\n"
      | Compared           -> "define h(a: big, b: big) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b\n"
      | MinusInFront       -> "define h(a: big) -> big = -a\n"
      | FromInt            -> "define h(i: int) -> big = to_big(i) * to_big(10)\n"
      | FromIntTerm        -> "term Count: int, 0..9\ndefine h(c: Count) -> big = to_big(c)\n"
      | FromText           -> "define h(t: text) -> big = big_of(t) + big_of(\"12\")\n"
      | BackToInt          -> "define h(a: big) -> int = to_int(a) + 1\n"
      | AsksWhetherItFits  -> "define h(a: big) -> bool = fits_int(a)\n"
      | WrittenOut         -> "define h(a: big) -> text = to_text(a)\n"
      | AbsMinMax          -> "define h(a: big, b: big) -> big = abs(min(a, max(a, b)))\n"
      | PlainTerm          -> "term Count: big\ndefine h(c: Count) -> big = c + c\n"
      | RangedTerm         -> "term Count: big, -5..5\ndefine h(c: Count) -> big = c + to_big(1)\n"
      | InRequirement      -> "requirement h(a: big) -> big = a\n"
      | InList             -> "define h(l: list of big) -> big = at(l, 0) + at([to_big(1)], 0)\n"
      | InCase             -> "term Pair: Both(a: big, b: big)\ndefine h(p: Pair) -> big = p.a * p.b\n"
      | NamedInPattern     -> "term Box: Holds(big)\ndefine h(b: Box) -> big = match b | Holds(n) -> n\n"
      | MixedWithInt       -> "define h(a: big, i: int) -> big = a + i\n"
      | MixedWithNumber    -> "define h(a: big) -> big = a + 1\n"
      | MixedWithFloat     -> "define h(a: big, x: f32) -> big = a * x\n"
      | NumberAsBig        -> "define h() -> big = 1\n"
      | IntAsBig           -> "define h(i: int) -> big = i\n"
      | BigAsInt           -> "define h(a: big) -> int = a\n"
      | ComparedWithNumber -> "define h(a: big) -> bool = a < 0\n"
      | EqualToInt         -> "define h(a: big, i: int) -> bool = a == i\n"
      | MinOfBigAndInt     -> "define h(a: big, i: int) -> big = min(a, i)\n"
      | MakeFromBig        -> "define h(a: big) -> big = to_big(a)\n"
      | MakeFromText       -> "define h(t: text) -> big = to_big(t)\n"
      | MakeFromFloat      -> "define h(x: f32) -> big = to_big(x)\n"
      | MakeFromTwo        -> "define h(i: int) -> big = to_big(i, i)\n"
      | ReadFromInt        -> "define h(i: int) -> big = big_of(i)\n"
      | BackFromInt        -> "define h(i: int) -> int = to_int(i)\n"
      | FitsOfInt          -> "define h(i: int) -> bool = fits_int(i)\n"
      | LengthOfBig        -> "define h(a: big) -> int = len(a)\n"
      | BigToFloat         -> "define h(a: big) -> f32 = to_f32(a)\n"
      | RangeTooLong       -> "term Count: big, 0..99999999999999999999\ndefine h(c: Count) -> big = c\n"
      | RangeOfFloats      -> "term Count: big, 0.0..9.0\ndefine h(c: Count) -> big = c\n"
      | NumberInPattern    -> "term Box: Holds(big)\ndefine h(b: Box) -> int = match b | Holds(0) -> 1 | else -> 2\n"
      | MakeTaken          -> "define to_big(i: int) -> int = i\n"
      | ReadTaken          -> "define big_of(t: text) -> int = len(t)\n"
      | BackTaken          -> "define to_int(i: int) -> int = i\n"
      | FitsTaken          -> "define fits_int(i: int) -> bool = true\n"

requirement big_accepted(trial: Trial) -> bool
  = match trial
      | Arithmetic        -> true
      | Compared          -> true
      | MinusInFront      -> true
      | FromInt           -> true
      | FromIntTerm       -> true
      | FromText          -> true
      | BackToInt         -> true
      | AsksWhetherItFits -> true
      | WrittenOut        -> true
      | AbsMinMax         -> true
      | PlainTerm         -> true
      | RangedTerm        -> true
      | InRequirement     -> true
      | InList            -> true
      | InCase            -> true
      | NamedInPattern    -> true
      | else              -> false
```

## Examples: big_accepted

| trial | result |
|---|---|
| Arithmetic | true |
| Compared | true |
| FromInt | true |
| WrittenOut | true |
| RangedTerm | true |
| InRequirement | true |
| MixedWithInt | false |
| MixedWithNumber | false |
| NumberAsBig | false |
| ComparedWithNumber | false |
| MakeFromBig | false |
| BackFromInt | false |
| BigToFloat | false |
| RangeTooLong | false |
| NumberInPattern | false |
| MakeTaken | false |

## Terms, and what implementations are sent

A term may be a big, with or without a range:

```
term Count: big
term Dozen: big, 0..12
```

An argument outside the range is rejected, as for an int.

A big goes to an implementation, and comes back, as an object with one
key holding its digits as text, since a JSON number cannot be relied on
to hold it:

```
{"big": "-18446744073709551616"}
```

The text is the number as `to_text` gives it: a minus sign in front when
it is below zero, and no zeros in front. Zero is `{"big": "0"}`.

For a big without a range, generated inputs lean toward small numbers,
toward the two ends of an int, and toward numbers just past them, since
that is where an implementation that stops at an int goes wrong.

None of this is checked here. See below.

## Not checked

- That an argument outside the range of a big term is rejected, and what
  a big looks like on the wire. Nothing in these files checks what
  implementations are sent, for any type.
- Which bigs are generated.
- Numbers longer than about eighty digits. The answers here are worked
  out one digit at a time, so the trees are kept small. Nothing in the
  rules depends on the length.
- That a big holds as large a number as memory allows. There is no
  limit to find.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] Is a big a new type, or does an int lose its limit? A new type. An int is 64 bits on the wire and in every implementation, and its overflow is a fault that existing specs rely on.
- [x] What is it called? big.
- [x] How is a big written in a spec? It is not. One is made from an int with a function, or read from a text of digits. A number written in a spec stays an int.
- [x] May a big be mixed with an int? No, as an f32 may not. The int is made into a big first.
- [x] How does division round? Toward zero, and the remainder takes the sign of the left side, exactly as for an int.
- [x] Is dividing by zero a fault? Yes.
- [x] May the text read as a big have a minus sign? No. Digits only, as for `f32_of`. A minus sign in front of the call does it.
- [x] May it have zeros in front? Yes. They change nothing.
- [x] What is a text that is not digits? A fault, as for `f32_of`.
- [x] What is a big too large for an int, asked for as one? A fault. A second function asks first, as `fits_f32` does for `f32_of`.
- [x] Do `abs`, `min`, `max` and `to_text` take a big? Yes, as they take an int.
- [x] Is there a function straight from a big to an f32? No. The nearest f32 to a large whole number is something a spec should be able to say for itself.
- [x] May a requirement take and give back a big? Yes. It is a type like any other.
- [x] May a big term have a range? Yes, with its ends written as ints.
- [x] How does a big cross the wire? As `{"big": "DIGITS"}`.
- [x] Is the word big reserved? No more than int is.
