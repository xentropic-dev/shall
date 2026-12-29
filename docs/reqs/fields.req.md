# Named fields

A case carries its values in order, and they are told apart by position.
That is enough for two or three. A case that carries many, and is passed
along with one or two of them changed each time, needs names.

A case may name its values. Each name is a field:

```
term State: Reading(spec: list of text, fence: Fence, line: integer)
```

A field is read with a dot, and a copy with some fields changed is made
with the word with:

```
state.line
state with line = state.line + 1, fence = Closed
```

Nothing else changes. A value is still built by position, as
`Reading([], Closed, 1)`, and a `match` still takes it apart by
position. Implementations are sent the same values as before.

This file gives a small spec that uses fields and a question to put to
it, and says what the answer is. Everything from the source text to the
answer is the tool's real code: the tokenizer, the parser, the checker
and the evaluator.

## A spec as a tree

Every spec here has the same outline, with the body left open:

```
term Pair: Both(a: integer, b: integer)
term Nest: Wrap(p: Pair, a: integer)

requirement f(p: Pair, s: Nest) -> integer
  = BODY
```

The two terms both have a field called a, and the field p has the name
of a parameter. Neither is a clash: a field name only means something
after a dot or after the word with, and which field it is depends on the
term of the value in front.

The body is an Integer. Expressions that give a pair and expressions that
give a nest are terms of their own, so a tree can only be built with the
right kind in each place.

```spec
term Small: integer, 0..5

term IntExpr:
  | Num(Small)
  | OneOver(IntExpr)
  | PairA(PairExpr)
  | PairB(PairExpr)
  | NestA(NestExpr)
  | Plus(IntExpr, IntExpr)
  | First(PairExpr)

term PairExpr:
  | P
  | NestP(NestExpr)
  | Make(IntExpr, IntExpr)
  | WithA(PairExpr, IntExpr)
  | WithB(PairExpr, IntExpr)
  | WithAB(PairExpr, IntExpr, IntExpr)
  | WithBA(PairExpr, IntExpr, IntExpr)

term NestExpr:
  | S
  | MakeNest(PairExpr, IntExpr)
  | WithP(NestExpr, PairExpr)
  | NestWithA(NestExpr, IntExpr)
  | Swallow(NestExpr, PairExpr, IntExpr, IntExpr)
```

`OneOver` is one divided by an Integer, which is a fault when the Integer is
zero. `First` takes
a pair apart with a `match`, by position. `Swallow` is one copy written
inside another without parentheses of its own; what that means is said
below. `field_source` spells each of them out.

A sum is written without parentheses, to show how tightly a dot and a
copy bind. A copy is always written inside parentheses.

```spec
define int_text(e: IntExpr) -> text
  = match e
      | Num(v)     -> text(v)
      | OneOver(x) -> "(1 quot (" ++ int_text(x) ++ "))"
      | PairA(x)   -> pair_text(x) ++ ".a"
      | PairB(x)   -> pair_text(x) ++ ".b"
      | NestA(x)   -> nest_text(x) ++ ".a"
      | Plus(x, y) -> int_text(x) ++ " + " ++ int_text(y)
      | First(x)   -> "(match " ++ pair_text(x) ++ " | Both(m, n) -> m)"

define pair_text(e: PairExpr) -> text
  = match e
      | P               -> "p"
      | NestP(x)        -> nest_text(x) ++ ".p"
      | Make(x, y)      -> "Both(" ++ int_text(x) ++ ", " ++ int_text(y) ++ ")"
      | WithA(x, v)     -> "(" ++ pair_text(x) ++ " with a = " ++ int_text(v) ++ ")"
      | WithB(x, v)     -> "(" ++ pair_text(x) ++ " with b = " ++ int_text(v) ++ ")"
      | WithAB(x, v, w) -> "(" ++ pair_text(x) ++ " with a = " ++ int_text(v) ++ ", b = " ++ int_text(w) ++ ")"
      | WithBA(x, v, w) -> "(" ++ pair_text(x) ++ " with b = " ++ int_text(v) ++ ", a = " ++ int_text(w) ++ ")"

define nest_text(e: NestExpr) -> text
  = match e
      | S               -> "s"
      | MakeNest(x, v)  -> "Wrap(" ++ pair_text(x) ++ ", " ++ int_text(v) ++ ")"
      | WithP(x, y)     -> "(" ++ nest_text(x) ++ " with p = " ++ pair_text(y) ++ ")"
      | NestWithA(x, v) -> "(" ++ nest_text(x) ++ " with a = " ++ int_text(v) ++ ")"
      | Swallow(x, y, v, w)
          -> "(" ++ nest_text(x) ++ " with p = " ++ pair_text(y)
             ++ " with b = " ++ int_text(v) ++ ", a = " ++ int_text(w) ++ ")"

requirement field_source(body: IntExpr) -> text
  = "term Pair: Both(a: integer, b: integer)\n"
    ++ "term Nest: Wrap(p: Pair, a: integer)\n"
    ++ "\n"
    ++ "requirement f(p: Pair, s: Nest) -> integer\n"
    ++ "  = " ++ int_text(body) ++ "\n"
```

