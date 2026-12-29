# Integers of any size

A sized type stops somewhere. An `i64` stops at 9223372036854775807, and
a sum in it that goes past that is a fault. Some things cannot be said
inside such a limit: what a decimal number ninety digits long is worth,
for one. An Integer has no limit. It is the plain type written integer,
and its arithmetic is exact at any size:

```
term Count: integer

define twice(n: integer) -> integer
  = n + n
```

A number written without a point is an Integer, however long it is. A
sized type for an Integer is used as an Integer by itself, so an `i64`
may stand in a sum of Integers with nothing written to bring it in.
Going the other way is written, with the name of the sized type. An
Integer is read from a text and written out as one:

```
integer("123")   the Integer written out in a text
text(n)          an Integer written out in digits
i64(n)           the i64 equal to an Integer, a fault when there is none
```

Whether there is one is a comparison with the two ends of the type.

The numbers file says how every type for a number stands to the others,
and the conversions file how numbers and text are made from each other.
This file is about Integers too long for any sized type, and about the
64-bit type with a sign beside them.

It gives a small spec that uses Integers and a question to put to it,
and says what the answer is. Everything from the source text to the
answer is the tool's real code: the tokenizer, the parser, the checker
and the evaluator.

## A spec as a tree

Every spec here is one requirement of two Integers and an `i64`, with
its result type and its body left open:

```
requirement f(x: integer, y: integer, i: i64) -> RESULT
  = BODY
```

