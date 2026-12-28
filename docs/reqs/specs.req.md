# Whole specs

Some of what Shall does only shows with a spec around it: a term
deciding whether an input is refused, one requirement calling another, a
term with cases being taken apart. This file gives a whole small spec
and a question to put to it, and says what the answer is. Everything
from the source text to the answer is the tool's real code: the
tokenizer, the parser, the checker and the evaluator.

The requirements are written in Python, for the reason given in the
tokenizer's file.

## A spec as a tree

Every spec here has the same outline, with a few parts left open:

```
term Size: int, LOW..HIGH
term Fuel: int, 0..3
term Word: text, 0..2 chars of "LETTERS"
term Words: list of Word, 0..2 items
term Shape: Dot | Box(Size) | Pair(Shape, Shape)

define g(n: int, s: Shape, w: Words, fuel: Fuel) -> Size
  = let k = n in let l = s in let r = s in G_BODY

requirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> int
  = let k = n in let l = s in let r = s in F_BODY
```

A `Program` fills in the range of Size, the letters a Word may use, a
flaw, and the two bodies. The names k, l and r start out as n, s and s,
so that a body may use them anywhere; a `match` gives them new meanings
inside its branches.

```spec
term Small:   int, 0..9
term Fuel:    int, 0..3
term Low:     int, 0..1
term High:    int, 7..9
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

term Program: Spec(Low, High, Letters, Small, IntExpr, IntExpr)

requirement source(program: Program) -> text in python
```

The two bodies of a `Program` are those of f and then of g. The number
before them is the flaw. At 4, f's body has an unknown name added to it;
at 6, it has a `match` added that leaves cases out; any other number
leaves the spec sound. Each kind of
expression stands for a fixed piece of source, which `source` spells
out. Sub-expressions are always in parentheses, since how operators bind
is the business of the expressions file. A call to g always passes on
the words unchanged and one less fuel.

```python
def kind(v):
    return next(iter(v))


def parts(v):
    return v[kind(v)]


def text(e):
    k, p = kind(e), parts(e)
    sub = [text(each) if isinstance(each, dict) else str(each) for each in p]
    return {
        "Lit": "{0}", "N": "n", "K": "k", "FuelLeft": "fuel",
        "Plus": "({0} + {1})", "Minus": "({0} - {1})", "Times": "({0} * {1})",
        "Pick": "(if {0} then {1} else {2})",
        "CallG": "g({0}, {1}, w, fuel - 1)",
        "WordLen": "len(at(w, {0}))",
        "Match": "(match {0} | Dot -> {1} | Box(k) -> {2} | Pair(l, r) -> {3})",
        "MatchElse": "(match {0} | Box(k) -> {1} | else -> {2})",
        "S": "s", "L": "l", "R": "r",
        "MakeDot": "Dot", "MakeBox": "Box({0})", "MakePair": "Pair({0}, {1})",
        "Less": "({0} < {1})", "Same": "({0} == {1})", "HasFuel": "(fuel > 0)",
        "Both": "({0} and {1})",
    }[k].format(*sub)


FLAWS = {4: "({0} + q)", 6: "({0} + (match s | Dot -> 0))"}
NAMED = "let k = n in let l = s in let r = s in "


def source(program):
    low, high, letters, flaw, f_body, g_body = parts(program)
    f_text = FLAWS.get(flaw, "{0}").format(text(f_body))
    return (f"term Size: int, {low}..{high}\n"
            "term Fuel: int, 0..3\n"
            f"term Word: text, 0..2 chars of \"{letters}\"\n"
            "term Words: list of Word, 0..2 items\n"
            "term Shape: Dot | Box(Size) | Pair(Shape, Shape)\n"
            "\n"
            "define g(n: int, s: Shape, w: Words, fuel: Fuel) -> Size\n"
            f"  = {NAMED}{text(g_body)}\n"
            "\n"
            "requirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> int\n"
            f"  = {NAMED}{f_text}\n")
```

