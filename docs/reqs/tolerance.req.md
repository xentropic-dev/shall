# How close is close enough

A sized type is compared exactly: an answer of 32 bits must be the same
32 bits. A plain Real leaves its precision unstated, so it cannot be held
to exact bits. It is compared to a tolerance, and the spec must state
one. Until it does, a Real answer cannot be matched. There is no
tolerance by default.

A tolerance belongs to a term, since it is a fact about the quantity. It
comes last, after the range when there is one:

```
term Pixels: real, -4096..4096
term Yards:  real, 0..200, within 0.01
term Share:  real, within 0.1%

requirement yards_between(dx: Pixels, dy: Pixels) -> Yards
  = sqrt(dx * dx + dy * dy) / 32

example yards_between(96.0, 128.0) = 5.0
```

It is an amount, or a share of the right answer written as so many per
cent. A term states one or the other, not both.

Two numbers are compared for closeness with the same word:

```
a within 0.01 of b
a within 0.1% of b
```

This file says what that comparison gives, when an answer matches the
right one, and when an example passes. Everything from the source text
on is the tool's real code.

## What within means

`a within AMOUNT of b` holds when a and b are no further apart than the
amount. `a within SHARE% of b` holds when they are no further apart than
that many hundredths of the size of b, the number on the right.

- The amount is a number written out, above zero, and means what a
  written number means anywhere: an Integer when it has no point, and
  otherwise the Real nearest to it.
- Nothing else is rounded. The two numbers are taken as exactly what
  they are, their difference and the share are worked out in full, and
  the comparison is exact. So the check has one answer, whatever the
  order it is worked out in, and it cannot be too large to work out.
- A difference equal to the amount is within it.
- A share is of the size of b, so it does not matter whether b is below
  zero. When b is zero nothing but zero is within any share of it.
- Either side may be any number: an Integer, a Real, or a sized type.
  The answer is a bool.
- It binds as the other comparisons do, so each side may be a sum or a
  product without parentheses.

An amount is written here as a count, or as a count and so many
thousandths: `Fraction(0, 10)` is 0.010.

```spec
term Positive:    int, 1..300
term Small:       int, 0..300
term Thousandths: int, 1..999
term Parts:       int, 0..999

term Written: Count(Positive) | Fraction(Small, Thousandths)

term Stated: Within(Written) | Share(Written)

define three_digits(k: Parts) -> text
  = if k < 10 then "00" ++ to_text(k) else if k < 100 then "0" ++ to_text(k) else to_text(k)

define written_text(w: Written) -> text
  = match w
      | Count(n)       -> to_text(n)
      | Fraction(n, k) -> to_text(n) ++ "." ++ three_digits(k)

define stated_text(s: Stated) -> text
  = match s
      | Within(w) -> "within " ++ written_text(w)
      | Share(w)  -> "within " ++ written_text(w) ++ "%"
```

A number taken as exactly what it is, is one Integer over another. A
Real is an Integer over a power of two, found by doubling it until
nothing is left after the point.

```spec
term Exact: Over(top: big, bottom: big)

define exact_of(d: f64) -> Exact
  where abs(d) < to_f64(4611686018427387904)
  = if to_f64(trunc(d)) == d then Over(to_big(trunc(d)), to_big(1))
    else let twice = exact_of(d * to_f64(2)) in
         Over(twice.top, twice.bottom * to_big(2))

-- The Real nearest to a count and so many thousandths: both numbers
-- are held exactly, so one division gives it.
define thousandths(n: Small, k: Parts) -> f64
  = to_f64(n * 1000 + k) / to_f64(1000)

define written_exact(w: Written) -> Exact
  = match w
      | Count(n)       -> Over(to_big(n), to_big(1))
      | Fraction(n, k) -> exact_of(thousandths(n, k))

define apart(l: Exact, r: Exact) -> Exact
  = Over(abs(l.top * r.bottom - r.top * l.bottom), l.bottom * r.bottom)

define at_most(x: Exact, y: Exact) -> bool
  = x.top * y.bottom <= y.top * x.bottom

define near(l: Exact, s: Stated, r: Exact) -> bool
  = match s
      | Within(w) -> at_most(apart(l, r), written_exact(w))
      | Share(w)  -> at_most(Over(apart(l, r).top * to_big(100), apart(l, r).bottom),
                             Over(written_exact(w).top * abs(r.top), written_exact(w).bottom * r.bottom))
```

## The comparison in a spec

Every spec here is one requirement, with the two sides and the amount
left open:

```
requirement f(a: real, b: real, n: integer) -> bool
  = LEFT within AMOUNT of RIGHT
```

```spec
term Side: A | B | N

define side_text(s: Side) -> text
  = match s
      | A -> "a"
      | B -> "b"
      | N -> "n"

requirement within_source(left: Side, amount: Stated, right: Side) -> text
  = "requirement f(a: real, b: real, n: integer) -> bool\n"
    ++ "  = " ++ side_text(left) ++ " " ++ stated_text(amount) ++ " of " ++ side_text(right) ++ "\n"
```