```spec
example int_text(Plus(PairA(P), NestA(S))) = "p.a + s.a"
example int_text(PairB(NestP(S))) = "s.p.b"
example int_text(PairA(Make(Num(0), PairB(P)))) = "Both(0, p.b).a"
example int_text(PairB(WithA(P, Plus(PairB(P), Num(3))))) = "(p with a = p.b + 3).b"
example int_text(PairA(WithBA(P, Num(0), Num(5)))) = "(p with b = 0, a = 5).a"
example int_text(PairA(NestP(WithP(S, WithA(NestP(S), Num(0)))))) = "(s with p = (s.p with a = 0)).p.a"
example int_text(NestA(Swallow(S, P, Num(0), Num(4)))) = "(s with p = p with b = 0, a = 4).a"
example int_text(NestA(MakeNest(WithB(P, OneOver(Num(0))), First(P)))) = "Wrap((p with b = (1 quot (0))), (match p | Both(m, n) -> m)).a"
example int_text(OneOver(Plus(PairA(P), Num(1)))) = "(1 quot (p.a + 1))"

example field_source(PairA(P))
  = "term Pair: Both(a: integer, b: integer)\nterm Nest: Wrap(p: Pair, a: integer)\n\nrequirement f(p: Pair, s: Nest) -> integer\n  = p.a\n"
```

## The answer to a question

A question is f asked with a pair and a nest. It is given here as five
small Integers: p is `Both(a, b)` and s is `Wrap(Both(c, d), e)`. The tool
is given the source that `field_source` gives, and asked for f of those
two values. Every such spec is sound, so the answer is either a value or
a fault.

```spec
term Outcome: Fault | Gives(integer)
```

The rules:

- `x.NAME` is the value x carries in the field of that name.
- `x with NAME = v` is a value of the same case as x, carrying v in that
  field and what x carries in every other. x itself is not changed;
  nothing ever is.
- Several fields may be given, with commas between, in any order. Each
  new value is worked out from x as it was, so
  `p with a = p.b, b = p.a` swaps the two.
- Everything written is worked out: x, and every new value, whether or
  not the field is ever read. A fault in any of them is a fault of the
  whole.
- A dot binds more tightly than any operator: `p.a + s.a` adds two
  fields, and `-p.a` is the field made negative. Dots chain from the
  left, so `s.p.a` is the field a of `s.p`. A dot may follow a name, a
  call, a case just built, or anything in parentheses.
- What a copy changes is the name, call, field or parenthesis just
  before the word with, and no more: in `x ++ y with a = 1` it is y.
  Each new value reaches as far right as it can, as the branches of an
  `if` do, so `p with a = p.b + 3` gives the field the whole sum.
- After a comma, a name and an `=` are the next field of the copy being
  written. So a copy written inside another without parentheses takes
  the fields that follow for itself, as a `match` inside a branch takes
  the branches that follow. In `s with p = p with b = 0, a = 4` it is
  the pair that gets a new a, not the nest.

`int_wrong`, `pair_wrong` and `nest_wrong` say whether an expression
meets a fault. `int_worth`, `pair_worth` and `nest_worth` give its value
when it does not. The two arguments travel together as a `Given`.

