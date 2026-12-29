# Whole specs

Some of what Shall does only shows with a spec around it: a term
deciding whether an input is refused, one requirement calling another, a
term with cases being taken apart. This file gives a whole small spec
and a question to put to it, and says what the answer is. Everything
from the source text to the answer is the tool's real code: the
tokenizer, the parser, the checker and the evaluator.

Every requirement here is written in Shall.

## A spec as a tree

Every spec here has the same outline, with a few parts left open:

```
term Size: i64, LOW..HIGH
term Fuel: i64, 0..3
term Word: text, 0..2 chars of "LETTERS"
term Words: list of Word, 0..2 items
term Shape: Dot | Box(Size) | Pair(Shape, Shape)

define g(n: i64, s: Shape, w: Words, fuel: Fuel) -> Size
  = let k = n in let l = s in let r = s in G_BODY

requirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> i64
  = let k = n in let l = s in let r = s in F_BODY
```

A `Program` fills in the range of Size, the letters a Word may use, a
flaw, and the two bodies. The names k, l and r start out as n, s and s,
so that a body may use them anywhere; a `match` gives them new meanings
inside its branches.

Every number in the spec is an `i64`, an Integer held in 64 bits, so
that a number too large for 64 bits is a fault. A written number and a
length are plain Integers of any size, so each is handed to `i64` where
it is written.

```spec
term Small:   i64, 0..9
term Fuel:    i64, 0..3
term Low:     i64, 0..1
term High:    i64, 7..9
term Letters: text, 1..2 chars of "ab"

term IntExpr:
  | Lit(Small)
  | N
  | K
  | FuelLeft
  | Plus(IntExpr, IntExpr)
  | Minus(IntExpr, IntExpr)
  | Times(IntExpr, IntExpr)
  | Pick(BoolExpr, IntExpr, IntExpr)
  | CallG(IntExpr, ShapeExpr)
  | WordLen(IntExpr)
  | Match(ShapeExpr, IntExpr, IntExpr, IntExpr)
  | MatchElse(ShapeExpr, IntExpr, IntExpr)

term ShapeExpr:
  | S
  | L
  | R
  | MakeDot
  | MakeBox(IntExpr)
  | MakePair(ShapeExpr, ShapeExpr)

term BoolExpr:
  | Less(IntExpr, IntExpr)
  | Same(ShapeExpr, ShapeExpr)
  | HasFuel
  | Both(BoolExpr, BoolExpr)

term Program: Spec(low: Low, high: High, letters: Letters, flaw: Small, f_body: IntExpr, g_body: IntExpr)
```

The two bodies of a `Program` are those of f and then of g. The number
before them is the flaw. At 4, f's body has an unknown name added to it;
at 6, it has a `match` added that leaves cases out; any other number
leaves the spec sound. Each kind of
expression stands for a fixed piece of source, which `source` spells
out. Sub-expressions are always in parentheses, since how operators bind
is the business of the expressions file. A call to g always passes on
the words unchanged and one less fuel.