```spec
example within_source(A, Within(Fraction(0, 10)), B)
  = "requirement f(a: real, b: real, n: integer) -> bool\n  = a within 0.010 of b\n"

example within_source(N, Share(Fraction(0, 100)), A)
  = "requirement f(a: real, b: real, n: integer) -> bool\n  = n within 0.100% of a\n"

example within_source(B, Within(Count(5)), N)
  = "requirement f(a: real, b: real, n: integer) -> bool\n  = b within 5 of n\n"
```

The tool is given that source and asked for f of two Reals and an
Integer. The answer is always a bool: nothing here is a fault.

```spec
term Reading: f64, -1000.0..1000.0
term Tally:   big, -1000..1000

define side_exact(s: Side, a: Reading, b: Reading, n: Tally) -> Exact
  = match s
      | A -> exact_of(a)
      | B -> exact_of(b)
      | N -> Over(n, to_big(1))

requirement within_outcome(left: Side, amount: Stated, right: Side, a: Reading, b: Reading, n: Tally) -> bool
  = near(side_exact(left, a, b, n), amount, side_exact(right, a, b, n))
```

## Examples: within_outcome

A Real in these tables is written from numbers that 64 bits hold
exactly, or as one such number over another. The Real nearest to 5.01 is
a little below it and the one nearest to 0.01 a little above, so 5.01 is
within 0.01 of 5. A difference equal to the amount is within it, and the
next Real further off is not.

| left | amount | right | a | b | n | result |
|---|---|---|---|---|---|---|
| A | Within(Fraction(0, 10)) | B | to_f64(5.0) | to_f64(5.0) | to_big(0) | true |
| A | Within(Fraction(0, 10)) | B | to_f64(501) / to_f64(100) | to_f64(5.0) | to_big(0) | true |
| A | Within(Fraction(0, 10)) | B | to_f64(499) / to_f64(100) | to_f64(5.0) | to_big(0) | true |
| A | Within(Fraction(0, 10)) | B | to_f64(502) / to_f64(100) | to_f64(5.0) | to_big(0) | false |
| A | Within(Fraction(0, 10)) | B | to_f64(498) / to_f64(100) | to_f64(5.0) | to_big(0) | false |
| A | Within(Fraction(0, 500)) | B | to_f64(1.5) | to_f64(1.0) | to_big(0) | true |
| A | Within(Fraction(0, 500)) | B | to_f64(0.5) | to_f64(1.0) | to_big(0) | true |
| A | Within(Fraction(0, 500)) | B | to_f64(1.5) + to_f64(1) / to_f64(4503599627370496) | to_f64(1.0) | to_big(0) | false |
| A | Within(Fraction(0, 500)) | B | to_f64(1.75) | to_f64(1.0) | to_big(0) | false |
| A | Within(Count(5)) | B | to_f64(-2.5) | to_f64(2.5) | to_big(0) | true |
| A | Within(Count(5)) | B | to_f64(-2.75) | to_f64(2.5) | to_big(0) | false |
| A | Within(Count(1)) | A | to_f64(7.5) | to_f64(0) | to_big(0) | true |

An Integer on either side.

| left | amount | right | a | b | n | result |
|---|---|---|---|---|---|---|
| N | Within(Fraction(0, 500)) | A | to_f64(2.5) | to_f64(0) | to_big(3) | true |
| N | Within(Fraction(0, 500)) | A | to_f64(2.25) | to_f64(0) | to_big(3) | false |
| A | Within(Count(2)) | N | to_f64(-5.0) | to_f64(0) | to_big(-3) | true |
| N | Within(Count(1)) | N | to_f64(0) | to_f64(0) | to_big(1000) | true |

A share is of the number on the right. Ten per cent of 200 is 20, and of
-200 it is 20 as well. Of zero it is nothing.

| left | amount | right | a | b | n | result |
|---|---|---|---|---|---|---|
| A | Share(Count(10)) | B | to_f64(220) | to_f64(200) | to_big(0) | true |
| A | Share(Count(10)) | B | to_f64(180) | to_f64(200) | to_big(0) | true |
| A | Share(Count(10)) | B | to_f64(220.5) | to_f64(200) | to_big(0) | false |
| A | Share(Count(10)) | B | to_f64(-220) | to_f64(-200) | to_big(0) | true |
| A | Share(Count(10)) | B | to_f64(-179.5) | to_f64(-200) | to_big(0) | false |
| A | Share(Count(10)) | B | to_f64(200) | to_f64(220) | to_big(0) | true |
| A | Share(Count(10)) | B | to_f64(200) | to_f64(223) | to_big(0) | false |
| A | Share(Count(10)) | B | to_f64(0) | to_f64(0) | to_big(0) | true |
| A | Share(Count(10)) | B | to_f64(1) / to_f64(1024) | to_f64(0) | to_big(0) | false |
| A | Share(Count(300)) | B | to_f64(0) | to_f64(1) | to_big(0) | true |
| A | Share(Fraction(0, 500)) | B | to_f64(201) | to_f64(200) | to_big(0) | true |
| A | Share(Fraction(0, 500)) | B | to_f64(201.5) | to_f64(200) | to_big(0) | false |
| A | Share(Count(50)) | N | to_f64(3) | to_f64(0) | to_big(2) | true |
| A | Share(Count(50)) | N | to_f64(3.5) | to_f64(0) | to_big(2) | false |