```spec
term PairValue: VBoth(integer, integer)
term NestValue: VWrap(PairValue, integer)
term Given:     Asked(PairValue, NestValue)

define a_of(v: PairValue) -> integer
  = match v | VBoth(x, y) -> x

define b_of(v: PairValue) -> integer
  = match v | VBoth(x, y) -> y

define p_of(v: NestValue) -> PairValue
  = match v | VWrap(x, y) -> x

define nest_a_of(v: NestValue) -> integer
  = match v | VWrap(x, y) -> y

define int_wrong(e: IntExpr, g: Given) -> bool
  = match e
      | Num(v)     -> false
      | OneOver(x) -> int_wrong(x, g) or int_worth(x, g) == 0
      | PairA(x)   -> pair_wrong(x, g)
      | PairB(x)   -> pair_wrong(x, g)
      | NestA(x)   -> nest_wrong(x, g)
      | Plus(x, y) -> int_wrong(x, g) or int_wrong(y, g)
      | First(x)   -> pair_wrong(x, g)

define int_worth(e: IntExpr, g: Given) -> integer
  = match e
      | Num(v)     -> v
      | OneOver(x) -> if int_worth(x, g) == 0 then 0 else 1 quot int_worth(x, g)
      | PairA(x)   -> a_of(pair_worth(x, g))
      | PairB(x)   -> b_of(pair_worth(x, g))
      | NestA(x)   -> nest_a_of(nest_worth(x, g))
      | Plus(x, y) -> int_worth(x, g) + int_worth(y, g)
      | First(x)   -> a_of(pair_worth(x, g))

define pair_wrong(e: PairExpr, g: Given) -> bool
  = match e
      | P               -> false
      | NestP(x)        -> nest_wrong(x, g)
      | Make(x, y)      -> int_wrong(x, g) or int_wrong(y, g)
      | WithA(x, v)     -> pair_wrong(x, g) or int_wrong(v, g)
      | WithB(x, v)     -> pair_wrong(x, g) or int_wrong(v, g)
      | WithAB(x, v, w) -> pair_wrong(x, g) or int_wrong(v, g) or int_wrong(w, g)
      | WithBA(x, v, w) -> pair_wrong(x, g) or int_wrong(v, g) or int_wrong(w, g)

define pair_worth(e: PairExpr, g: Given) -> PairValue
  = match e
      | P               -> (match g | Asked(p, s) -> p)
      | NestP(x)        -> p_of(nest_worth(x, g))
      | Make(x, y)      -> VBoth(int_worth(x, g), int_worth(y, g))
      | WithA(x, v)     -> VBoth(int_worth(v, g), b_of(pair_worth(x, g)))
      | WithB(x, v)     -> VBoth(a_of(pair_worth(x, g)), int_worth(v, g))
      | WithAB(x, v, w) -> VBoth(int_worth(v, g), int_worth(w, g))
      | WithBA(x, v, w) -> VBoth(int_worth(w, g), int_worth(v, g))

define nest_wrong(e: NestExpr, g: Given) -> bool
  = match e
      | S               -> false
      | MakeNest(x, v)  -> pair_wrong(x, g) or int_wrong(v, g)
      | WithP(x, y)     -> nest_wrong(x, g) or pair_wrong(y, g)
      | NestWithA(x, v) -> nest_wrong(x, g) or int_wrong(v, g)
      | Swallow(x, y, v, w)
          -> nest_wrong(x, g) or pair_wrong(y, g) or int_wrong(v, g) or int_wrong(w, g)

-- Swallow(x, y, v, w) is x with p = (y with b = v, a = w).
define nest_worth(e: NestExpr, g: Given) -> NestValue
  = match e
      | S               -> (match g | Asked(p, s) -> s)
      | MakeNest(x, v)  -> VWrap(pair_worth(x, g), int_worth(v, g))
      | WithP(x, y)     -> VWrap(pair_worth(y, g), nest_a_of(nest_worth(x, g)))
      | NestWithA(x, v) -> VWrap(p_of(nest_worth(x, g)), int_worth(v, g))
      | Swallow(x, y, v, w)
          -> VWrap(VBoth(int_worth(w, g), int_worth(v, g)), nest_a_of(nest_worth(x, g)))

define answer(body: IntExpr, g: Given) -> Outcome
  = if int_wrong(body, g) then Fault else Gives(int_worth(body, g))

requirement field_outcome(body: IntExpr, a: Small, b: Small, c: Small, d: Small, e: Small) -> Outcome
  = answer(body, Asked(VBoth(a, b), VWrap(VBoth(c, d), e)))
```