```spec
define int_text(e: IntExpr) -> text
  = match e
      | Lit(v)      -> "i64(" ++ text(v) ++ ")"
      | N           -> "n"
      | K           -> "k"
      | FuelLeft    -> "fuel"
      | Plus(a, b)  -> "(" ++ int_text(a) ++ " + " ++ int_text(b) ++ ")"
      | Minus(a, b) -> "(" ++ int_text(a) ++ " - " ++ int_text(b) ++ ")"
      | Times(a, b) -> "(" ++ int_text(a) ++ " * " ++ int_text(b) ++ ")"
      | Pick(c, a, b)
          -> "(if " ++ bool_text(c) ++ " then " ++ int_text(a) ++ " else " ++ int_text(b) ++ ")"
      | CallG(a, s) -> "g(" ++ int_text(a) ++ ", " ++ shape_text(s) ++ ", w, fuel - 1)"
      | WordLen(a)  -> "i64(len(at(w, " ++ int_text(a) ++ ")))"
      | Match(s, dot, box, pair)
          -> "(match " ++ shape_text(s) ++ " | Dot -> " ++ int_text(dot)
             ++ " | Box(k) -> " ++ int_text(box)
             ++ " | Pair(l, r) -> " ++ int_text(pair) ++ ")"
      | MatchElse(s, box, other)
          -> "(match " ++ shape_text(s) ++ " | Box(k) -> " ++ int_text(box)
             ++ " | else -> " ++ int_text(other) ++ ")"

define shape_text(e: ShapeExpr) -> text
  = match e
      | S              -> "s"
      | L              -> "l"
      | R              -> "r"
      | MakeDot        -> "Dot"
      | MakeBox(a)     -> "Box(" ++ int_text(a) ++ ")"
      | MakePair(a, b) -> "Pair(" ++ shape_text(a) ++ ", " ++ shape_text(b) ++ ")"

define bool_text(e: BoolExpr) -> text
  = match e
      | Less(a, b) -> "(" ++ int_text(a) ++ " < " ++ int_text(b) ++ ")"
      | Same(a, b) -> "(" ++ shape_text(a) ++ " == " ++ shape_text(b) ++ ")"
      | HasFuel    -> "(fuel > 0)"
      | Both(a, b) -> "(" ++ bool_text(a) ++ " and " ++ bool_text(b) ++ ")"

define flawed(flaw: Small, body: text) -> text
  = if flaw == 4 then "(" ++ body ++ " + q)"
    else if flaw == 6 then "(" ++ body ++ " + (match s | Dot -> i64(0)))"
    else body

define named(body: text) -> text
  = "  = let k = n in let l = s in let r = s in " ++ body ++ "\n"

requirement source(program: Program) -> text
  = match program
      | Spec(low, high, letters, flaw, f_body, g_body)
          -> "term Size: i64, " ++ text(low) ++ ".." ++ text(high) ++ "\n"
             ++ "term Fuel: i64, 0..3\n"
             ++ "term Word: text, 0..2 chars of \"" ++ letters ++ "\"\n"
             ++ "term Words: list of Word, 0..2 items\n"
             ++ "term Shape: Dot | Box(Size) | Pair(Shape, Shape)\n"
             ++ "\n"
             ++ "define g(n: i64, s: Shape, w: Words, fuel: Fuel) -> Size\n"
             ++ named(int_text(g_body))
             ++ "\n"
             ++ "requirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> i64\n"
             ++ named(flawed(flaw, int_text(f_body)))
```

```spec
example source(Spec(1, 8, "ab", 5, Plus(N, Lit(2)), K))
  = "term Size: i64, 1..8\nterm Fuel: i64, 0..3\nterm Word: text, 0..2 chars of \"ab\"\nterm Words: list of Word, 0..2 items\nterm Shape: Dot | Box(Size) | Pair(Shape, Shape)\n\ndefine g(n: i64, s: Shape, w: Words, fuel: Fuel) -> Size\n  = let k = n in let l = s in let r = s in k\n\nrequirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> i64\n  = let k = n in let l = s in let r = s in (n + i64(2))\n"

example source(Spec(0, 9, "a", 4, N, N))
  = "term Size: i64, 0..9\nterm Fuel: i64, 0..3\nterm Word: text, 0..2 chars of \"a\"\nterm Words: list of Word, 0..2 items\nterm Shape: Dot | Box(Size) | Pair(Shape, Shape)\n\ndefine g(n: i64, s: Shape, w: Words, fuel: Fuel) -> Size\n  = let k = n in let l = s in let r = s in n\n\nrequirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> i64\n  = let k = n in let l = s in let r = s in (n + q)\n"
```

## The answer to a question

A question is f asked with four arguments. The arguments are drawn from
terms a little wider than f's own, so that some of them have to be
refused.