Closeness by an amount is the same either way round, and a number is
within any amount of itself. Closeness by a share is not the same either
way round, as 200 and 220 above show.

```spec
property for all amount: Written, a: Reading, b: Reading:
  within_outcome(A, Within(amount), B, a, b, to_big(0)) == within_outcome(B, Within(amount), A, a, b, to_big(0))

property for all amount: Stated, s: Side, a: Reading, b: Reading, n: Tally:
  within_outcome(s, amount, s, a, b, n)
```

## Whether an answer matches

`shall match` compares the answer the spec gives with the answer an
implementation gave, and an example compares the answer the spec gives
with the one written in it. Both go by the type of the answer:

- An Integer type, plain or sized: the same number.
- A sized type for a Real: the same bits. The two zeros differ.
- A plain Real: within the tolerance of its term, with the right answer
  on the right. A Real whose term states no tolerance cannot be matched.
- A Number: when the right answer is an Integer, the same number. When
  it is a Real, within the tolerance of its term, and it cannot be
  matched when the term states none.
- A list or a case: each number inside by its own term. An answer that
  holds a Real with no tolerance anywhere cannot be matched.

For a plain type the answer given is taken as the number it is, however
it arrived. So 3.0 matches the Integer 3, since many languages cannot
send the one without it looking like the other, and 5 is within any
tolerance of the Real 5.0. For a sized type for a Real only the bits
will do.

A spec here has a term for each number in the answer, and one
requirement that gives back what it is handed:

```
term First: real, within 0.01

requirement f(x: First) -> First
  = x
```

```spec
term Tolerance: Unstated | Tolerated(Stated)

term How:
  | AsInteger
  | AsSingle
  | AsDouble
  | AsReal(Tolerance)
  | AsNumber(Tolerance)

term Shape: One(How) | Many(How) | Two(How, How)

define tolerance_text(t: Tolerance) -> text
  = match t
      | Unstated     -> ""
      | Tolerated(s) -> ", " ++ stated_text(s)

define how_text(h: How) -> text
  = match h
      | AsInteger   -> "integer"
      | AsSingle    -> "f32"
      | AsDouble    -> "f64"
      | AsReal(t)   -> "real" ++ tolerance_text(t)
      | AsNumber(t) -> "number" ++ tolerance_text(t)

requirement tolerance_source(shape: Shape) -> text
  = match shape
      | One(h)    -> "term First: " ++ how_text(h) ++ "\n"
                     ++ "requirement f(x: First) -> First\n  = x\n"
      | Many(h)   -> "term First: " ++ how_text(h) ++ "\n"
                     ++ "requirement f(x: list of First) -> list of First\n  = x\n"
      | Two(h, k) -> "term First: " ++ how_text(h) ++ "\n"
                     ++ "term Second: " ++ how_text(k) ++ "\n"
                     ++ "term Both: Pair(First, Second)\n"
                     ++ "requirement f(x: Both) -> Both\n  = x\n"
```

```spec
example tolerance_source(One(AsReal(Tolerated(Within(Fraction(0, 10))))))
  = "term First: real, within 0.010\nrequirement f(x: First) -> First\n  = x\n"

example tolerance_source(Many(AsNumber(Tolerated(Share(Count(5))))))
  = "term First: number, within 5%\nrequirement f(x: list of First) -> list of First\n  = x\n"

example tolerance_source(Two(AsReal(Unstated), AsSingle))
  = "term First: real\nterm Second: f32\nterm Both: Pair(First, Second)\nrequirement f(x: Both) -> Both\n  = x\n"
```

The tool is given that source and two values: the right answer and the
answer given. It is asked the one question `shall match` asks of every
reply and an example asks of its two sides: by the result type of f, do
these match? The tool must offer that comparison as one piece of code,
used by both, for the self-check to call.

A number in an answer is an Integer or a Real, and an answer is one
number, a list of up to three, or a pair. There are four verdicts:

- `Misfit`: the right answer is not a value of the result type, so this
  is no question. A Real of 32 bits must be one that 32 bits hold.
- `Unmatchable`: the right answer holds a Real whose term states no
  tolerance.
- `Same` and `Different`.