```spec
example source(Spec(1, 8, "ab", 5, Plus(N, Lit(2)), K))
  = "term Size: int, 1..8\nterm Fuel: int, 0..3\nterm Word: text, 0..2 chars of \"ab\"\nterm Words: list of Word, 0..2 items\nterm Shape: Dot | Box(Size) | Pair(Shape, Shape)\n\ndefine g(n: int, s: Shape, w: Words, fuel: Fuel) -> Size\n  = let k = n in let l = s in let r = s in k\n\nrequirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> int\n  = let k = n in let l = s in let r = s in (n + 2)\n"

example source(Spec(0, 9, "a", 4, N, N))
  = "term Size: int, 0..9\nterm Fuel: int, 0..3\nterm Word: text, 0..2 chars of \"a\"\nterm Words: list of Word, 0..2 items\nterm Shape: Dot | Box(Size) | Pair(Shape, Shape)\n\ndefine g(n: int, s: Shape, w: Words, fuel: Fuel) -> Size\n  = let k = n in let l = s in let r = s in n\n\nrequirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> int\n  = let k = n in let l = s in let r = s in (n + q)\n"
```

## The answer to a question

A question is f asked with four arguments. The arguments are drawn from
terms a little wider than f's own, so that some of them have to be
refused.

```spec
term Sample:  text, 0..2 chars of "ab"
term Samples: list of Sample, 0..3 items

term ShapeValue: VDot | VBox(Small) | VPair(ShapeValue, ShapeValue)

term Outcome: Refused | Rejected | Fault | Gives(int)

requirement outcome(program: Program, n: Small, s: ShapeValue, w: Samples, fuel: Fuel) -> Outcome in python
```

The answer is the first of these that applies.

**Refused: the spec is not one.** That is so when the flaw is 4 or 6: a
name that means nothing, or a `match` with neither a branch for every
case nor an else.

**Rejected: an argument does not satisfy its term.** Implementations
must refuse the same arguments:

- n is rejected outside the range of Size.
- s is rejected if any box in it, however deep, has a size outside that
  range.
- w is rejected if it has more than two words, or a word longer than two
  characters, or a word with a letter that is not one of the letters
  allowed.

The fuel a question starts with is always between 0 and 3, as f needs.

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

**Gives: the value of f's body.**