```spec
term Sample:  text, 0..2 chars of "ab"
term Samples: list of Sample, 0..3 items

term ShapeValue: VDot | VBox(Small) | VPair(ShapeValue, ShapeValue)

term Outcome: Refused | Rejected | Fault | Gives(i64)
```

The answer is the first of these that applies.

**Refused: the spec is not one.** That is so when the flaw is 4 or 6: a
name that means nothing, or a `match` with neither a branch for every
case nor an else.

```spec
define refused(program: Program) -> bool
  = program.flaw == 4 or program.flaw == 6
```

**Rejected: an argument does not satisfy its term.** Implementations
must refuse the same arguments:

- n is rejected outside the range of Size.
- s is rejected if any box in it, however deep, has a size outside that
  range.
- w is rejected if it has more than two words, or a word longer than two
  characters, or a word with a letter that is not one of the letters
  allowed.

The fuel a question starts with is always between 0 and 3, as f needs.

A shape that is given holds only small boxes. A shape built while the
answer is worked out may hold a box of any size, so a `Shape` is a term
of its own, and `given_shape` is the shape that was given as one.

```spec
term Shape: Dot | Box(i64) | Pair(Shape, Shape)

define given_shape(s: ShapeValue) -> Shape
  = match s
      | VDot        -> Dot
      | VBox(size)  -> Box(size)
      | VPair(a, b) -> Pair(given_shape(a), given_shape(b))

define size_fits(program: Program, size: i64) -> bool
  = program.low <= size and size <= program.high

define shape_fits(program: Program, shape: Shape) -> bool
  = match shape
      | Dot        -> true
      | Box(size)  -> size_fits(program, size)
      | Pair(a, b) -> shape_fits(program, a) and shape_fits(program, b)

-- Whether every character of a word is one of the letters.
define spelled(letters: Letters, word: text) -> bool
  = word == ""
    or (contains(letters, slice(word, 0, 1))
        and spelled(letters, slice(word, 1, len(word))))

-- Whether every word from a place on is short enough and spelled with the letters.
define words_spelled(letters: Letters, w: Samples, place: i64) -> bool
  where 0 <= place and place <= len(w)
  = place == len(w)
    or (len(at(w, place)) <= 2
        and spelled(letters, at(w, place))
        and words_spelled(letters, w, place + 1))

define words_fit(program: Program, w: Samples) -> bool
  = len(w) <= 2 and words_spelled(program.letters, w, 0)

define accepted(program: Program, n: i64, s: Shape, w: Samples) -> bool
  = size_fits(program, n) and shape_fits(program, s) and words_fit(program, w)
```

**Fault: the spec goes wrong on this input.** That is so when working
out the answer:

- calls g with a shape holding a box whose size is outside the range of
  Size, or with fuel below 0;
- gets an answer from g that is outside the range of Size;
- asks for a word that is not there;
- or reaches a number too large for a 64-bit signed integer.

Nothing is checked where a shape is built, only where it is handed to g.
In a branch for Box, k is the box's size. In a branch for Pair, l and r
are its two shapes. Outside those branches they keep the meaning they
had.

An `if` works out only the branch it takes, `and` works out its right
side only when its left is true, and a `match` works out only the branch
for the case it finds, so a fault in a part that is not worked out does
not count.

### Going wrong

A fault cannot be caught once it has happened. So each part of a body
is worked out to a result that either holds a value or says that the
part went wrong, and whatever needs a part that went wrong goes wrong
too. There is one such result for each kind of value.

```spec
term NumberResult: Number(i64) | NoNumber
term ShapeResult:  Shaped(Shape) | NoShape
term TruthResult:  Truth(bool) | NoTruth
```

### Numbers that are too large

Nothing keeps the numbers of a body small. A literal is at most 9, but
twenty nines multiplied together are already past the largest 64-bit
integer, and a box may be built with any number and its size read back
as k. So `plus`, `minus` and `times` are exact for any two 64-bit
integers. Each asks whether its answer fits before working it out, and
the question itself never leaves the range.