```spec
term Num: Whole(Tally) | Part(Reading)

term Nums: list of Num, 0..3 items

term Answer: Single(Num) | Several(Nums) | Couple(Num, Num)

term Verdict: Misfit | Unmatchable | Different | Same

define fits(h: How, v: Num) -> bool
  = match v
      | Whole(_) -> h == AsInteger or (match h
                                         | AsNumber(_) -> true
                                         | else        -> false)
      | Part(d)  -> if h == AsInteger then false
                    else if h == AsSingle then to_f64(to_f32(d)) == d
                    else true

define untolerated(h: How, v: Num) -> bool
  = match v
      | Whole(_) -> h == AsReal(Unstated)
      | Part(_)  -> h == AsReal(Unstated) or h == AsNumber(Unstated)

define exact(v: Num) -> Exact
  = match v
      | Whole(n) -> Over(n, to_big(1))
      | Part(d)  -> exact_of(d)

define same_number(e: Num, g: Num) -> bool
  = at_most(exact(e), exact(g)) and at_most(exact(g), exact(e))

-- The same bits: equal, and when both are zero, the same zero.
define same_bits(e: Num, g: Num) -> bool
  = match e
      | Whole(_) -> false
      | Part(x)  -> (match g
                       | Whole(_) -> false
                       | Part(y)  -> x == y and bits_of(to_f32(x)) / 2147483648 == bits_of(to_f32(y)) / 2147483648)

define tolerated(t: Tolerance, e: Num, g: Num) -> bool
  = match t
      | Unstated     -> false
      | Tolerated(s) -> near(exact(g), s, exact(e))

define agrees(h: How, e: Num, g: Num) -> bool
  = match h
      | AsInteger   -> same_number(e, g)
      | AsSingle    -> same_bits(e, g)
      | AsDouble    -> same_bits(e, g)
      | AsReal(t)   -> tolerated(t, e, g)
      | AsNumber(t) -> (match e
                          | Whole(_) -> same_number(e, g)
                          | Part(_)  -> tolerated(t, e, g))

-- What can be said of the right answer alone.
define standing(h: How, e: Num) -> Verdict
  = if not fits(h, e) then Misfit
    else if untolerated(h, e) then Unmatchable
    else Same

define worse(x: Verdict, y: Verdict) -> Verdict
  = if x == Misfit or y == Misfit then Misfit
    else if x == Unmatchable or y == Unmatchable then Unmatchable
    else if x == Different or y == Different then Different
    else Same

define judged(h: How, e: Num, g: Num) -> Verdict
  = if standing(h, e) != Same then standing(h, e)
    else if agrees(h, e, g) then Same
    else Different

define all_standing(h: How, es: Nums) -> Verdict
  = if len(es) == 0 then Same
    else worse(standing(h, at(es, 0)), all_standing(h, slice(es, 1, len(es))))

define all_judged(h: How, es: Nums, gs: Nums) -> Verdict
  where len(es) == len(gs)
  = if len(es) == 0 then Same
    else worse(judged(h, at(es, 0), at(gs, 0)), all_judged(h, slice(es, 1, len(es)), slice(gs, 1, len(gs))))

requirement tolerance_verdict(shape: Shape, right: Answer, given: Answer) -> Verdict
  = match shape
      | One(h)    -> (let Single(e) = right else Misfit in
                      let Single(g) = given else worse(standing(h, e), Different) in
                      judged(h, e, g))
      | Many(h)   -> (let Several(es) = right else Misfit in
                      let Several(gs) = given else worse(all_standing(h, es), Different) in
                      if len(es) != len(gs) then worse(all_standing(h, es), Different)
                      else all_judged(h, es, gs))
      | Two(h, k) -> (let Couple(e, f) = right else Misfit in
                      let Couple(g, i) = given else worse(worse(standing(h, e), standing(k, f)), Different) in
                      worse(judged(h, e, g), judged(k, f, i)))
```

## Examples: tolerance_verdict

A plain Real with a tolerance, by an amount and by a share.

| shape | right | given | result |
|---|---|---|---|
| One(AsReal(Tolerated(Within(Fraction(0, 10))))) | Single(Part(to_f64(5.0))) | Single(Part(to_f64(5.0))) | Same |
| One(AsReal(Tolerated(Within(Fraction(0, 10))))) | Single(Part(to_f64(5.0))) | Single(Part(to_f64(501) / to_f64(100))) | Same |
| One(AsReal(Tolerated(Within(Fraction(0, 10))))) | Single(Part(to_f64(5.0))) | Single(Part(to_f64(502) / to_f64(100))) | Different |
| One(AsReal(Tolerated(Within(Fraction(0, 10))))) | Single(Part(to_f64(5.0))) | Single(Whole(to_big(5))) | Same |
| One(AsReal(Tolerated(Within(Fraction(0, 10))))) | Single(Part(to_f64(5.0))) | Single(Whole(to_big(6))) | Different |
| One(AsReal(Tolerated(Share(Count(10))))) | Single(Part(to_f64(200))) | Single(Part(to_f64(220))) | Same |
| One(AsReal(Tolerated(Share(Count(10))))) | Single(Part(to_f64(220))) | Single(Part(to_f64(200))) | Same |
| One(AsReal(Tolerated(Share(Count(10))))) | Single(Part(to_f64(200))) | Single(Part(to_f64(221))) | Different |
| One(AsReal(Tolerated(Share(Count(10))))) | Single(Part(to_f64(0))) | Single(Part(to_f64(0))) | Same |
| One(AsReal(Tolerated(Share(Count(10))))) | Single(Part(to_f64(0))) | Single(Part(to_f64(1) / to_f64(1024))) | Different |
| One(AsReal(Tolerated(Within(Count(1))))) | Single(Part(to_f64(0))) | Single(Part(-to_f64(0))) | Same |

The share is of the right answer. With 220 the right answer, ten per
cent is 22, and 200 is within it. With 200 the right answer it is 20,
and 221 is not.

A Real with no tolerance cannot be matched, even by itself.