## Examples: field_outcome

In every example but one, p is `Both(1, 2)` and s is
`Wrap(Both(3, 4), 5)`.

Reading a field: `p.a`, `p.b`, `s.a`, `s.p.a`, `s.p.b`,
`p.a + s.a`, and `Both(0, p.b).a`.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| PairA(P) | 1 | 2 | 3 | 4 | 5 | Gives(1) |
| PairB(P) | 1 | 2 | 3 | 4 | 5 | Gives(2) |
| NestA(S) | 1 | 2 | 3 | 4 | 5 | Gives(5) |
| PairA(NestP(S)) | 1 | 2 | 3 | 4 | 5 | Gives(3) |
| PairB(NestP(S)) | 1 | 2 | 3 | 4 | 5 | Gives(4) |
| Plus(PairA(P), NestA(S)) | 1 | 2 | 3 | 4 | 5 | Gives(6) |
| PairA(Make(Num(0), PairB(P))) | 1 | 2 | 3 | 4 | 5 | Gives(0) |

Position still works: `(match p | Both(m, n) -> m)`, and
`Wrap(p, 0).p.b`.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| First(P) | 1 | 2 | 3 | 4 | 5 | Gives(1) |
| PairB(NestP(MakeNest(P, Num(0)))) | 1 | 2 | 3 | 4 | 5 | Gives(2) |

A copy with one field changed: `(p with a = 0).a`, `(p with a = 0).b`,
and `(p with a = 0).a + p.a`, where p itself is as it was.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| PairA(WithA(P, Num(0))) | 1 | 2 | 3 | 4 | 5 | Gives(0) |
| PairB(WithA(P, Num(0))) | 1 | 2 | 3 | 4 | 5 | Gives(2) |
| Plus(PairA(WithA(P, Num(0))), PairA(P)) | 1 | 2 | 3 | 4 | 5 | Gives(1) |
| PairA(WithB(P, Num(0))) | 1 | 2 | 3 | 4 | 5 | Gives(1) |

Several fields, in either order: `(p with b = 0, a = 5).a` and `.b`.
Each new value is worked out from p as it was: `(p with a = p.b, b = p.a).a`
and `.b`.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| PairA(WithBA(P, Num(0), Num(5))) | 1 | 2 | 3 | 4 | 5 | Gives(5) |
| PairB(WithBA(P, Num(0), Num(5))) | 1 | 2 | 3 | 4 | 5 | Gives(0) |
| PairA(WithAB(P, PairB(P), PairA(P))) | 1 | 2 | 3 | 4 | 5 | Gives(2) |
| PairB(WithAB(P, PairB(P), PairA(P))) | 1 | 2 | 3 | 4 | 5 | Gives(1) |

A new value reaches as far right as it can: `(p with a = p.b + 3).a`.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| PairA(WithA(P, Plus(PairB(P), Num(3)))) | 1 | 2 | 3 | 4 | 5 | Gives(5) |

A field that is itself a value with fields: `(s with p = p).p.b`,
`(s with p = p).a`, `(s with a = 0).a`, `(s with a = 0).p.a`, and one
copy inside another, `(s with p = (s.p with a = 0)).p.a` and `.p.b`.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| PairB(NestP(WithP(S, P))) | 1 | 2 | 3 | 4 | 5 | Gives(2) |
| NestA(WithP(S, P)) | 1 | 2 | 3 | 4 | 5 | Gives(5) |
| NestA(NestWithA(S, Num(0))) | 1 | 2 | 3 | 4 | 5 | Gives(0) |
| PairA(NestP(NestWithA(S, Num(0)))) | 1 | 2 | 3 | 4 | 5 | Gives(3) |
| PairA(NestP(WithP(S, WithA(NestP(S), Num(0))))) | 1 | 2 | 3 | 4 | 5 | Gives(0) |
| PairB(NestP(WithP(S, WithA(NestP(S), Num(0))))) | 1 | 2 | 3 | 4 | 5 | Gives(4) |