```spec
define most() -> i64 = 9223372036854775807

define least() -> i64 = 0 - most() - 1
```

Adding b moves a up when b is 0 or more, so a + b fits when a is no
more than b below the largest. Otherwise it moves a down, and a must be
no less than b above the smallest. Taking b away is the same with the
two directions exchanged.

```spec
define plus(a: i64, b: i64) -> NumberResult
  = if (if b >= 0 then a <= most() - b else a >= least() - b)
    then Number(a + b)
    else NoNumber

define minus(a: i64, b: i64) -> NumberResult
  = if (if b >= 0 then a >= least() + b else a <= most() + b)
    then Number(a - b)
    else NoNumber
```

A product with a 0 in it is 0. Otherwise the signs of a and b say which
end of the range a * b could pass: the largest when the signs are the
same, the smallest when they differ. It fits when one of the two is no
further from 0 than that end divided by the other. Division with `quot` rounds
toward zero, which gives the last Integer that is not past the
exact quotient, so the rounding loses nothing. The smallest integer is
never divided by -1, the one division that does not fit.

```spec
define times(a: i64, b: i64) -> NumberResult
  = if a == 0 or b == 0 then Number(0)
    else if product_fits(a, b) then Number(a * b)
    else NoNumber

define product_fits(a: i64, b: i64) -> bool
  where a != 0 and b != 0
  = if a > 0 and b > 0 then a <= most() quot b
    else if a > 0 and b < 0 then b >= least() quot a
    else if a < 0 and b > 0 then a >= least() quot b
    else a >= most() quot b
```

Two numbers within a half of the range always have a sum and a
difference, and two within its square root always have a product.

```spec
term Half: i64, -4611686018427387904..4611686018427387903
term Root: i64, -3037000499..3037000499

property for all a: Half, b: Half: plus(a, b) == Number(a + b)
property for all a: Half, b: Half: minus(a, b) == Number(a - b)
property for all a: Root, b: Root: times(a, b) == Number(a * b)

example plus(most(), 0) = Number(most())
example plus(most(), 1) = NoNumber
example plus(least(), -1) = NoNumber
example plus(least(), most()) = Number(-1)
example minus(least(), 0) = Number(least())
example minus(least(), 1) = NoNumber
example minus(0, least()) = NoNumber
example minus(-1, least()) = Number(most())
example times(3037000499, 3037000499) = Number(9223372030926249001)
example times(3037000500, 3037000500) = NoNumber
example times(-3037000500, -3037000500) = NoNumber
example times(4294967296, -2147483648) = Number(least())
example times(-2147483648, 4294967296) = Number(least())
example times(4294967296, 2147483648) = NoNumber
example times(-4294967296, -2147483648) = NoNumber
example times(least(), -1) = NoNumber
example times(-1, least()) = NoNumber
example times(most(), 1) = Number(most())
example times(most(), -1) = Number(least() + 1)
example times(least(), 1) = Number(least())
example times(least(), 0) = Number(0)
```

### What the names mean

A body is worked out with a meaning for each of its names. The first
four are the arguments of the call it is the body of, and k, l and r
start out as n, s and s.

```spec
term Names: Meanings(n: i64, s: Shape, w: Samples, fuel: Fuel, k: i64, l: Shape, r: Shape)

define at_start(n: i64, s: Shape, w: Samples, fuel: Fuel) -> Names
  = Meanings(n, s, w, fuel, n, s, s)
```

### Working out a body

`number_of` is the value of a part that is a number, `shape_of` of one
that is a shape and `truth_of` of one that is true or false. A part with
parts inside works them out from the left and stops at the first that
went wrong.