| shape | right | given | result |
|---|---|---|---|
| One(AsReal(Unstated)) | Single(Part(to_f64(5.0))) | Single(Part(to_f64(5.0))) | Unmatchable |
| One(AsReal(Unstated)) | Single(Part(to_f64(5.0))) | Single(Part(to_f64(6.0))) | Unmatchable |
| One(AsReal(Unstated)) | Single(Part(to_f64(5.0))) | Several([]) | Unmatchable |

A sized type is matched by its bits, and an Integer by its number.

| shape | right | given | result |
|---|---|---|---|
| One(AsSingle) | Single(Part(to_f64(1.5))) | Single(Part(to_f64(1.5))) | Same |
| One(AsSingle) | Single(Part(to_f64(1.5))) | Single(Part(to_f64(1.5) + to_f64(1) / to_f64(4503599627370496))) | Different |
| One(AsSingle) | Single(Part(to_f64(0))) | Single(Part(-to_f64(0))) | Different |
| One(AsSingle) | Single(Part(to_f64(2.0))) | Single(Whole(to_big(2))) | Different |
| One(AsSingle) | Single(Part(to_f64(1) / to_f64(10))) | Single(Part(to_f64(1) / to_f64(10))) | Misfit |
| One(AsDouble) | Single(Part(to_f64(1) / to_f64(10))) | Single(Part(to_f64(1) / to_f64(10))) | Same |
| One(AsDouble) | Single(Part(to_f64(1) / to_f64(10))) | Single(Part(to_f64(0.1))) | Different |
| One(AsDouble) | Single(Part(to_f64(0))) | Single(Part(-to_f64(0))) | Different |
| One(AsDouble) | Single(Whole(to_big(2))) | Single(Whole(to_big(2))) | Misfit |
| One(AsInteger) | Single(Whole(to_big(3))) | Single(Whole(to_big(3))) | Same |
| One(AsInteger) | Single(Whole(to_big(3))) | Single(Whole(to_big(4))) | Different |
| One(AsInteger) | Single(Whole(to_big(3))) | Single(Part(to_f64(3.0))) | Same |
| One(AsInteger) | Single(Whole(to_big(3))) | Single(Part(to_f64(3.5))) | Different |
| One(AsInteger) | Single(Part(to_f64(3.0))) | Single(Whole(to_big(3))) | Misfit |

A Number goes by what the right answer turns out to be.

| shape | right | given | result |
|---|---|---|---|
| One(AsNumber(Tolerated(Within(Fraction(0, 500))))) | Single(Whole(to_big(3))) | Single(Whole(to_big(3))) | Same |
| One(AsNumber(Tolerated(Within(Fraction(0, 500))))) | Single(Whole(to_big(3))) | Single(Part(to_f64(3.0))) | Same |
| One(AsNumber(Tolerated(Within(Fraction(0, 500))))) | Single(Whole(to_big(3))) | Single(Part(to_f64(3.25))) | Different |
| One(AsNumber(Tolerated(Within(Fraction(0, 500))))) | Single(Part(to_f64(3.5))) | Single(Part(to_f64(3.25))) | Same |
| One(AsNumber(Tolerated(Within(Fraction(0, 500))))) | Single(Part(to_f64(3.5))) | Single(Whole(to_big(4))) | Same |
| One(AsNumber(Tolerated(Within(Fraction(0, 500))))) | Single(Part(to_f64(3.5))) | Single(Whole(to_big(5))) | Different |
| One(AsNumber(Unstated)) | Single(Whole(to_big(3))) | Single(Whole(to_big(3))) | Same |
| One(AsNumber(Unstated)) | Single(Whole(to_big(3))) | Single(Part(to_f64(3.0))) | Same |
| One(AsNumber(Unstated)) | Single(Part(to_f64(3.5))) | Single(Part(to_f64(3.5))) | Unmatchable |

Inside a list or a pair, each number goes by its own term.