An `Expr` is an expression that gives an Integer. Every tree built from
one is sound. What the checker refuses comes later, under
[What the checker accepts](#what-the-checker-accepts).

```spec
term Small:  integer, 0..9
term Digits: text, 1..20 chars of "1234567890"
term Odd:    text, 0..3 chars of "1-+. a"

term Unary:  Negated | Size

term Binary: Plus | Minus | Times | Quot | Rem | Least | Most

term Expr:
  | X
  | Y
  | I
  | Lit(Small)
  | Read(Digits)
  | ReadOdd(Odd)
  | Fitted(Expr)
  | One(Unary, Expr)
  | Two(Binary, Expr, Expr)

term Comparison: Equal | Unequal | Less | AtMost | More | AtLeast

term Body:
  | GiveInteger(Expr)
  | GiveSized(Expr)
  | GiveText(Expr)
  | GiveFits(Expr)
  | GiveCompared(Comparison, Expr, Expr)
```

`X` and `Y` are the two Integers and `I` is the `i64`. `Lit` is a number
written out. `Read` and `ReadOdd` are both a text handed to the name of
the type, to be read as an Integer. The text of a `Read` is always
digits, and that of a `ReadOdd` seldom is. `Fitted` hands its inside to
the name of the sized type. `Quot` is the division that rounds toward
zero and `Rem` what it leaves. `Size`, `Least` and `Most` are `abs`,
`min` and `max`.

`GiveInteger` gives its expression as an Integer, and `GiveSized` as an
`i64`, through the name of that type. `GiveText` asks for it written
out, `GiveFits` whether it is within the two ends of an `i64`, and
`GiveCompared` how two expressions stand to each other.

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
      | Quot  -> "(" ++ left ++ " quot " ++ right ++ ")"
      | Rem   -> "(" ++ left ++ " rem " ++ right ++ ")"
      | Least -> "min(" ++ left ++ ", " ++ right ++ ")"
      | Most  -> "max(" ++ left ++ ", " ++ right ++ ")"

define expr_text(e: Expr) -> text
  = match e
      | X            -> "x"
      | Y            -> "y"
      | I            -> "i"
      | Lit(v)       -> text(v)
      | Read(t)      -> "integer(\"" ++ t ++ "\")"
      | ReadOdd(t)   -> "integer(\"" ++ t ++ "\")"
      | Fitted(a)    -> "i64(" ++ expr_text(a) ++ ")"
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

define result_type(body: Body) -> text
  = match body
      | GiveInteger(_)        -> "integer"
      | GiveSized(_)          -> "i64"
      | GiveText(_)           -> "text"
      | GiveFits(_)           -> "bool"
      | GiveCompared(_, _, _) -> "bool"

define body_text(body: Body) -> text
  = match body
      | GiveInteger(a)        -> expr_text(a)
      | GiveSized(a)          -> "i64(" ++ expr_text(a) ++ ")"
      | GiveText(a)           -> "text(" ++ expr_text(a) ++ ")"
      | GiveFits(a)           -> "-9223372036854775808 <= " ++ expr_text(a)
                                 ++ " and " ++ expr_text(a) ++ " <= 9223372036854775807"
      | GiveCompared(c, a, b) -> expr_text(a) ++ " " ++ comparison_text(c) ++ " " ++ expr_text(b)

requirement big_source(body: Body) -> text
  = "requirement f(x: integer, y: integer, i: i64) -> " ++ result_type(body) ++ "\n"
    ++ "  = " ++ body_text(body) ++ "\n"
```

```spec
example big_source(GiveInteger(Two(Plus, X, Y)))
  = "requirement f(x: integer, y: integer, i: i64) -> integer\n  = (x + y)\n"

example big_source(GiveInteger(Two(Rem, Two(Quot, X, I), One(Negated, Read("10")))))
  = "requirement f(x: integer, y: integer, i: i64) -> integer\n  = ((x quot i) rem (-integer(\"10\")))\n"

example big_source(GiveInteger(One(Size, Two(Least, X, Two(Most, Y, Lit(3))))))
  = "requirement f(x: integer, y: integer, i: i64) -> integer\n  = abs(min(x, max(y, 3)))\n"

example big_source(GiveInteger(One(Negated, One(Negated, ReadOdd("-1")))))
  = "requirement f(x: integer, y: integer, i: i64) -> integer\n  = (-(-integer(\"-1\")))\n"

example big_source(GiveSized(Two(Times, X, Fitted(Y))))
  = "requirement f(x: integer, y: integer, i: i64) -> i64\n  = i64((x * i64(y)))\n"

example big_source(GiveText(Two(Minus, X, Y)))
  = "requirement f(x: integer, y: integer, i: i64) -> text\n  = text((x - y))\n"

example big_source(GiveFits(One(Negated, X)))
  = "requirement f(x: integer, y: integer, i: i64) -> bool\n  = -9223372036854775808 <= (-x) and (-x) <= 9223372036854775807\n"

example big_source(GiveCompared(AtMost, Two(Times, X, X), I))
  = "requirement f(x: integer, y: integer, i: i64) -> bool\n  = (x * x) <= i\n"
```

## The answer to a question

A question is f asked with two Integers and an `i64`. Each Integer is
given here as its digits, and as whether it is above zero or below:
`Below("12")` is minus twelve. The digits may start with zeros, which
change nothing, and `Below("0")` is zero. An Integer may also be given
as a step or two from one of three ends: the two ends of an `i64`, and
the largest number 64 bits hold without a sign. That is where arithmetic
that stops at 64 bits goes wrong.

The tool is given the source that `big_source` gives for the body, and
asked for f of those three. Every such spec is sound and every argument
belongs to its type, so the answer is either a value or a fault.

An Integer in an answer is given in digits too: `AnInteger("-12")`. It
has a minus sign in front when it is below zero, and no zeros in front.
What `GiveSized` gives is an `i64`, and is given as one.

```spec
term End:  Lowest | Highest | HighestWithoutSign
term Step: integer, -2..2

term Given: Above(Digits) | Below(Digits) | Beside(End, Step)

term Value: AnInteger(text) | In64(i64) | Wording(text) | Truth(bool)

term Outcome: Fault | Gives(Value)
```

The rules:

- An Integer is zero, or any number of ones above or below it. There is
  one zero, and it is not below zero.
- `+`, `-` and `*` on two Integers give the sum, the difference and the
  product, however large. Nothing is too large.
- `quot` rounds toward zero and `rem` takes the sign of its left side.
  So `(a quot b) * b + a rem b` is always a. Dividing by zero is a
  fault, and so is its remainder.
- A minus sign in front gives the number as far the other side of zero.
  `abs` gives it at or above zero. `min` and `max` give the smaller and
  the larger of two.
- `==` and `!=` ask whether two Integers are the same number, and `<`,
  `<=`, `>` and `>=` which is the smaller.
- An `i64` is an Integer, and is used as one by itself. Where it meets
  an Integer the arithmetic is of Integers, and nothing has to fit.
- Where both sides are an `i64`, the arithmetic stays in that type and
  the answer must fit, or it is a fault. That goes for `+`, `-`, `*`,
  `quot`, a minus sign in front and `abs` alike. The numbers file has
  the rule for every sized type.
- A written number is an Integer. Beside an `i64` it takes that type on,
  so `i + 1` is a sum in the sized type. A minus sign in front of a
  written number is part of it. Anything else made of written numbers
  alone is a plain Integer: `abs(1)`, `min(1, 2)` and `1 + 2` are.
- A text read as an Integer is its digits in base ten, below zero when a
  minus sign is in front. Zeros in front change nothing. The text must
  be one or more of the digits 0 to 9, with at most one minus sign in
  front, and nothing else: an empty text, a minus sign alone, a plus
  sign, a point or a space is a fault.
- The name of the sized type over an Integer gives the same number, when
  it is from -9223372036854775808 to 9223372036854775807. For any other
  Integer it is a fault. Comparing an Integer with those two ends never
  is.
- The text of an Integer is its digits in base ten, with a minus sign in
  front when it is below zero and no zeros in front. Zero is "0".
- A fault anywhere in an expression is a fault of the whole.

### Sums on paper

The definitions below work every answer out the way it is done on paper,
one digit at a time. They use no number larger than 99.

The size of a number is a list of its digits, the ones first: 907 is
`[7, 0, 9]`. Zeros at the top change nothing, so `[7, 0, 9, 0]` is 907
as well, and an empty list is zero. `trimmed` takes them off.

```spec
term Digit: integer, 0..9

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

A column is split into the digit that stays and what is carried with the
two words that round down. A column is never below zero, so they give
what any division would.

```spec
term Carry:  integer, 0..9
term Borrow: integer, 0..1

define sum(a: list of Digit, b: list of Digit, carry: Carry) -> list of Digit
  = if len(a) == 0 and len(b) == 0 then (if carry == 0 then [] else [carry])
    else if len(a) == 0 then sum([0], b, carry)
    else if len(b) == 0 then sum(a, [0], carry)
    else let column = at(a, 0) + at(b, 0) + carry in
         [column mod 10] ++ sum(rest(a), rest(b), column div 10)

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
         [column mod 10] ++ times_digit(rest(a), d, column div 10)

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
term Taken:  Took(count: integer, left: list of Digit)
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
term Found: Is(Whole) | Fails

define one(u: Unary, a: Whole) -> Whole
  = match u
      | Negated -> opposite(a)
      | Size    -> whole(false, a.digits)

define two(o: Binary, a: Whole, b: Whole) -> Found
  = match o
      | Plus  -> Is(plus(a, b))
      | Minus -> Is(plus(a, opposite(b)))
      | Times -> Is(whole(a.negative != b.negative, product(a.digits, b.digits)))
      | Quot  -> if is_zero(b) then Fails
                 else Is(whole(a.negative != b.negative, shared(a.digits, b.digits).quotient))
      | Rem   -> if is_zero(b) then Fails
                 else Is(whole(a.negative, shared(a.digits, b.digits).left))
      | Least -> Is(if is_less(b, a) then b else a)
      | Most  -> Is(if is_less(a, b) then b else a)
```

### To and from text and the sized type

The digits of a number that is not below zero are found by dividing by
ten until nothing is left. One below zero has the digits of the number
as far above it.

A text says an Integer when it is one or more digits, with at most a
minus sign in front.

An Integer fits an `i64` when it is no further from zero than that type
goes: 9223372036854775808 below, and one less than that above.

```spec
term Numerals: text, 0..20 chars of "1234567890"

define digits_of(n: natural) -> list of Digit
  = if n == 0 then [] else [n mod 10] ++ digits_of(n div 10)

define whole_of(n: integer) -> Whole
  = if n < 0 then whole(true, digits_of(-n)) else whole(false, digits_of(n))

-- The digits of a text, the last one first.
define read(t: Numerals) -> list of Digit
  = if len(t) == 0 then []
    else [code(char_at(t, len(t) - 1)) - code("0")] ++ read(slice(t, 0, len(t) - 1))

define all_digits(t: text) -> bool
  = len(t) == 0
    or (code("0") <= code(char_at(t, 0)) and code(char_at(t, 0)) <= code("9")
        and all_digits(slice(t, 1, len(t))))

define unsigned(t: text) -> text
  = if starts_with(t, "-") then slice(t, 1, len(t)) else t

define is_integer_text(t: text) -> bool
  = len(unsigned(t)) > 0 and all_digits(unsigned(t))

define fits(a: Whole) -> bool
  = if a.negative then order(a.digits, read("9223372036854775808")) != Larger
    else order(a.digits, read("9223372036854775808")) == Smaller

-- The number a size stands for.
define counted(a: list of Digit) -> natural
  = if len(a) == 0 then 0 else counted(rest(a)) * 10 + at(a, 0)

define sized_of(a: Whole) -> i64
  where fits(a)
  = i64(if a.negative then -counted(a.digits) else counted(a.digits))

-- The digits of a size as text, the top one first.
define in_digits(a: list of Digit) -> text
  = if len(a) == 0 then "" else in_digits(rest(a)) ++ text(at(a, 0))

define shown(a: Whole) -> text
  = if is_zero(a) then "0"
    else (if a.negative then "-" else "") ++ in_digits(trimmed(a.digits))
```

### Which type a piece has

Whether an answer must fit depends on the type of the piece that gives
it, and that follows from its parts. A `Sort` is one of three. `Sized`
is an `i64`: the argument of that type, and whatever the name of the
type is written over. `Written` is a written number, with any minus
signs in front of it. `Plain` is an Integer of any size: the two Integer
arguments, and whatever is read from a text.

A minus sign in front leaves the sort as it is. `abs` does too, but for
a written number, of which it gives a plain Integer. Where two pieces
meet under an operator, `min` or `max`, one that is plain makes the
whole plain. Failing that, one that is sized makes the whole sized,
since a written number beside it takes the type on. Two written numbers
make a plain Integer.

```spec
term Sort: Plain | Sized | Written

define met(a: Sort, b: Sort) -> Sort
  = if a == Plain or b == Plain then Plain
    else if a == Sized or b == Sized then Sized
    else Plain

define sort(e: Expr) -> Sort
  = match e
      | X | Y                -> Plain
      | Read(_) | ReadOdd(_) -> Plain
      | I | Fitted(_)        -> Sized
      | Lit(_)               -> Written
      | One(u, a)            -> if u == Size and sort(a) == Written then Plain else sort(a)
      | Two(_, a, b)         -> met(sort(a), sort(b))

-- What a piece of a sort gives: in the sized type the answer must fit.
define kept(s: Sort, a: Whole) -> Found
  = if s == Sized and not fits(a) then Fails else Is(a)
```

### The answer

The three arguments travel together as an `Asked`. `worth` gives what an
expression is worth, or says that it meets a fault. The two sides of an
operator are both worked out, the left one first, and a fault in either
is a fault of the whole.

```spec
term Asked: Question(x: Whole, y: Whole, i: Whole)

define end(e: End) -> Whole
  = match e
      | Lowest             -> whole(true, read("9223372036854775808"))
      | Highest            -> whole(false, read("9223372036854775807"))
      | HighestWithoutSign -> whole(false, read("18446744073709551615"))

define given(g: Given) -> Whole
  = match g
      | Above(digits) -> whole(false, read(digits))
      | Below(digits) -> whole(true, read(digits))
      | Beside(e, s)  -> plus(end(e), whole_of(s))

define worth(e: Expr, q: Asked) -> Found
  = match e
      | X            -> Is(q.x)
      | Y            -> Is(q.y)
      | I            -> Is(q.i)
      | Lit(v)       -> Is(whole_of(v))
      | Read(t)      -> Is(whole(false, read(t)))
      | ReadOdd(t)   -> if is_integer_text(t) then Is(whole(starts_with(t, "-"), read(unsigned(t))))
                        else Fails
      | Fitted(a)    -> let Is(v) = worth(a, q) else Fails in
                        kept(Sized, v)
      | One(u, a)    -> let Is(v) = worth(a, q) else Fails in
                        kept(sort(e), one(u, v))
      | Two(o, a, b) -> let Is(v) = worth(a, q) else Fails in
                        let Is(w) = worth(b, q) else Fails in
                        let Is(r) = two(o, v, w) else Fails in
                        kept(sort(e), r)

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
      | GiveInteger(a) -> let Is(v) = worth(a, q) else Fault in Gives(AnInteger(shown(v)))
      | GiveSized(a)   -> let Is(v) = worth(a, q) else Fault in
                          if fits(v) then Gives(In64(sized_of(v))) else Fault
      | GiveText(a)    -> let Is(v) = worth(a, q) else Fault in Gives(Wording(shown(v)))
      | GiveFits(a)    -> let Is(v) = worth(a, q) else Fault in Gives(Truth(fits(v)))
      | GiveCompared(c, a, b)
          -> let Is(v) = worth(a, q) else Fault in
             let Is(w) = worth(b, q) else Fault in
             Gives(Truth(compared(c, v, w)))

requirement big_outcome(body: Body, x: Given, y: Given, i: i64) -> Outcome
  = answer(body, Question(given(x), given(y), whole_of(i)))
```

## Examples: big_outcome

Sums, differences and products go past the largest `i64`, 9223372036854775807,
and past twice that, as if nothing were there.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(Two(Plus, X, Y)) | Above("9223372036854775807") | Above("1") | 0 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(Two(Plus, X, X)) | Above("9223372036854775808") | Above("0") | 0 | Gives(AnInteger("18446744073709551616")) |
| GiveInteger(Two(Plus, X, Y)) | Above("18446744073709551615") | Above("1") | 0 | Gives(AnInteger("18446744073709551616")) |
| GiveInteger(Two(Minus, X, Y)) | Below("9223372036854775808") | Above("1") | 0 | Gives(AnInteger("-9223372036854775809")) |
| GiveInteger(Two(Minus, X, Y)) | Above("1") | Above("18446744073709551616") | 0 | Gives(AnInteger("-18446744073709551615")) |
| GiveInteger(Two(Times, X, Y)) | Above("4294967296") | Above("4294967296") | 0 | Gives(AnInteger("18446744073709551616")) |
| GiveInteger(Two(Times, X, Y)) | Above("3037000500") | Above("3037000500") | 0 | Gives(AnInteger("9223372037000250000")) |
| GiveInteger(Two(Times, X, X)) | Above("18446744073709551616") | Above("0") | 0 | Gives(AnInteger("340282366920938463463374607431768211456")) |
| GiveInteger(Two(Times, Two(Times, X, X), Two(Times, X, X))) | Above("18446744073709551616") | Above("0") | 0 | Gives(AnInteger("115792089237316195423570985008687907853269984665640564039457584007913129639936")) |
| GiveInteger(Two(Times, X, Y)) | Below("99999999999999999999") | Above("99999999999999999999") | 0 | Gives(AnInteger("-9999999999999999999800000000000000000001")) |
| GiveInteger(Two(Times, X, Y)) | Below("99999999999999999999") | Below("99999999999999999999") | 0 | Gives(AnInteger("9999999999999999999800000000000000000001")) |

Numbers on different sides of zero, and zero itself. There is one zero.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(Two(Plus, X, Y)) | Above("5") | Below("7") | 0 | Gives(AnInteger("-2")) |
| GiveInteger(Two(Plus, X, Y)) | Below("5") | Above("7") | 0 | Gives(AnInteger("2")) |
| GiveInteger(Two(Plus, X, Y)) | Above("18446744073709551616") | Below("18446744073709551616") | 0 | Gives(AnInteger("0")) |
| GiveInteger(Two(Minus, X, Y)) | Above("10000000000000000000") | Above("1") | 0 | Gives(AnInteger("9999999999999999999")) |
| GiveInteger(Two(Minus, X, Y)) | Above("5") | Below("7") | 0 | Gives(AnInteger("12")) |
| GiveInteger(Two(Minus, X, X)) | Below("5") | Above("0") | 0 | Gives(AnInteger("0")) |
| GiveInteger(X) | Below("0") | Above("0") | 0 | Gives(AnInteger("0")) |
| GiveInteger(X) | Below("007") | Above("0") | 0 | Gives(AnInteger("-7")) |
| GiveInteger(One(Negated, X)) | Above("0") | Above("0") | 0 | Gives(AnInteger("0")) |
| GiveInteger(One(Negated, X)) | Above("5") | Above("0") | 0 | Gives(AnInteger("-5")) |
| GiveInteger(One(Negated, One(Negated, X))) | Above("5") | Above("0") | 0 | Gives(AnInteger("5")) |
| GiveInteger(Two(Times, X, Y)) | Below("5") | Above("0") | 0 | Gives(AnInteger("0")) |
| GiveInteger(One(Size, X)) | Below("18446744073709551616") | Above("0") | 0 | Gives(AnInteger("18446744073709551616")) |
| GiveInteger(One(Size, X)) | Above("5") | Above("0") | 0 | Gives(AnInteger("5")) |
| GiveInteger(Two(Least, X, Y)) | Below("5") | Above("3") | 0 | Gives(AnInteger("-5")) |
| GiveInteger(Two(Most, X, Y)) | Below("5") | Above("3") | 0 | Gives(AnInteger("3")) |
| GiveInteger(Two(Least, X, Y)) | Below("18446744073709551616") | Below("18446744073709551617") | 0 | Gives(AnInteger("-18446744073709551617")) |
| GiveInteger(Two(Most, X, Y)) | Above("18446744073709551616") | Above("18446744073709551617") | 0 | Gives(AnInteger("18446744073709551617")) |

A division rounds toward zero, and what is left over is on the same side
of zero as the number divided.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(Two(Quot, X, Y)) | Above("7") | Above("2") | 0 | Gives(AnInteger("3")) |
| GiveInteger(Two(Quot, X, Y)) | Below("7") | Above("2") | 0 | Gives(AnInteger("-3")) |
| GiveInteger(Two(Quot, X, Y)) | Above("7") | Below("2") | 0 | Gives(AnInteger("-3")) |
| GiveInteger(Two(Quot, X, Y)) | Below("7") | Below("2") | 0 | Gives(AnInteger("3")) |
| GiveInteger(Two(Rem, X, Y)) | Above("7") | Above("2") | 0 | Gives(AnInteger("1")) |
| GiveInteger(Two(Rem, X, Y)) | Below("7") | Above("2") | 0 | Gives(AnInteger("-1")) |
| GiveInteger(Two(Rem, X, Y)) | Above("7") | Below("2") | 0 | Gives(AnInteger("1")) |
| GiveInteger(Two(Rem, X, Y)) | Below("7") | Below("2") | 0 | Gives(AnInteger("-1")) |
| GiveInteger(Two(Quot, X, Y)) | Above("6") | Above("7") | 0 | Gives(AnInteger("0")) |
| GiveInteger(Two(Rem, X, Y)) | Below("6") | Above("7") | 0 | Gives(AnInteger("-6")) |
| GiveInteger(Two(Quot, X, Y)) | Above("0") | Below("7") | 0 | Gives(AnInteger("0")) |
| GiveInteger(Two(Quot, X, Y)) | Above("99999999999999999999") | Above("3") | 0 | Gives(AnInteger("33333333333333333333")) |
| GiveInteger(Two(Quot, X, Y)) | Above("10000000000000000000") | Above("9999999999") | 0 | Gives(AnInteger("1000000000")) |
| GiveInteger(Two(Rem, X, Y)) | Above("10000000000000000000") | Above("9999999999") | 0 | Gives(AnInteger("1000000000")) |
| GiveInteger(Two(Quot, Two(Times, X, X), Y)) | Above("18446744073709551616") | Above("3") | 0 | Gives(AnInteger("113427455640312821154458202477256070485")) |
| GiveInteger(Two(Rem, Two(Times, X, X), Y)) | Above("18446744073709551616") | Above("3") | 0 | Gives(AnInteger("1")) |
| GiveInteger(Two(Quot, Two(Times, X, X), Y)) | Below("18446744073709551616") | Below("9223372036854775808") | 0 | Gives(AnInteger("-36893488147419103232")) |
| GiveInteger(Two(Rem, Two(Times, X, X), Y)) | Above("18446744073709551616") | Below("18446744073709551615") | 0 | Gives(AnInteger("1")) |
| GiveInteger(Two(Plus, Two(Times, Two(Quot, X, Y), Y), Two(Rem, X, Y))) | Below("12345678901234567890") | Above("987654321") | 0 | Gives(AnInteger("-12345678901234567890")) |

Dividing by zero is a fault, and a fault inside is a fault of the whole.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(Two(Quot, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveInteger(Two(Rem, X, Y)) | Above("7") | Below("0") | 0 | Fault |
| GiveInteger(Two(Quot, X, Y)) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(Two(Quot, X, Two(Minus, Y, Y))) | Above("7") | Above("18446744073709551616") | 0 | Fault |
| GiveInteger(Two(Times, Y, Two(Quot, X, Y))) | Above("7") | Above("0") | 0 | Fault |
| GiveInteger(Two(Least, X, Two(Rem, X, Y))) | Above("7") | Above("0") | 0 | Fault |
| GiveText(Two(Quot, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveFits(Two(Quot, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveCompared(Equal, Two(Quot, X, Y), Two(Quot, X, Y)) | Above("7") | Above("0") | 0 | Fault |
| GiveSized(Two(Quot, X, Y)) | Above("7") | Above("0") | 0 | Fault |

An `i64` among Integers. By itself it is an Integer, and where it meets
one the arithmetic is of Integers, so nothing has to fit.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(I) | Above("0") | Above("0") | 0 | Gives(AnInteger("0")) |
| GiveInteger(I) | Above("0") | Above("0") | -12 | Gives(AnInteger("-12")) |
| GiveInteger(I) | Above("0") | Above("0") | 9223372036854775807 | Gives(AnInteger("9223372036854775807")) |
| GiveInteger(I) | Above("0") | Above("0") | -9223372036854775808 | Gives(AnInteger("-9223372036854775808")) |
| GiveInteger(Two(Plus, X, I)) | Above("1") | Above("0") | 9223372036854775807 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(Two(Plus, I, X)) | Above("1") | Above("0") | 9223372036854775807 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(Two(Minus, I, X)) | Above("1") | Above("0") | -9223372036854775808 | Gives(AnInteger("-9223372036854775809")) |
| GiveInteger(Two(Times, Two(Plus, X, I), I)) | Above("0") | Above("0") | -9223372036854775807 | Gives(AnInteger("85070591730234615847396907784232501249")) |
| GiveInteger(Two(Times, X, I)) | Above("18446744073709551616") | Above("0") | -9223372036854775808 | Gives(AnInteger("-170141183460469231731687303715884105728")) |
| GiveInteger(Two(Quot, X, I)) | Above("18446744073709551616") | Above("0") | -2 | Gives(AnInteger("-9223372036854775808")) |
| GiveInteger(Two(Rem, X, I)) | Below("18446744073709551617") | Above("0") | 9223372036854775807 | Gives(AnInteger("-3")) |
| GiveInteger(Two(Least, X, I)) | Above("18446744073709551616") | Above("0") | 5 | Gives(AnInteger("5")) |
| GiveInteger(Two(Plus, I, Read("1"))) | Above("0") | Above("0") | 9223372036854775807 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(Two(Plus, X, Lit(9))) | Above("99999999999999999999") | Above("0") | 0 | Gives(AnInteger("100000000000000000008")) |

Where both sides are an `i64` the answer must fit. A written number
beside an `i64` is one, and so is whatever the name of the type is
written over.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(Two(Plus, I, Lit(1))) | Above("0") | Above("0") | 9223372036854775807 | Fault |
| GiveInteger(Two(Plus, I, Lit(1))) | Above("0") | Above("0") | 9223372036854775806 | Gives(AnInteger("9223372036854775807")) |
| GiveInteger(Two(Plus, Lit(1), I)) | Above("0") | Above("0") | 9223372036854775807 | Fault |
| GiveInteger(Two(Minus, I, Lit(2))) | Above("0") | Above("0") | -9223372036854775807 | Fault |
| GiveInteger(Two(Plus, I, I)) | Above("0") | Above("0") | -9223372036854775808 | Fault |
| GiveInteger(Two(Times, I, I)) | Above("0") | Above("0") | 3037000500 | Fault |
| GiveInteger(Two(Times, I, I)) | Above("0") | Above("0") | 3037000499 | Gives(AnInteger("9223372030926249001")) |
| GiveInteger(One(Negated, I)) | Above("0") | Above("0") | -9223372036854775808 | Fault |
| GiveInteger(One(Negated, I)) | Above("0") | Above("0") | 9223372036854775807 | Gives(AnInteger("-9223372036854775807")) |
| GiveInteger(One(Size, I)) | Above("0") | Above("0") | -9223372036854775808 | Fault |
| GiveInteger(One(Size, I)) | Above("0") | Above("0") | -9223372036854775807 | Gives(AnInteger("9223372036854775807")) |
| GiveInteger(Two(Quot, I, One(Negated, Lit(1)))) | Above("0") | Above("0") | -9223372036854775808 | Fault |
| GiveInteger(Two(Rem, I, One(Negated, Lit(1)))) | Above("0") | Above("0") | -9223372036854775808 | Gives(AnInteger("0")) |
| GiveInteger(Two(Quot, Two(Plus, X, I), One(Negated, Lit(1)))) | Above("0") | Above("0") | -9223372036854775808 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(Two(Plus, Two(Most, I, Lit(1)), I)) | Above("0") | Above("0") | 9223372036854775807 | Fault |
| GiveInteger(Two(Plus, I, Fitted(X))) | Above("1") | Above("0") | 9223372036854775807 | Fault |
| GiveInteger(Two(Plus, Fitted(X), Y)) | Above("9223372036854775807") | Above("1") | 0 | Gives(AnInteger("9223372036854775808")) |

What is made of written numbers alone is a plain Integer, but for a
minus sign in front, which is part of the written number.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(Two(Minus, I, One(Negated, Lit(1)))) | Above("0") | Above("0") | 9223372036854775807 | Fault |
| GiveInteger(Two(Plus, I, One(Negated, One(Negated, Lit(1))))) | Above("0") | Above("0") | 9223372036854775807 | Fault |
| GiveInteger(Two(Plus, I, One(Size, Lit(1)))) | Above("0") | Above("0") | 9223372036854775807 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(Two(Plus, I, Two(Most, Lit(1), Lit(0)))) | Above("0") | Above("0") | 9223372036854775807 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(Two(Plus, I, Two(Plus, Lit(1), Lit(0)))) | Above("0") | Above("0") | 9223372036854775807 | Gives(AnInteger("9223372036854775808")) |
| GiveInteger(One(Negated, Lit(3))) | Above("0") | Above("0") | 0 | Gives(AnInteger("-3")) |
| GiveSized(Lit(3)) | Above("0") | Above("0") | 0 | Gives(In64(3)) |

From a text. Zeros in front change nothing, and a minus sign in front is
read. Anything else but digits is a fault, and so is no digits at all.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(Read("123")) | Above("0") | Above("0") | 0 | Gives(AnInteger("123")) |
| GiveInteger(Read("007")) | Above("0") | Above("0") | 0 | Gives(AnInteger("7")) |
| GiveInteger(Read("0")) | Above("0") | Above("0") | 0 | Gives(AnInteger("0")) |
| GiveInteger(Read("000")) | Above("0") | Above("0") | 0 | Gives(AnInteger("0")) |
| GiveInteger(Read("18446744073709551616")) | Above("0") | Above("0") | 0 | Gives(AnInteger("18446744073709551616")) |
| GiveInteger(Two(Times, Read("99999999999999999999"), Read("00000000000000000100"))) | Above("0") | Above("0") | 0 | Gives(AnInteger("9999999999999999999900")) |
| GiveInteger(ReadOdd("11")) | Above("0") | Above("0") | 0 | Gives(AnInteger("11")) |
| GiveInteger(ReadOdd("-1")) | Above("0") | Above("0") | 0 | Gives(AnInteger("-1")) |
| GiveInteger(ReadOdd("-11")) | Above("0") | Above("0") | 0 | Gives(AnInteger("-11")) |
| GiveInteger(One(Negated, ReadOdd("-1"))) | Above("0") | Above("0") | 0 | Gives(AnInteger("1")) |
| GiveInteger(Two(Plus, I, ReadOdd("-1"))) | Above("0") | Above("0") | -9223372036854775808 | Gives(AnInteger("-9223372036854775809")) |
| GiveInteger(ReadOdd("")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("-")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("--1")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("1-")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("- 1")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("+1")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("1.1")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd(" 1")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("1 ")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(ReadOdd("1a")) | Above("0") | Above("0") | 0 | Fault |
| GiveInteger(Two(Plus, X, ReadOdd("1-1"))) | Above("0") | Above("0") | 0 | Fault |

To an `i64`, and whether there is one. The last `i64` above zero is
9223372036854775807, and the last below is one further out.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveSized(X) | Above("12") | Above("0") | 0 | Gives(In64(12)) |
| GiveSized(X) | Below("12") | Above("0") | 0 | Gives(In64(-12)) |
| GiveSized(X) | Above("9223372036854775807") | Above("0") | 0 | Gives(In64(9223372036854775807)) |
| GiveSized(X) | Above("9223372036854775808") | Above("0") | 0 | Fault |
| GiveSized(X) | Below("9223372036854775808") | Above("0") | 0 | Gives(In64(-9223372036854775808)) |
| GiveSized(X) | Below("9223372036854775809") | Above("0") | 0 | Fault |
| GiveSized(X) | Beside(Highest, 0) | Above("0") | 0 | Gives(In64(9223372036854775807)) |
| GiveSized(X) | Beside(Highest, 1) | Above("0") | 0 | Fault |
| GiveSized(X) | Beside(Lowest, 0) | Above("0") | 0 | Gives(In64(-9223372036854775808)) |
| GiveSized(X) | Beside(Lowest, -1) | Above("0") | 0 | Fault |
| GiveSized(Two(Plus, X, Y)) | Below("9223372036854775808") | Above("1") | 0 | Gives(In64(-9223372036854775807)) |
| GiveSized(X) | Above("18446744073709551616") | Above("0") | 0 | Fault |
| GiveSized(X) | Below("99999999999999999999") | Above("0") | 0 | Fault |
| GiveSized(Two(Minus, Two(Plus, X, Y), Y)) | Above("5") | Above("18446744073709551616") | 0 | Gives(In64(5)) |
| GiveSized(Two(Quot, Two(Times, X, X), X)) | Above("4294967296") | Above("0") | 0 | Gives(In64(4294967296)) |
| GiveSized(I) | Above("0") | Above("0") | -9223372036854775808 | Gives(In64(-9223372036854775808)) |
| GiveSized(Two(Plus, X, I)) | Above("0") | Above("0") | -9223372036854775808 | Gives(In64(-9223372036854775808)) |
| GiveInteger(Fitted(Two(Plus, X, Y))) | Above("9223372036854775807") | Above("1") | 0 | Fault |
| GiveFits(X) | Above("9223372036854775807") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(X) | Above("9223372036854775808") | Above("0") | 0 | Gives(Truth(false)) |
| GiveFits(X) | Below("9223372036854775808") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(X) | Below("9223372036854775809") | Above("0") | 0 | Gives(Truth(false)) |
| GiveFits(X) | Above("0") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(X) | Beside(HighestWithoutSign, 0) | Above("0") | 0 | Gives(Truth(false)) |
| GiveFits(Two(Times, X, X)) | Above("3037000499") | Above("0") | 0 | Gives(Truth(true)) |
| GiveFits(Two(Times, X, X)) | Above("3037000500") | Above("0") | 0 | Gives(Truth(false)) |
| GiveFits(Two(Times, X, Y)) | Below("4294967296") | Above("2147483648") | 0 | Gives(Truth(true)) |
| GiveFits(Two(Times, X, Y)) | Above("4294967296") | Above("2147483648") | 0 | Gives(Truth(false)) |
| GiveFits(I) | Above("0") | Above("0") | -9223372036854775808 | Gives(Truth(true)) |
| GiveFits(Two(Plus, I, I)) | Above("0") | Above("0") | 9223372036854775807 | Fault |

A step from an end.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveInteger(X) | Beside(Highest, 2) | Above("0") | 0 | Gives(AnInteger("9223372036854775809")) |
| GiveInteger(X) | Beside(Lowest, -2) | Above("0") | 0 | Gives(AnInteger("-9223372036854775810")) |
| GiveInteger(X) | Beside(Lowest, 1) | Above("0") | 0 | Gives(AnInteger("-9223372036854775807")) |
| GiveInteger(X) | Beside(HighestWithoutSign, 0) | Above("0") | 0 | Gives(AnInteger("18446744073709551615")) |
| GiveInteger(Two(Plus, X, Y)) | Beside(HighestWithoutSign, 1) | Beside(Lowest, 0) | 0 | Gives(AnInteger("9223372036854775808")) |

Written out.

| body | x | y | i | result |
|---|---|---|---|---|
| GiveText(X) | Above("12") | Above("0") | 0 | Gives(Wording("12")) |
| GiveText(X) | Below("12") | Above("0") | 0 | Gives(Wording("-12")) |
| GiveText(X) | Above("0012") | Above("0") | 0 | Gives(Wording("12")) |
| GiveText(X) | Below("0") | Above("0") | 0 | Gives(Wording("0")) |
| GiveText(Two(Times, X, Y)) | Below("18446744073709551616") | Above("10") | 0 | Gives(Wording("-184467440737095516160")) |
| GiveText(I) | Above("0") | Above("0") | -9223372036854775808 | Gives(Wording("-9223372036854775808")) |
| GiveText(One(Negated, Lit(3))) | Above("0") | Above("0") | 0 | Gives(Wording("-3")) |

Two Integers compared, and an Integer with an `i64`.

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
| GiveCompared(Equal, Two(Times, X, X), Two(Plus, Two(Times, Y, Y), Lit(1))) | Above("18446744073709551616") | Above("18446744073709551616") | 0 | Gives(Truth(false)) |
| GiveCompared(AtLeast, Two(Times, X, X), Two(Plus, Two(Times, Y, Y), Lit(1))) | Above("18446744073709551616") | Above("18446744073709551616") | 0 | Gives(Truth(false)) |
| GiveCompared(Equal, Two(Minus, X, Y), I) | Above("18446744073709551616") | Above("18446744073709551619") | -3 | Gives(Truth(true)) |
| GiveCompared(Less, I, X) | Above("9223372036854775808") | Above("0") | 9223372036854775807 | Gives(Truth(true)) |
| GiveCompared(More, I, X) | Below("9223372036854775809") | Above("0") | -9223372036854775808 | Gives(Truth(true)) |
| GiveCompared(Equal, I, Lit(3)) | Above("0") | Above("0") | 3 | Gives(Truth(true)) |
| GiveCompared(Equal, Fitted(X), X) | Above("9223372036854775808") | Above("0") | 0 | Fault |

## What always holds

Adding a number and taking it away again changes nothing, however far
past 64 bits the sum went. The order of a sum does not matter.

```spec
property for all x: Given, y: Given:
  big_outcome(GiveInteger(Two(Minus, Two(Plus, X, Y), Y)), x, y, 0)
  == big_outcome(GiveInteger(X), x, y, 0)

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
  then big_outcome(GiveInteger(Two(Quot, X, Y)), x, Below(y), 0) == Fault
       and big_outcome(GiveInteger(Two(Rem, X, Y)), x, Below(y), 0) == Fault
  else big_outcome(GiveInteger(Two(Plus, Two(Times, Two(Quot, X, Y), Y), Two(Rem, X, Y))), x, Below(y), 0)
         == big_outcome(GiveInteger(X), x, Below(y), 0)
       and big_outcome(GiveCompared(Less, One(Size, Two(Rem, X, Y)), One(Size, Y)), x, Below(y), 0)
         == Gives(Truth(true))
```

An `i64` used as an Integer and brought back is the `i64`, and it is
written out as the `i64` is. An Integer is brought to an `i64` without a
fault exactly when it is within the two ends. Two numbers of ten digits
have a product on either side of the largest `i64`.

```spec
property for all i: i64:
  big_outcome(GiveSized(Two(Plus, X, I)), Above("0"), Above("0"), i) == Gives(In64(i))
  and big_outcome(GiveInteger(I), Above("0"), Above("0"), i) == Gives(AnInteger(text(i)))
  and big_outcome(GiveText(I), Above("0"), Above("0"), i) == Gives(Wording(text(i)))

property for all x: Short, y: Short:
  (big_outcome(GiveFits(Two(Times, X, Y)), Above(x), Below(y), 0) == Gives(Truth(true)))
  == (big_outcome(GiveSized(Two(Times, X, Y)), Above(x), Below(y), 0) != Fault)
```

A sum of an `i64` and one more is a fault only at the last `i64`, and a
sum of an Integer and one more never is.

```spec
property for all i: i64:
  (big_outcome(GiveInteger(Two(Plus, I, Lit(1))), Above("0"), Above("0"), i) == Fault)
  == (i == 9223372036854775807)

property for all x: Given:
  big_outcome(GiveCompared(More, Two(Plus, X, Lit(1)), X), x, Above("0"), 0) == Gives(Truth(true))
```

Where an `i64` can hold the answer, the arithmetic in that type and the
arithmetic of Integers give the same one, and it is the one worked out
here on paper: the product, the difference, and the division and
remainder with their signs. In the second of each pair x is zero, and
the sum with it makes an Integer of the `i64`.

```spec
term Modest: i64, -30000..30000

define alone(i: Modest, e: Expr) -> Outcome
  = big_outcome(GiveSized(e), Above("0"), Above("0"), i)

property for all i: Modest, d: Small:
  alone(i, Two(Times, I, I)) == Gives(In64(i * i))
  and alone(i, Two(Times, Two(Plus, X, I), I)) == Gives(In64(i * i))
  and alone(i, Two(Minus, I, Lit(d))) == Gives(In64(i64(i - d)))
  and alone(i, Two(Minus, Two(Plus, X, I), Lit(d))) == Gives(In64(i64(i - d)))

property for all i: Modest, d: Small:
  d == 0
  or (alone(i, Two(Quot, I, One(Negated, Lit(d)))) == Gives(In64(i64(i quot (-d))))
      and alone(i, Two(Quot, Two(Plus, X, I), One(Negated, Lit(d)))) == Gives(In64(i64(i quot (-d))))
      and alone(i, Two(Rem, I, One(Negated, Lit(d)))) == Gives(In64(i64(i rem (-d))))
      and alone(i, Two(Rem, Two(Plus, X, I), One(Negated, Lit(d)))) == Gives(In64(i64(i rem (-d)))))
```

## What the checker accepts

The trees above hold only what is sound. What the checker refuses is
listed one by one. Each `Trial` is a spec of one or two lines, which
`big_trial` spells out, and `big_accepted` says whether the checker
accepts it. The tool is given those lines as a whole spec and asked only
whether it is one.

The rules:

- The word integer is a type wherever a type may be written: for a
  parameter and a result, of a definition and of a requirement, for a
  term, for the items of a list and for a value a case carries.
- `+`, `-`, `*`, `quot` and `rem` take two Integers and give an Integer.
  The comparisons take two Integers and give a bool. A minus sign in
  front of an Integer gives an Integer. `abs`, `min` and `max` take
  Integers and give one.
- A written number is an Integer, of any length. It may stand alone
  where an Integer is wanted, and beside one in arithmetic or in a
  comparison.
- An `i64` is used as an Integer by itself: given where an Integer is
  wanted, and beside one in arithmetic, in a comparison and in `min`.
  What the two make together is an Integer.
- An Integer is not used as an `i64` by itself. That is written, with
  the name of the sized type, which takes one number: an Integer or an
  `i64`, and not a text. A sum of an Integer and an `i64` is an Integer,
  so it will not do as an `i64` either.
- Whether an Integer fits is a comparison with the two ends of the type.
- The name of the plain type reads a text. It is not written over a
  number, of either type.
- `/` between two Integers is the true quotient, which the numbers file
  describes. The checker lets it be given as an Integer, and it is a
  fault when it does not divide exactly. `%` is not an operator.
- The name of a sized type for a Real takes an Integer, and rounds. An
  Integer is not used as one by itself, and an Integer times one is a
  Real, which is not used as an Integer.
- `text` takes an Integer. `len` does not.
- A term may be an Integer with a range. The two ends are written
  Integers, of any length. The values of such a term are still Integers.
- A written Integer may stand in a pattern.
- The names integer and `i64` are types, and nothing else can be called
  by them. The older names for an Integer are not types, and a spec that
  uses one is refused.
- The older functions `to_big(i)`, `big_of(t)`, `to_int(n)`,
  `fits_int(n)` and `to_text(n)` are not built in. Using one is refused
  like any unknown name, and a spec may define its own by any of those
  names.

```spec
term Trial:
  | Arithmetic
  | Compared
  | MinusInFront
  | AbsMinMax
  | WrittenAlone
  | LongWritten
  | WithWritten
  | ComparedWithWritten
  | SizedAsInteger
  | SizedProductAsInteger
  | SizedTermAsInteger
  | WithSized
  | WordsWithSized
  | EqualToSized
  | MinWithSized
  | FromText
  | WrittenOut
  | ToSized
  | SizedToSized
  | FitsByComparison
  | SizedFitsByComparison
  | ToSingle
  | TrueQuotient
  | PlainTerm
  | RangedTerm
  | LongRange
  | InRequirement
  | InList
  | InCase
  | NamedInPattern
  | WrittenInPattern
  | OwnToBig
  | OwnBigOf
  | OwnToInt
  | OwnFitsInt
  | IntegerAsSized
  | SumWithSizedAsSized
  | MinWithSizedAsSized
  | TimesSingleAsInteger
  | IntegerAsSingle
  | IntegerFromSized
  | IntegerFromInteger
  | SizedFromText
  | SizedFromTwo
  | LengthOfInteger
  | RangeOfReals
  | PercentSign
  | OldBig
  | OldInt
  | OldToBig
  | OldBigOf
  | OldToInt
  | OldFitsInt
  | OldToText
  | IntegerTaken
  | SizedTaken

requirement big_trial(trial: Trial) -> text
  = match trial
      | Arithmetic            -> "define h(a: integer, b: integer) -> integer = a + b - a * b quot a rem b\n"
      | Compared              -> "define h(a: integer, b: integer) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b\n"
      | MinusInFront          -> "define h(a: integer) -> integer = -a\n"
      | AbsMinMax             -> "define h(a: integer, b: integer) -> integer = abs(min(a, max(a, b)))\n"
      | WrittenAlone          -> "define h() -> integer = 1\n"
      | LongWritten           -> "define h() -> integer = 99999999999999999999 + 1\n"
      | WithWritten           -> "define h(a: integer) -> integer = a + 1\n"
      | ComparedWithWritten   -> "define h(a: integer) -> bool = a < 0\n"
      | SizedAsInteger        -> "define h(i: i64) -> integer = i\n"
      | SizedProductAsInteger -> "define h(i: i64) -> integer = i * 10\n"
      | SizedTermAsInteger    -> "term Count: i64, 0..9\ndefine h(c: Count) -> integer = c\n"
      | WithSized             -> "define h(a: integer, i: i64) -> integer = a + i - a * i\n"
      | WordsWithSized        -> "define h(a: integer, i: i64) -> integer = a quot i + i rem a\n"
      | EqualToSized          -> "define h(a: integer, i: i64) -> bool = a == i\n"
      | MinWithSized          -> "define h(a: integer, i: i64) -> integer = min(a, i)\n"
      | FromText              -> "define h(t: text) -> integer = integer(t) + integer(\"12\")\n"
      | WrittenOut            -> "define h(a: integer) -> text = text(a)\n"
      | ToSized               -> "define h(a: integer) -> i64 = i64(a) + 1\n"
      | SizedToSized          -> "define h(i: i64) -> i64 = i64(i)\n"
      | FitsByComparison      -> "define h(a: integer) -> bool = -9223372036854775808 <= a and a <= 9223372036854775807\n"
      | SizedFitsByComparison -> "define h(i: i64) -> bool = -9223372036854775808 <= i and i <= 9223372036854775807\n"
      | ToSingle              -> "define h(a: integer) -> f32 = f32(a)\n"
      | TrueQuotient          -> "define h(a: integer, b: integer) -> integer = a / b\n"
      | PlainTerm             -> "term Count: integer\ndefine h(c: Count) -> integer = c + c\n"
      | RangedTerm            -> "term Count: integer, -5..5\ndefine h(c: Count) -> integer = c + 1\n"
      | LongRange             -> "term Count: integer, 0..99999999999999999999\ndefine h(c: Count) -> integer = c\n"
      | InRequirement         -> "requirement h(a: integer) -> integer = a\n"
      | InList                -> "define h(l: list of integer) -> integer = at(l, 0) + at([1], 0)\n"
      | InCase                -> "term Pair: Both(a: integer, b: integer)\ndefine h(p: Pair) -> integer = p.a * p.b\n"
      | NamedInPattern        -> "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(n) -> n\n"
      | WrittenInPattern      -> "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(0) -> 1 | else -> 2\n"
      | OwnToBig              -> "define to_big(i: i64) -> i64 = i\n"
      | OwnBigOf              -> "define big_of(t: text) -> integer = len(t)\n"
      | OwnToInt              -> "define to_int(i: i64) -> i64 = i\n"
      | OwnFitsInt            -> "define fits_int(i: i64) -> bool = true\n"
      | IntegerAsSized        -> "define h(a: integer) -> i64 = a\n"
      | SumWithSizedAsSized   -> "define h(a: integer, i: i64) -> i64 = a + i\n"
      | MinWithSizedAsSized   -> "define h(a: integer, i: i64) -> i64 = min(a, i)\n"
      | TimesSingleAsInteger  -> "define h(a: integer, x: f32) -> integer = a * x\n"
      | IntegerAsSingle       -> "define h(a: integer) -> f32 = a\n"
      | IntegerFromSized      -> "define h(i: i64) -> integer = integer(i)\n"
      | IntegerFromInteger    -> "define h(a: integer) -> integer = integer(a)\n"
      | SizedFromText         -> "define h(t: text) -> i64 = i64(t)\n"
      | SizedFromTwo          -> "define h(a: integer) -> i64 = i64(a, a)\n"
      | LengthOfInteger       -> "define h(a: integer) -> integer = len(a)\n"
      | RangeOfReals          -> "term Count: integer, 0.0..9.0\ndefine h(c: Count) -> integer = c\n"
      | PercentSign           -> "define h(a: integer, b: integer) -> integer = a % b\n"
      | OldBig                -> "define h(a: big) -> big = a\n"
      | OldInt                -> "define h(i: int) -> int = i\n"
      | OldToBig              -> "define h(i: i64) -> integer = to_big(i)\n"
      | OldBigOf              -> "define h(t: text) -> integer = big_of(t)\n"
      | OldToInt              -> "define h(a: integer) -> i64 = to_int(a)\n"
      | OldFitsInt            -> "define h(a: integer) -> bool = fits_int(a)\n"
      | OldToText             -> "define h(a: integer) -> text = to_text(a)\n"
      | IntegerTaken          -> "define integer(t: text) -> text = t\n"
      | SizedTaken            -> "define i64(a: integer) -> integer = a\n"

requirement big_accepted(trial: Trial) -> bool
  = match trial
      | Arithmetic | Compared | MinusInFront | AbsMinMax -> true
      | WrittenAlone | LongWritten | WithWritten | ComparedWithWritten -> true
      | SizedAsInteger | SizedProductAsInteger | SizedTermAsInteger | WithSized | WordsWithSized | EqualToSized | MinWithSized -> true
      | FromText | WrittenOut | ToSized | SizedToSized | FitsByComparison | SizedFitsByComparison | ToSingle | TrueQuotient -> true
      | PlainTerm | RangedTerm | LongRange | InRequirement | InList | InCase | NamedInPattern | WrittenInPattern -> true
      | OwnToBig | OwnBigOf | OwnToInt | OwnFitsInt -> true
      | else -> false
```

## Examples: big_accepted

| trial | result |
|---|---|
| Arithmetic | true |
| Compared | true |
| WrittenAlone | true |
| WithWritten | true |
| SizedAsInteger | true |
| WithSized | true |
| EqualToSized | true |
| ToSized | true |
| SizedToSized | true |
| ToSingle | true |
| TrueQuotient | true |
| RangedTerm | true |
| LongRange | true |
| InRequirement | true |
| WrittenInPattern | true |
| OwnToBig | true |
| OwnFitsInt | true |
| IntegerAsSized | false |
| SumWithSizedAsSized | false |
| TimesSingleAsInteger | false |
| IntegerAsSingle | false |
| IntegerFromSized | false |
| SizedFromText | false |
| LengthOfInteger | false |
| RangeOfReals | false |
| PercentSign | false |
| OldBig | false |
| OldToBig | false |
| OldToInt | false |
| IntegerTaken | false |
| SizedTaken | false |

## Terms, and what implementations are sent

A term may be an Integer, with or without a range:

```
term Count: integer
term Dozen: integer, 0..12
```

An argument outside the range is rejected.

An Integer goes to an implementation, and comes back, as a JSON number
when it is within 9007199254740992 of zero, which is two to the power
53. Every JSON reader holds such a number exactly. A larger one goes as
its digits in a text, since a JSON number cannot be relied on to hold
it:

```
42
"-18446744073709551616"
```

The text is the number as `text` gives it: a minus sign in front when it
is below zero, and no zeros in front. An `i64` crosses the same way, so
one further than that from zero is a text too. Either way of writing an
Integer is read, whatever its size.

For an Integer without a range, generated inputs lean toward small
numbers, toward the two ends of each sized type, and toward numbers just
past them, since that is where an implementation that stops at a sized
type goes wrong. The numbers file sets out which.

None of this is checked here. See below.

## Not checked

- That an argument outside the range of an Integer term is rejected, and
  what an Integer looks like on the wire. Nothing in these files checks
  what implementations are sent, for any type.
- Which Integers are generated.
- Numbers longer than about eighty digits. The answers here are worked
  out one digit at a time, so the trees are kept small. Nothing in the
  rules depends on the length.
- That an Integer holds as large a number as memory allows. There is no
  limit to find.
- The other sized types, the two words for division that rounds down,
  and the true quotient of two Integers. The numbers file asks about
  them, with numbers near the ends of each type.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] Is an Integer of any size a type of its own, apart from the 64-bit one? Yes. The plain type has no limit, and the sized type under it keeps one: a sum in it that does not fit is a fault that specs rely on.
- [x] What is it called? integer.
- [x] How is an Integer written in a spec? As its digits, however many. A number written without a point is an Integer.
- [x] May an Integer be mixed with an `i64`? Yes. The `i64` is an Integer, and the arithmetic is of Integers.
- [x] And two of the sized type? They stay in it, and the answer must fit. A written number beside one takes the type on.
- [x] How does `quot` round? Toward zero, and `rem` takes the sign of the left side, for an Integer of any size as for a sized one.
- [x] Is dividing by zero a fault? Yes.
- [x] May the text read as an Integer have a minus sign? Yes, one, in front, so that what `text` writes can be read back.
- [x] May it have zeros in front? Yes. They change nothing.
- [x] What is a text that is not digits? A fault.
- [x] What is an Integer too large for an `i64`, handed to the name of that type? A fault. A comparison with the two ends of the type asks first.
- [x] Do `abs`, `min`, `max` and `text` take an Integer? Yes.
- [x] What do `abs`, `min` and `max` of written numbers give? A plain Integer, as arithmetic on two written numbers does. Only a minus sign in front leaves a written number one.
- [x] Is there a way straight from an Integer to an `f32`? Yes, the name of that type, which rounds as it was written to.
- [x] May a requirement take and give back an Integer? Yes. It is a type like any other.
- [x] May an Integer term have a range? Yes, with its ends written as Integers of any length.
- [x] How does an Integer cross the wire? As a JSON number within two to the power 53 of zero, and as its digits in a text beyond.
- [x] Is the word integer reserved? Yes, as the name of every type for a number is.