A copy inside another without parentheses takes the fields that follow.
In `(s with p = p with b = 0, a = 4)` the pair becomes `Both(4, 0)` and
the nest keeps its own a.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| NestA(Swallow(S, P, Num(0), Num(4))) | 1 | 2 | 3 | 4 | 5 | Gives(5) |
| PairA(NestP(Swallow(S, P, Num(0), Num(4)))) | 1 | 2 | 3 | 4 | 5 | Gives(4) |
| PairB(NestP(Swallow(S, P, Num(0), Num(4)))) | 1 | 2 | 3 | 4 | 5 | Gives(0) |

Everything written is worked out, read or not:
`(p with a = (1 quot (0))).b`, `(p with a = (1 quot (p.a))).b`,
`(s with p = (p with a = (1 quot (0)))).a`, and `Both(1, (1 quot (0))).a`.

| body | a | b | c | d | e | result |
|---|---|---|---|---|---|---|
| PairB(WithA(P, OneOver(Num(0)))) | 1 | 2 | 3 | 4 | 5 | Fault |
| PairB(WithA(P, OneOver(PairA(P)))) | 1 | 2 | 3 | 4 | 5 | Gives(2) |
| PairB(WithA(P, OneOver(PairA(P)))) | 0 | 2 | 3 | 4 | 5 | Fault |
| NestA(WithP(S, WithA(P, OneOver(Num(0))))) | 1 | 2 | 3 | 4 | 5 | Fault |
| PairA(Make(Num(1), OneOver(Num(0)))) | 1 | 2 | 3 | 4 | 5 | Fault |

## What always holds

A field that was given a value holds it, and the other field is as it
was. There are 7,776 questions, so these are proved.

```spec
property for all a: Small, b: Small, c: Small, d: Small, e: Small:
  field_outcome(PairA(WithA(P, NestA(S))), a, b, c, d, e) == Gives(e)
  and field_outcome(PairB(WithA(P, NestA(S))), a, b, c, d, e) == Gives(b)

property for all a: Small, b: Small, c: Small, d: Small, e: Small:
  field_outcome(PairA(NestP(WithP(S, P))), a, b, c, d, e) == Gives(a)
  and field_outcome(NestA(WithP(S, P)), a, b, c, d, e) == Gives(e)
```

A copy with every field given is the value built from those fields, and
a copy given back its own fields is the value it was.

```spec
property for all a: Small, b: Small, c: Small, d: Small, e: Small:
  field_outcome(Plus(PairA(WithAB(P, NestA(S), PairA(NestP(S)))), PairB(WithAB(P, NestA(S), PairA(NestP(S))))), a, b, c, d, e)
  == field_outcome(Plus(PairA(Make(NestA(S), PairA(NestP(S)))), PairB(Make(NestA(S), PairA(NestP(S))))), a, b, c, d, e)

property for all a: Small, b: Small, c: Small, d: Small, e: Small:
  field_outcome(PairA(WithAB(P, PairA(P), PairB(P))), a, b, c, d, e) == Gives(a)
  and field_outcome(PairB(WithAB(P, PairA(P), PairB(P))), a, b, c, d, e) == Gives(b)
```

The order the fields are given in does not matter.

```spec
property for all x: PairExpr, v: IntExpr, w: IntExpr, a: Small, b: Small, c: Small, d: Small, e: Small:
  field_outcome(PairA(WithAB(x, v, w)), a, b, c, d, e) == field_outcome(PairA(WithBA(x, w, v)), a, b, c, d, e)
  and field_outcome(PairB(WithAB(x, v, w)), a, b, c, d, e) == field_outcome(PairB(WithBA(x, w, v)), a, b, c, d, e)
```

## What the checker accepts