| shape | right | given | result |
|---|---|---|---|
| Many(AsReal(Tolerated(Within(Fraction(0, 500))))) | Several([Part(to_f64(1.0)), Part(to_f64(2.0))]) | Several([Part(to_f64(1.5)), Part(to_f64(1.5))]) | Same |
| Many(AsReal(Tolerated(Within(Fraction(0, 500))))) | Several([Part(to_f64(1.0)), Part(to_f64(2.0))]) | Several([Part(to_f64(1.5)), Part(to_f64(2.75))]) | Different |
| Many(AsReal(Tolerated(Within(Fraction(0, 500))))) | Several([Part(to_f64(1.0)), Part(to_f64(2.0))]) | Several([Part(to_f64(1.0))]) | Different |
| Many(AsReal(Tolerated(Within(Fraction(0, 500))))) | Several([]) | Several([]) | Same |
| Many(AsReal(Tolerated(Within(Fraction(0, 500))))) | Several([Part(to_f64(1.0))]) | Single(Part(to_f64(1.0))) | Different |
| Many(AsReal(Unstated)) | Several([Part(to_f64(1.0))]) | Several([Part(to_f64(1.0))]) | Unmatchable |
| Many(AsReal(Unstated)) | Several([]) | Several([]) | Same |
| Many(AsInteger) | Several([Whole(to_big(1)), Part(to_f64(2.0))]) | Several([]) | Misfit |
| Two(AsReal(Tolerated(Within(Count(1)))), AsInteger) | Couple(Part(to_f64(10)), Whole(to_big(7))) | Couple(Part(to_f64(10.5)), Whole(to_big(7))) | Same |
| Two(AsReal(Tolerated(Within(Count(1)))), AsInteger) | Couple(Part(to_f64(10)), Whole(to_big(7))) | Couple(Part(to_f64(10.5)), Whole(to_big(8))) | Different |
| Two(AsReal(Tolerated(Within(Count(1)))), AsReal(Tolerated(Within(Count(5))))) | Couple(Part(to_f64(10)), Part(to_f64(10))) | Couple(Part(to_f64(12)), Part(to_f64(12))) | Different |
| Two(AsReal(Tolerated(Within(Count(1)))), AsReal(Tolerated(Within(Count(5))))) | Couple(Part(to_f64(10)), Part(to_f64(10))) | Couple(Part(to_f64(11)), Part(to_f64(15))) | Same |
| Two(AsReal(Tolerated(Within(Count(1)))), AsReal(Unstated)) | Couple(Part(to_f64(10)), Part(to_f64(10))) | Couple(Part(to_f64(10)), Part(to_f64(10))) | Unmatchable |
| Two(AsSingle, AsDouble) | Couple(Part(to_f64(1.5)), Part(to_f64(1) / to_f64(10))) | Couple(Part(to_f64(1.5)), Part(to_f64(1) / to_f64(10))) | Same |

An answer always matches itself, unless it cannot be matched at all.

```spec
property for all shape: Shape, right: Answer:
  tolerance_verdict(shape, right, right) != Different
```

## An example passes within the tolerance

An example passes when the answer the spec gives is within the tolerance
of the answer written in it. Nothing more is written. The share, when
the tolerance is one, is of the answer written in the example.

Every spec here is one term, one requirement and one example:

```
term Close: real, within AMOUNT

requirement third(x: real) -> Close
  = x / 3

example third(ARGUMENT) = EXPECTED
```

The argument and the expected answer are numbers written out: a count,
or a count and so many thousandths.

```spec
term Shown: Plain(Small) | Point(Small, Parts)

define shown_text(s: Shown) -> text
  = match s
      | Plain(n)    -> to_text(n)
      | Point(n, k) -> to_text(n) ++ "." ++ three_digits(k)

define shown_real(s: Shown) -> f64
  = match s
      | Plain(n)    -> to_f64(n)
      | Point(n, k) -> thousandths(n, k)

requirement tolerance_example_source(tolerance: Tolerance, argument: Shown, expected: Shown) -> text
  = "term Close: real" ++ tolerance_text(tolerance) ++ "\n"
    ++ "\n"
    ++ "requirement third(x: real) -> Close\n"
    ++ "  = x / 3\n"
    ++ "\n"
    ++ "example third(" ++ shown_text(argument) ++ ") = " ++ shown_text(expected) ++ "\n"
```

```spec
example tolerance_example_source(Tolerated(Within(Fraction(0, 10))), Plain(1), Point(0, 330))
  = "term Close: real, within 0.010\n\nrequirement third(x: real) -> Close\n  = x / 3\n\nexample third(1) = 0.330\n"

example tolerance_example_source(Unstated, Point(1, 500), Point(0, 500))
  = "term Close: real\n\nrequirement third(x: real) -> Close\n  = x / 3\n\nexample third(1.500) = 0.500\n"
```

The tool is given that source and asked whether its example holds, as
`shall hold` asks. Every such spec is one the checker accepts. Without a
tolerance the example does not pass, whatever it says: a Real with no
tolerance cannot be matched, even by the very Real the spec gives.

A count written where a Real is wanted is the Real equal to it, so an
argument of 1 is 1.0 and an expected answer of 2 is 2.0.

```spec
term Held: Fails | Passes

requirement tolerance_example(tolerance: Tolerance, argument: Shown, expected: Shown) -> Held
  = match tolerance
      | Unstated     -> Fails
      | Tolerated(s) -> if near(exact_of(shown_real(argument) / to_f64(3)), s, exact_of(shown_real(expected))) then Passes
                        else Fails
```

## Examples: tolerance_example

A third of 1 is 0.3333 and so on. It is within a hundredth of 0.33 and of
0.34, and not of 0.35.