```spec
define number_of(program: Program, e: IntExpr, names: Names) -> NumberResult
  = match e
      | Lit(v)   -> Number(v)
      | N        -> Number(names.n)
      | K        -> Number(names.k)
      | FuelLeft -> Number(names.fuel)
      | Plus(a, b)
          -> let Number(x) = number_of(program, a, names) else NoNumber in
             let Number(y) = number_of(program, b, names) else NoNumber in
             plus(x, y)
      | Minus(a, b)
          -> let Number(x) = number_of(program, a, names) else NoNumber in
             let Number(y) = number_of(program, b, names) else NoNumber in
             minus(x, y)
      | Times(a, b)
          -> let Number(x) = number_of(program, a, names) else NoNumber in
             let Number(y) = number_of(program, b, names) else NoNumber in
             times(x, y)
      | Pick(c, a, b)
          -> let Truth(taken) = truth_of(program, c, names) else NoNumber in
             if taken then number_of(program, a, names)
             else number_of(program, b, names)
      | CallG(a, s)
          -> let Number(x) = number_of(program, a, names) else NoNumber in
             let Shaped(shape) = shape_of(program, s, names) else NoNumber in
             g_gives(program, x, shape, names.w, names.fuel - 1)
      | WordLen(a)
          -> let Number(place) = number_of(program, a, names) else NoNumber in
             if 0 <= place and place < len(names.w)
             then Number(i64(len(at(names.w, place))))
             else NoNumber
      | Match(s, dot, box, pair)
          -> let Shaped(shape) = shape_of(program, s, names) else NoNumber in
             (match shape
                | Dot         -> number_of(program, dot, names)
                | Box(size)   -> number_of(program, box, names with k = size)
                | Pair(a, b)  -> number_of(program, pair, names with l = a, r = b))
      | MatchElse(s, box, other)
          -> let Shaped(shape) = shape_of(program, s, names) else NoNumber in
             let Box(size) = shape else number_of(program, other, names) in
             number_of(program, box, names with k = size)

define shape_of(program: Program, e: ShapeExpr, names: Names) -> ShapeResult
  = match e
      | S       -> Shaped(names.s)
      | L       -> Shaped(names.l)
      | R       -> Shaped(names.r)
      | MakeDot -> Shaped(Dot)
      | MakeBox(a)
          -> let Number(size) = number_of(program, a, names) else NoShape in
             Shaped(Box(size))
      | MakePair(a, b)
          -> let Shaped(x) = shape_of(program, a, names) else NoShape in
             let Shaped(y) = shape_of(program, b, names) else NoShape in
             Shaped(Pair(x, y))

define truth_of(program: Program, e: BoolExpr, names: Names) -> TruthResult
  = match e
      | Less(a, b)
          -> let Number(x) = number_of(program, a, names) else NoTruth in
             let Number(y) = number_of(program, b, names) else NoTruth in
             Truth(x < y)
      | Same(a, b)
          -> let Shaped(x) = shape_of(program, a, names) else NoTruth in
             let Shaped(y) = shape_of(program, b, names) else NoTruth in
             Truth(x == y)
      | HasFuel -> Truth(names.fuel > 0)
      | Both(a, b)
          -> let Truth(left) = truth_of(program, a, names) else NoTruth in
             if left then truth_of(program, b, names) else Truth(false)
```

`g_gives` is what a call to g gives. It goes wrong before the body is
looked at if g's terms refuse the shape or the fuel, and after it if
the answer is not a Size. Each call inside the body passes on one less
fuel, and fuel below 0 is refused, so the calls come to an end.

```spec
define g_gives(program: Program, n: i64, s: Shape, w: Samples, fuel: i64) -> NumberResult
  = if not (shape_fits(program, s) and 0 <= fuel and fuel <= 3) then NoNumber
    else let Number(answer) = number_of(program, program.g_body, at_start(n, s, w, fuel))
           else NoNumber in
         if size_fits(program, answer) then Number(answer) else NoNumber
```