The trees above hold only what is sound. What the checker refuses is
listed one by one. Each `Trial` is a spec of a few lines, which
`field_trial` spells out, and `field_accepted` says whether the checker
accepts it. The tool is given those lines as a whole spec and asked only
whether it is one.

Most trials start with one of these two lines.

```
term Point: At(x: integer, y: integer)
term Shape: Dot | Box(side: integer)
```

The rules:

- A case names all of its values or none of them, and no name twice.
  A field name is a name like any other: it may not be a reserved word.
  It may be the name of a parameter, or of a field of another term.
- Any case may name its values. But a dot and a copy are only for a
  value of a term with exactly one case, since only then is it known
  that the field is there. For a term with several cases they are
  refused, whichever case the value turns out to be; a `match` is the
  way in.
- The field after a dot, and each field of a copy, must be a field of
  that one case. A value that is not of such a term has no fields: an
  Integer, a list, a case with values that are not named.
- A copy gives at least one field, and none twice. Each new value has
  the type of its field. As where a case is built, the limits of a
  field's term are not looked at here; they are checked when the value
  is handed to a requirement or given back by one.
- A dot and a copy give the type of the field, and the term of the value
  copied.
- Fields are not used to build a value or to take one apart:
  `At(x: 1, y: 2)` is refused, in an expression and in a pattern.
- Spaces may go on either side of a dot.
- The word with is reserved, and cannot be a name.

```spec
term Trial:
  | ReadField
  | ReadSpaced
  | ReadSameAsParameter
  | ReadFromCall
  | CopyField
  | CopyPastLimit
  | NamedInSeveralCases
  | UnknownField
  | FieldOfAnotherTerm
  | FieldNotNamed
  | FieldOfSeveralCases
  | FieldOfInt
  | FieldOfList
  | FieldIsNumber
  | PartlyNamed
  | NamedTwice
  | ReservedField
  | CopyUnknownField
  | CopyFieldTwice
  | CopyWrongType
  | CopyNothing
  | CopyOfSeveralCases
  | CopyOfInt
  | BuiltByName
  | MatchedByName
  | WithAsName

define point(rest: text) -> text
  = "term Point: At(x: integer, y: integer)\n" ++ rest ++ "\n"

define shape(rest: text) -> text
  = "term Shape: Dot | Box(side: integer)\n" ++ rest ++ "\n"

requirement field_trial(trial: Trial) -> text
  = match trial
      | ReadField           -> point("define h(p: Point) -> integer = p.x + p.y")
      | ReadSpaced          -> point("define h(p: Point) -> integer = p . x + p .y + p. x")
      | ReadSameAsParameter -> point("define h(x: Point) -> integer = x.x")
      | ReadFromCall        -> point("define o() -> Point = At(1, 2)\ndefine h() -> integer = o().y")
      | CopyField           -> point("define h(p: Point) -> Point = p with y = p.x")
      | CopyPastLimit       -> "term Digit: integer, 0..9\nterm Code: Key(d: Digit)\ndefine h(k: Code) -> Code = k with d = 12\n"
      | NamedInSeveralCases -> shape("define h(s: Shape) -> integer = match s | Dot -> 0 | Box(n) -> n")
      | UnknownField        -> point("define h(p: Point) -> integer = p.z")
      | FieldOfAnotherTerm  -> point("term Size: Wide(w: integer)\ndefine h(p: Point) -> integer = p.w")
      | FieldNotNamed       -> "term Point: At(integer, integer)\ndefine h(p: Point) -> integer = p.x\n"
      | FieldOfSeveralCases -> shape("define h(s: Shape) -> integer = s.side")
      | FieldOfInt          -> point("define h(i: integer) -> integer = i.x")
      | FieldOfList         -> point("define h(l: list of Point) -> integer = l.x")
      | FieldIsNumber       -> point("define h(p: Point) -> integer = p.0")
      | PartlyNamed         -> "term Point: At(x: integer, integer)\n"
      | NamedTwice          -> "term Point: At(x: integer, x: integer)\n"
      | ReservedField       -> "term Point: At(if: integer, y: integer)\n"
      | CopyUnknownField    -> point("define h(p: Point) -> Point = p with z = 1")
      | CopyFieldTwice      -> point("define h(p: Point) -> Point = p with x = 1, x = 2")
      | CopyWrongType       -> point("define h(p: Point) -> Point = p with x = true")
      | CopyNothing         -> point("define h(p: Point) -> Point = p with")
      | CopyOfSeveralCases  -> shape("define h(s: Shape) -> Shape = s with side = 1")
      | CopyOfInt           -> point("define h(i: integer) -> integer = i with x = 1")
      | BuiltByName         -> point("define h() -> Point = At(x: 1, y: 2)")
      | MatchedByName       -> point("define h(p: Point) -> integer = match p | At(x: v, y: w) -> v")
      | WithAsName          -> point("define h(with: integer) -> integer = with")

requirement field_accepted(trial: Trial) -> bool
  = match trial
      | ReadField           -> true
      | ReadSpaced          -> true
      | ReadSameAsParameter -> true
      | ReadFromCall        -> true
      | CopyField           -> true
      | CopyPastLimit       -> true
      | NamedInSeveralCases -> true
      | else                -> false
```