| tolerance | argument | expected | result |
|---|---|---|---|
| Tolerated(Within(Fraction(0, 10))) | Plain(1) | Point(0, 330) | Passes |
| Tolerated(Within(Fraction(0, 10))) | Plain(1) | Point(0, 340) | Passes |
| Tolerated(Within(Fraction(0, 10))) | Plain(1) | Point(0, 350) | Fails |
| Tolerated(Within(Fraction(0, 10))) | Point(1, 0) | Point(0, 333) | Passes |
| Tolerated(Within(Fraction(0, 1))) | Plain(1) | Point(0, 333) | Passes |
| Tolerated(Within(Fraction(0, 1))) | Plain(1) | Point(0, 335) | Fails |
| Tolerated(Within(Fraction(0, 10))) | Plain(6) | Plain(2) | Passes |
| Tolerated(Within(Fraction(0, 10))) | Plain(6) | Point(2, 0) | Passes |
| Tolerated(Within(Fraction(0, 10))) | Plain(6) | Plain(3) | Fails |
| Tolerated(Share(Count(10))) | Plain(300) | Plain(110) | Passes |
| Tolerated(Share(Count(10))) | Plain(300) | Plain(112) | Fails |
| Tolerated(Share(Count(10))) | Plain(300) | Plain(91) | Passes |
| Tolerated(Share(Count(10))) | Plain(300) | Plain(90) | Fails |
| Tolerated(Share(Count(10))) | Plain(0) | Plain(0) | Passes |
| Tolerated(Share(Count(10))) | Plain(1) | Plain(0) | Fails |
| Unstated | Plain(6) | Plain(2) | Fails |
| Unstated | Plain(0) | Plain(0) | Fails |

With a share of ten per cent, a third of 300 is 100. Against 110 it is
ten away and the share is 11. Against 90 it is ten away and the share is
only 9.

## What the checker accepts

Each `Trial` is a short spec, which `tolerance_trial` spells out, and
`tolerance_accepted` says whether the checker accepts it. The tool is
given those lines as a whole spec and asked only whether it is one.

The rules:

- A tolerance is stated on a term for a Real or for a Number, last,
  after the range when there is one. On a Number it is used when the
  answer turns out to be a Real.
- It is not stated on a term for an Integer, a sized type, or anything
  that is not a number: those are matched exactly, and a tolerance there
  would say nothing.
- It is stated on a term only, not on a parameter or a result.
- The amount is one number written out, above zero. Zero is refused,
  since it asks for exact bits, which a sized type is for. So is an
  amount below zero, a name, and a sum.
- A term states one tolerance.
- In a comparison the same holds for the amount, and each side is a
  number of any type.
- A tolerance does not allow the two signs for equal and not equal on a
  Real. The comparison for closeness is written out, with its own amount.
- A spec is accepted when a Real in a result has no tolerance. It can
  be read, held and used by other requirements. Only matching its answer,
  and passing an example of it, need one.
- The word is taken, and a spec may not use it as a name. The per cent
  sign means nothing anywhere else.

```spec
term Trial:
  | Amount
  | AmountAfterRange
  | PerCent
  | WholeAmount
  | LargePerCent
  | OnNumber
  | InList
  | NoToleranceOnResult
  | CloseReals
  | CloseByShare
  | CloseSized
  | CloseIntegers
  | CloseMixed
  | CloseSums
  | CloseTwice
  | CloseInProperty
  | OnInteger
  | OnNatural
  | OnSized
  | OnSingle
  | OnText
  | OnBool
  | ZeroAmount
  | ZeroReal
  | NegativeAmount
  | NamedAmount
  | SumAmount
  | TwoTolerances
  | BeforeRange
  | OnParameter
  | OnResult
  | CloseToText
  | CloseByZero
  | CloseByNegative
  | CloseByName
  | CloseWithoutOf
  | EqualWithTolerance
  | WordAsName
  | WordAsParameter
  | PerCentAlone

requirement tolerance_trial(trial: Trial) -> text
  = match trial
      | Amount              -> "term T: real, within 0.01\n"
      | AmountAfterRange    -> "term T: real, 0..200, within 0.01\n"
      | PerCent             -> "term T: real, within 0.1%\n"
      | WholeAmount         -> "term T: real, within 5\n"
      | LargePerCent        -> "term T: real, within 150%\n"
      | OnNumber            -> "term T: number, within 0.01\n"
      | InList              -> "term T: real, within 0.01\ndefine h(x: list of T) -> list of T = x\n"
      | NoToleranceOnResult -> "requirement half(x: real) -> real = x / 2\n"
      | CloseReals          -> "define h(a: real, b: real) -> bool = a within 0.01 of b\n"
      | CloseByShare        -> "define h(a: real, b: real) -> bool = a within 0.1% of b\n"
      | CloseSized          -> "define h(a: f32, b: f64) -> bool = a within 0.5 of b\n"
      | CloseIntegers       -> "define h(a: integer, b: u8) -> bool = a within 2 of b\n"
      | CloseMixed          -> "define h(a: real, n: integer) -> bool = a within 0.5 of n\n"
      | CloseSums           -> "define h(a: real, b: real) -> bool = a + 1 within 0.01 of b * 2\n"
      | CloseTwice          -> "define h(a: real, b: real) -> bool = a within 1 of b and b within 5% of a\n"
      | CloseInProperty     -> "term T: real, 0..9, within 0.01\nrequirement half(x: T) -> T = x / 2\nproperty for all x: T: half(x) within 0.01 of x / 2\n"
      | OnInteger           -> "term T: integer, within 1\n"
      | OnNatural           -> "term T: natural, 0..9, within 1\n"
      | OnSized             -> "term T: u8, within 1\n"
      | OnSingle            -> "term T: f32, within 0.01\n"
      | OnText              -> "term T: text, within 1\n"
      | OnBool              -> "term T: bool, within 1\n"
      | ZeroAmount          -> "term T: real, within 0\n"
      | ZeroReal            -> "term T: real, within 0.0%\n"
      | NegativeAmount      -> "term T: real, within -0.01\n"
      | NamedAmount         -> "define e() -> real = 0.01\nterm T: real, within e\n"
      | SumAmount           -> "term T: real, within 1 / 100\n"
      | TwoTolerances       -> "term T: real, within 0.01, within 1%\n"
      | BeforeRange         -> "term T: real, within 0.01, 0..200\n"
      | OnParameter         -> "define h(x: real, within 0.01) -> bool = true\n"
      | OnResult            -> "define h(x: real) -> real, within 0.01 = x\n"
      | CloseToText         -> "define h(a: real, t: text) -> bool = a within 0.01 of t\n"
      | CloseByZero         -> "define h(a: real, b: real) -> bool = a within 0 of b\n"
      | CloseByNegative     -> "define h(a: real, b: real) -> bool = a within -1 of b\n"
      | CloseByName         -> "define h(a: real, b: real, e: real) -> bool = a within e of b\n"
      | CloseWithoutOf      -> "define h(a: real, b: real) -> bool = a within 0.01 b\n"
      | EqualWithTolerance  -> "term T: real, within 0.01\ndefine h(a: T, b: T) -> bool = a == b\n"
      | WordAsName          -> "define within(a: integer) -> integer = a\n"
      | WordAsParameter     -> "define h(within: integer) -> integer = within\n"
      | PerCentAlone        -> "define h() -> real = 5%\n"

requirement tolerance_accepted(trial: Trial) -> bool
  = match trial
      | Amount | AmountAfterRange | PerCent | WholeAmount | LargePerCent -> true
      | OnNumber | InList | NoToleranceOnResult -> true
      | CloseReals | CloseByShare | CloseSized | CloseIntegers | CloseMixed -> true
      | CloseSums | CloseTwice | CloseInProperty -> true
      | else -> false
```