```python
class Fault(Exception):
    pass


def int64(n):
    if not -2 ** 63 <= n < 2 ** 63:
        raise Fault()
    return n


class Run:
    def __init__(self, program):
        self.low, self.high, self.letters, self.flaw, self.f_body, self.g_body = parts(program)

    def names(self, n, s, w, fuel):
        return {"n": n, "s": s, "w": w, "fuel": fuel, "k": n, "l": s, "r": s}

    def size_fits(self, n):
        return self.low <= n <= self.high

    def shape_fits(self, shape):
        if shape[0] == "Box":
            return self.size_fits(shape[1])
        return all(self.shape_fits(each) for each in shape[1:])

    def words_fit(self, words):
        return len(words) <= 2 and all(len(w) <= 2 and set(w) <= set(self.letters) for w in words)

    def g(self, n, s, w, fuel):
        if not (self.shape_fits(s) and 0 <= fuel <= 3):
            raise Fault()
        answer = self.number(self.g_body, self.names(n, s, w, fuel))
        if not self.size_fits(answer):
            raise Fault()
        return answer

    def number(self, e, names):
        k, p = kind(e), parts(e)
        if k == "Lit":
            return p[0]
        if k == "N":
            return names["n"]
        if k == "K":
            return names["k"]
        if k == "FuelLeft":
            return names["fuel"]
        if k == "Plus":
            return int64(self.number(p[0], names) + self.number(p[1], names))
        if k == "Minus":
            return int64(self.number(p[0], names) - self.number(p[1], names))
        if k == "Times":
            return int64(self.number(p[0], names) * self.number(p[1], names))
        if k == "Pick":
            return self.number(p[1] if self.truth(p[0], names) else p[2], names)
        if k == "CallG":
            return self.g(self.number(p[0], names), self.shape(p[1], names), names["w"], names["fuel"] - 1)
        if k == "WordLen":
            place = self.number(p[0], names)
            if not 0 <= place < len(names["w"]):
                raise Fault()
            return len(names["w"][place])
        shape = self.shape(p[0], names)
        if k == "Match":
            if shape[0] == "Dot":
                return self.number(p[1], names)
            if shape[0] == "Box":
                return self.number(p[2], {**names, "k": shape[1]})
            return self.number(p[3], {**names, "l": shape[1], "r": shape[2]})
        if k == "MatchElse":
            if shape[0] == "Box":
                return self.number(p[1], {**names, "k": shape[1]})
            return self.number(p[2], names)

    def shape(self, e, names):
        k, p = kind(e), parts(e)
        if k in ("S", "L", "R"):
            return names[k.lower()]
        if k == "MakeDot":
            return ("Dot",)
        if k == "MakeBox":
            return ("Box", self.number(p[0], names))
        return ("Pair", self.shape(p[0], names), self.shape(p[1], names))

    def truth(self, e, names):
        k, p = kind(e), parts(e)
        if k == "Less":
            return self.number(p[0], names) < self.number(p[1], names)
        if k == "Same":
            return self.shape(p[0], names) == self.shape(p[1], names)
        if k == "HasFuel":
            return names["fuel"] > 0
        return self.truth(p[0], names) and self.truth(p[1], names)


def given_shape(v):
    k, p = kind(v), parts(v)
    if k == "VDot":
        return ("Dot",)
    if k == "VBox":
        return ("Box", p[0])
    return ("Pair", given_shape(p[0]), given_shape(p[1]))


def outcome(program, n, s, w, fuel):
    run = Run(program)
    if run.flaw in FLAWS:
        return {"Refused": []}
    s = given_shape(s)
    if not (run.size_fits(n) and run.shape_fits(s) and run.words_fit(w) and 0 <= fuel <= 3):
        return {"Rejected": []}
    try:
        return {"Gives": [run.number(run.f_body, run.names(n, s, w, fuel))]}
    except Fault:
        return {"Fault": []}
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

-- g calling itself until the fuel runs out.
example outcome(Spec(0, 9, "ab", 5, CallG(Lit(0), S), Pick(HasFuel, Plus(CallG(N, S), Lit(1)), Lit(0))), 3, VDot, [], 3) = Gives(2)

-- Words.
example outcome(Spec(0, 9, "ab", 5, WordLen(Lit(1)), Lit(1)), 3, VDot, ["a", "ab"], 0) = Gives(2)
example outcome(Spec(0, 9, "ab", 5, WordLen(Lit(2)), Lit(1)), 3, VDot, ["a", "ab"], 0) = Fault
```

## How long a chain of calls may be

A requirement may call itself, and something has to stop one that never
ends. A chain of calls, each waiting for the next, may be 10,000 long.
One call more is a fault.

`countdown` asks this spec for down of n. That takes n + 1 calls, one
for each number from n to 0, so it gives n up to 9,999 and is a fault
from 10,000.

```
requirement down(n: int) -> int = if n <= 0 then 0 else 1 + down(n - 1)
```

```spec
term Deep: int, 9990..10010

requirement countdown(n: Deep) -> Outcome in python
```

```python
def countdown(n):
    return {"Gives": [n]} if n + 1 <= 10000 else {"Fault": []}
```

```spec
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
requirement climb(n: int) -> int = if n <= 0 then 0 else max(climb(n - 1), climb(n - 1)) + 1
```

```spec
term Height: int, 0..200

requirement climb(n: Height) -> Outcome in python
```

```python
def climb(n):
    return {"Gives": [n]}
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