**Gives: the value of f's body.**

```spec
requirement outcome(program: Program, n: Small, s: ShapeValue, w: Samples, fuel: Fuel) -> Outcome
  = if refused(program) then Refused
    else if not accepted(program, n, given_shape(s), w) then Rejected
    else let Number(answer)
               = number_of(program, program.f_body, at_start(n, given_shape(s), w, fuel))
             else Fault in
         Gives(answer)
```

```spec
-- The body of g is the second of the two, and is 1 unless an example needs otherwise.
example outcome(Spec(0, 9, "ab", 5, Plus(N, Lit(2)), Lit(1)), 3, VDot, [], 0) = Gives(5)

-- A name that means nothing, and a match with cases left out.
example outcome(Spec(0, 9, "ab", 4, N, Lit(1)), 3, VDot, [], 0) = Refused
example outcome(Spec(0, 9, "ab", 6, N, Lit(1)), 3, VDot, [], 0) = Refused
example outcome(Spec(0, 9, "ab", 2, N, Lit(1)), 3, VDot, [], 0) = Gives(3)

-- k, l and r outside a match, and given new meanings inside one.
example outcome(Spec(0, 9, "ab", 5, K, Lit(1)), 3, VBox(7), [], 0) = Gives(3)
example outcome(Spec(0, 9, "ab", 5, Match(S, K, K, K), Lit(1)), 3, VBox(7), [], 0) = Gives(7)
example outcome(Spec(0, 9, "ab", 5, Match(S, K, K, K), Lit(1)), 3, VPair(VBox(7), VDot), [], 0) = Gives(3)
example outcome(Spec(0, 9, "ab", 5, Match(S, Lit(0), Lit(0), Match(L, Lit(1), K, Lit(2))), Lit(1)), 3, VPair(VBox(7), VDot), [], 0) = Gives(7)
example outcome(Spec(0, 9, "ab", 5, Match(S, Lit(0), Lit(0), Match(R, Lit(1), K, Lit(2))), Lit(1)), 3, VPair(VBox(7), VDot), [], 0) = Gives(1)

-- Arguments that do not satisfy their terms.
example outcome(Spec(1, 8, "ab", 5, N, Lit(1)), 0, VDot, [], 0) = Rejected
example outcome(Spec(1, 8, "ab", 5, N, Lit(1)), 9, VDot, [], 0) = Rejected
example outcome(Spec(1, 8, "ab", 5, N, Lit(1)), 8, VDot, [], 0) = Gives(8)
example outcome(Spec(1, 8, "ab", 5, N, Lit(1)), 1, VPair(VDot, VPair(VBox(9), VDot)), [], 0) = Rejected
example outcome(Spec(1, 8, "ab", 5, N, Lit(1)), 1, VDot, ["a", "b", "a"], 0) = Rejected
example outcome(Spec(1, 8, "a", 5, N, Lit(1)), 1, VDot, ["ab"], 0) = Rejected
example outcome(Spec(1, 8, "a", 5, N, Lit(1)), 1, VDot, ["aa", ""], 0) = Gives(1)

-- Taking a shape apart.
example outcome(Spec(0, 9, "ab", 5, Match(S, Lit(0), K, Match(L, Lit(1), Plus(K, Lit(1)), Lit(2))), Lit(1)), 3, VBox(7), [], 0) = Gives(7)
example outcome(Spec(0, 9, "ab", 5, Match(S, Lit(0), K, Match(L, Lit(1), Plus(K, Lit(1)), Lit(2))), Lit(1)), 3, VPair(VBox(7), VDot), [], 0) = Gives(8)
example outcome(Spec(0, 9, "ab", 5, MatchElse(S, K, Lit(5)), Lit(1)), 3, VPair(VDot, VDot), [], 0) = Gives(5)
example outcome(Spec(0, 9, "ab", 5, Pick(Same(S, MakePair(MakeDot, MakeBox(N))), Lit(1), Lit(0)), Lit(1)), 3, VPair(VDot, VBox(3)), [], 0) = Gives(1)

-- Calling g, and what can go wrong there.
example outcome(Spec(0, 9, "ab", 5, CallG(Lit(4), S), Plus(N, Lit(1))), 3, VDot, [], 1) = Gives(5)
example outcome(Spec(0, 9, "ab", 5, CallG(Lit(4), S), Plus(N, Lit(1))), 3, VDot, [], 0) = Fault
example outcome(Spec(0, 9, "ab", 5, CallG(Lit(9), S), Plus(N, Lit(1))), 3, VDot, [], 1) = Fault
example outcome(Spec(0, 8, "ab", 5, CallG(Lit(1), MakeBox(Lit(9))), Lit(1)), 3, VDot, [], 1) = Fault
example outcome(Spec(0, 8, "ab", 5, Match(MakeBox(Lit(9)), Lit(0), K, Lit(0)), Lit(1)), 3, VDot, [], 1) = Gives(9)
example outcome(Spec(0, 9, "ab", 5, Pick(HasFuel, CallG(Lit(4), S), Lit(0)), Lit(1)), 3, VDot, [], 0) = Gives(0)
example outcome(Spec(0, 9, "ab", 5, Pick(Both(HasFuel, Less(CallG(Lit(4), S), Lit(5))), Lit(1), Lit(0)), Lit(1)), 3, VDot, [], 0) = Gives(0)

-- g calling itself until the fuel runs out.
example outcome(Spec(0, 9, "ab", 5, CallG(Lit(0), S), Pick(HasFuel, Plus(CallG(N, S), Lit(1)), Lit(0))), 3, VDot, [], 3) = Gives(2)

-- Words.
example outcome(Spec(0, 9, "ab", 5, WordLen(Lit(1)), Lit(1)), 3, VDot, ["a", "ab"], 0) = Gives(2)
example outcome(Spec(0, 9, "ab", 5, WordLen(Lit(2)), Lit(1)), 3, VDot, ["a", "ab"], 0) = Fault
```