## Examples: tolerance_accepted

| trial | result |
|---|---|
| Amount | true |
| AmountAfterRange | true |
| PerCent | true |
| OnNumber | true |
| NoToleranceOnResult | true |
| CloseReals | true |
| CloseByShare | true |
| CloseIntegers | true |
| CloseSums | true |
| CloseInProperty | true |
| OnInteger | false |
| OnSized | false |
| OnSingle | false |
| OnText | false |
| ZeroAmount | false |
| NegativeAmount | false |
| NamedAmount | false |
| TwoTolerances | false |
| BeforeRange | false |
| OnResult | false |
| CloseToText | false |
| CloseByZero | false |
| CloseByName | false |
| CloseWithoutOf | false |
| EqualWithTolerance | false |
| WordAsName | false |
| PerCentAlone | false |

## Not checked

- That `shall match` and `shall hold` use the comparison asked here,
  and what they print when an answer cannot be matched. They should name
  the term that needs a tolerance, and say so once for a requirement and
  not once for each input. A test should run both on a spec with a Real
  result and no tolerance, and see that neither reports success.
- How an answer is read off the wire. A plain Real arrives as a JSON
  number, and so may an Integer. The verdict above starts from the
  numbers once read.
- Numbers beyond a thousand either side of zero, and amounts with more
  than three digits after the point. The rule does not change with size:
  the difference is never rounded.
- An answer that is an infinity or not a number. No Real is either, so
  a reply holding one is never the same as the right answer.
- A requirement that answers true or false from a comparison. No
  tolerance reaches it, and it still turns exactly at its boundary.
- A term stating both an amount and a share, to match when either
  holds. It is refused until a requirement needs it.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] Is the difference rounded before it is compared? No. Both numbers and the amount are taken exactly, so being within has one answer and never depends on how the check was worked out.
- [x] Is a difference equal to the amount within it? Yes.
- [x] What is the amount written 0.01? The Real nearest to it, as for a written number anywhere else. It is a hair above a hundredth.
- [x] A share of which number? Of the size of the one on the right: the right answer when matching, the answer written in an example, and whatever follows the last word in a comparison.
- [x] What is within a share of zero? Only zero. A quantity that can be zero wants an amount.
- [x] May a tolerance be zero or below? No, the checker refuses it. Exact bits are what a sized type is for.
- [x] May a share be more than a hundred per cent? Yes.
- [x] May the amount be a name or a sum? No, one written number, so that a reader sees how close is close enough.
- [x] May a term for a Number state a tolerance? Yes. It is used when the answer turns out to be a Real, and without it such an answer cannot be matched. An Integer answer is always matched as the same number.
- [x] Does an implementation's 3.0 match the Integer 3? Yes, for a plain type. Many languages send both the same way. For a sized type only the bits match.
- [x] Does the zero below zero match zero? For a plain Real, yes: they are no distance apart. For a sized type, no.
- [x] Is a spec with a Real result and no tolerance refused? No. The checker accepts it, its answer cannot be matched, and an example of it does not pass.
- [x] Does a tolerance on its terms let two Reals be compared as equal? No. The comparison for closeness states its own amount.
- [x] Where is the tolerance written when there is a range? After it.