```spec
example field_trial(ReadField) = "term Point: At(x: integer, y: integer)\ndefine h(p: Point) -> integer = p.x + p.y\n"
example field_trial(FieldOfSeveralCases) = "term Shape: Dot | Box(side: integer)\ndefine h(s: Shape) -> integer = s.side\n"

example field_accepted(ReadField) = true
example field_accepted(ReadSpaced) = true
example field_accepted(CopyPastLimit) = true
example field_accepted(NamedInSeveralCases) = true
example field_accepted(UnknownField) = false
example field_accepted(FieldOfSeveralCases) = false
example field_accepted(CopyOfSeveralCases) = false
example field_accepted(PartlyNamed) = false
example field_accepted(CopyFieldTwice) = false
example field_accepted(CopyWrongType) = false
example field_accepted(BuiltByName) = false
example field_accepted(WithAsName) = false
```

## Not checked

A dot is a new symbol, and the tokenizer's own file is where its
spelling belongs. Until that file says so, this is what is meant:

- A dot on its own is a symbol. Two dots are still the range symbol, and
  the longest symbol that fits is still the one taken, so `p.a..5` is a
  name, a dot, a name, the range symbol and an Integer.
- A dot with a digit on both sides is still part of a float: `1.5` is
  one float, and `p.x1.5` is a name, a dot, the name x1, a dot and an
  Integer.
- A number, a dot and a name, as in `1.a` or `1 .a`, are an Integer, a dot
  and a name. The tokenizer accepts that, and the checker refuses it,
  because an Integer has no fields. `1.` and `.5` are likewise an Integer and a
  dot, and a dot and an Integer, which the parser refuses. They used to be
  failures of the tokenizer.

Also not checked:

- Fields of any type but Integer and one term, and terms with more than two
  fields.
- That a value copied past the limits of a field's term is a fault once
  it is handed to a requirement or given back by one.
- A copy of anything but a name, a field, a case just built or a
  parenthesis, and how a copy sits beside operators.
- What implementations are sent. A value with named fields goes over the
  wire by position, exactly as one without.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] Must a case name all of its values? All or none.
- [x] May two terms use the same field name? Yes. Which field is meant comes from the term of the value in front of the dot.
- [x] May a case of a term with several cases name its values? Yes, for the reader. But a dot and a copy are refused for such a term; a `match` takes it apart.
- [x] Why not allow a dot when every case has the field? One rule is easier to hold in the head, and nothing yet needs more.
- [x] May a value be built or taken apart by field name? No. By position only, as before.
- [x] Is a copy checked against the limits of its fields' terms? No more than a case being built is. The checker looks at types; limits are checked where a value is handed to a requirement or given back.
- [x] How does a copy sit among operators? It changes the one thing just before it, and each new value reaches as far right as it can. A copy inside another's field needs parentheses if the outer one has more fields to give.
- [x] Are the new values worked out from the old value or one after another? All from the old value.
- [x] May spaces go round a dot? Yes, as round any symbol.
- [x] Is with a reserved word now? Yes.