Bodies made by chance stay far from the largest number, so these are
made on purpose. `squared` is a body that gives the square of what
another gives, by building a box of that size and reading it back as k.
`at_half` is a body in which k is 2 to the power 62, half of the first
number that does not fit.

```spec
define squared(e: IntExpr) -> IntExpr
  = Match(MakeBox(e), Lit(0), Times(K, K), Lit(0))

define at_half(body: IntExpr) -> IntExpr
  = Match(MakeBox(Times(Times(squared(squared(squared(squared(Lit(8))))), squared(squared(Lit(8)))), Lit(4))),
          Lit(0), body, Lit(0))

-- 9 to the power 16 fits and 9 to the power 32 does not.
example outcome(Spec(0, 9, "ab", 5, squared(squared(squared(squared(Lit(9))))), Lit(1)), 3, VDot, [], 0) = Gives(1853020188851841)
example outcome(Spec(0, 9, "ab", 5, squared(squared(squared(squared(squared(Lit(9)))))), Lit(1)), 3, VDot, [], 0) = Fault

-- The largest number and one more, by adding.
example outcome(Spec(0, 9, "ab", 5, at_half(Plus(K, Minus(K, Lit(1)))), Lit(1)), 3, VDot, [], 0) = Gives(most())
example outcome(Spec(0, 9, "ab", 5, at_half(Plus(K, K)), Lit(1)), 3, VDot, [], 0) = Fault

-- The smallest number and one less, by taking away.
example outcome(Spec(0, 9, "ab", 5, at_half(Minus(Minus(Lit(0), K), K)), Lit(1)), 3, VDot, [], 0) = Gives(least())
example outcome(Spec(0, 9, "ab", 5, at_half(Minus(Minus(Minus(Lit(0), K), K), Lit(1))), Lit(1)), 3, VDot, [], 0) = Fault

-- The same ends by multiplying, with each pair of signs.
example outcome(Spec(0, 9, "ab", 5, at_half(Times(Plus(K, Minus(K, Lit(1))), Lit(1))), Lit(1)), 3, VDot, [], 0) = Gives(most())
example outcome(Spec(0, 9, "ab", 5, at_half(Times(K, Lit(2))), Lit(1)), 3, VDot, [], 0) = Fault
example outcome(Spec(0, 9, "ab", 5, at_half(Times(Minus(Lit(0), K), Lit(2))), Lit(1)), 3, VDot, [], 0) = Gives(least())
example outcome(Spec(0, 9, "ab", 5, at_half(Times(Lit(2), Minus(Lit(0), K))), Lit(1)), 3, VDot, [], 0) = Gives(least())
example outcome(Spec(0, 9, "ab", 5, at_half(Times(Minus(Lit(0), K), Minus(Lit(0), Lit(2)))), Lit(1)), 3, VDot, [], 0) = Fault
example outcome(Spec(0, 9, "ab", 5, at_half(Times(Plus(Minus(Lit(0), K), Minus(Lit(1), K)), Minus(Lit(0), Lit(1)))), Lit(1)), 3, VDot, [], 0) = Gives(most())
example outcome(Spec(0, 9, "ab", 5, at_half(Times(Minus(Minus(Lit(0), K), K), Minus(Lit(0), Lit(1)))), Lit(1)), 3, VDot, [], 0) = Fault

-- A number too large in a branch that is not taken does not count.
example outcome(Spec(0, 9, "ab", 5, at_half(Pick(HasFuel, Plus(K, K), Lit(7))), Lit(1)), 3, VDot, [], 0) = Gives(7)
```

## How long a chain of calls may be

A requirement may call itself, and something has to stop one that never
ends. A chain of calls, each waiting for the next, may be 10,000 long.
One call more is a fault.

`countdown` asks this spec for down of n. That takes n + 1 calls, one
for each number from n to 0, so it gives n up to 9,999 and is a fault
from 10,000.

```
requirement down(n: i64) -> i64 = if n <= 0 then 0 else 1 + down(n - 1)
```

```spec
term Deep: i64, 9990..10010

requirement countdown(n: Deep) -> Outcome
  = if n + 1 <= 10000 then Gives(n) else Fault

example countdown(9999) = Gives(9999)
example countdown(10000) = Fault
```

## Each call is worked out once

Requirements have no effects, so a call with the same arguments always
gives the same answer, and it is worked out once however often it is
asked for. `climb` asks this spec for climb of n. Worked out afresh each
time, 200 would take more calls than there are atoms in the Earth. It
gives n.

```
requirement climb(n: i64) -> i64 = if n <= 0 then 0 else max(climb(n - 1), climb(n - 1)) + 1
```

```spec
term Height: i64, 0..200

requirement climb(n: Height) -> Outcome = Gives(n)
```

## Not checked

- Specs of any other outline: other terms, f32s, bools and texts as
  arguments or results, properties and examples.
- What the checker says when it refuses a spec. Only that it does.
- A requirement that takes too many calls without any one chain being
  long. The limit is 5,000,000 calls and reaching it takes too long to
  try many times.
- Whether a shape with a box outside the range of `Small` is refused by
  the implementation itself. Shall does not yet invent broken values for
  a term with cases.

## Open questions

- [x] How can a whole spec be generated so that it usually means something? By fixing its outline and generating only the range of one term, the letters of another, and two bodies whose parts are typed by how the tree is built. A spec that should be refused is made on purpose, by a flaw, not by accident.
- [x] Can g call itself forever? No: every call passes on one less fuel, and fuel below 0 is a fault.
- [x] Is a shape checked where it is built? No, only where it is handed to a requirement.
- [x] How long may a chain of calls be? 10,000.
