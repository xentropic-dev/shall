# Patterns

A `match` takes a value of a term with cases apart. Each branch starts
with a pattern: the shape a value must have for the branch to be taken.
This file says what a pattern may be, when a `match` is refused, which
branch is taken and what its names mean. It says the same for a `let`
that takes one case apart and gives up on the others.

```
match e
  | Neg(Int(0))        -> Int(0)
  | Neg(Neg(x))        -> x
  | Int(_) | Float(_)  -> e
  | else               -> Neg(e)

let Well(t) = type_of(e) else IllTyped in Well(TList(t))
```

Everything from the source text to the answer is the tool's real code:
the tokenizer, the parser, the checker and the evaluator.

## What a pattern is

A pattern is one of:

- an underscore, which fits any value and names nothing;
- a name, which fits any value and names it;
- a literal: an Integer, a text, true or false. It fits the value equal to
  it. A minus sign may come before an Integer;
- a case, with a pattern for each value the case carries. It fits a
  value of that case whose every value fits its pattern.

A word that starts with a capital letter is a case, and must be one. Any
other word is a name. So a case mistyped inside a pattern is refused,
and is not quietly taken for a name that fits everything.

An underscore is not a name. It may be written any number of times in a
pattern, and nowhere else: not as a value, not as the name a `let`
gives, and not as a parameter. A name that only starts with an
underscore is still a name.

## A match as a tree

Every spec here has the same outline, with the `match` left open:

```
term Shape: Dot | Box(integer) | Pair(Shape, Shape)
term Both: Two(Shape, Shape)

requirement f(n: integer, s: Shape) -> Shape
  = let k = n in let l = s in let r = s in
    MATCH
```

The names k, l and r start out as n, s and s, so that the result of a
branch may use them whether or not its pattern names them. Where a
Shape is wanted a pattern may name l or r, and where an Integer is wanted
it may name k. Then the result shows what the pattern named.

```spec
term Size: integer, 0..3

term IntPattern: AnyInt | NameK | Is(Size)

term Pattern:
  | Any
  | NameL
  | NameR
  | IsDot
  | IsBox(IntPattern)
  | IsPair(Pattern, Pattern)

term Top: TopDot | TopBox(IntPattern) | TopPair(Pattern, Pattern)

term Result: Fixed(Size) | BoxK | GiveS | GiveL | GiveR | Trap

term Branch:   One(Top, Result) | Two(Top, Top, Result)
term Branches: list of Branch, 0..3 items
term Last:     NoElse | Else(Result)
```

A branch starts with a case, so the pattern of a `Branch` is a `Top`: a
`Pattern` that is a case. `whole` gives it as one. A tree cannot hold a
pattern of the wrong type either, such as a case where an Integer is wanted.
Those, and branches that start with something else, come at the end,
under [More that the checker decides](#more-that-the-checker-decides).

`Trap` is a result that is a fault if it is ever worked out.

A `Branch` has one pattern or two. Two patterns share the result: the
branch is taken when either fits. `match_text` spells a match out, and
`match_source` puts it in the outline.

```spec
term Position: integer, 0..3

define int_pattern_text(w: IntPattern) -> text
  = match w
      | AnyInt -> "_"
      | NameK  -> "k"
      | Is(m)  -> text(m)

define pattern_text(p: Pattern) -> text
  = match p
      | Any          -> "_"
      | NameL        -> "l"
      | NameR        -> "r"
      | IsDot        -> "Dot"
      | IsBox(w)     -> "Box(" ++ int_pattern_text(w) ++ ")"
      | IsPair(a, b) -> "Pair(" ++ pattern_text(a) ++ ", " ++ pattern_text(b) ++ ")"

define whole(top: Top) -> Pattern
  = match top
      | TopDot        -> IsDot
      | TopBox(w)     -> IsBox(w)
      | TopPair(a, b) -> IsPair(a, b)

define result_text(b: Result) -> text
  = match b
      | Fixed(m) -> "Box(" ++ text(m) ++ ")"
      | BoxK     -> "Box(k)"
      | GiveS    -> "s"
      | GiveL    -> "l"
      | GiveR    -> "r"
      | Trap     -> "Box(1 quot 0)"

define branch_text(branch: Branch) -> text
  = match branch
      | One(p, b)    -> " | " ++ pattern_text(whole(p)) ++ " -> " ++ result_text(b)
      | Two(p, q, b) -> " | " ++ pattern_text(whole(p)) ++ " | " ++ pattern_text(whole(q)) ++ " -> " ++ result_text(b)

-- The branches from position i on.
define branches_text(branches: Branches, i: Position) -> text
  = if i >= len(branches) then ""
    else branch_text(at(branches, i)) ++ branches_text(branches, i + 1)

define match_text(branches: Branches, last: Last) -> text
  = "match s" ++ branches_text(branches, 0)
    ++ (match last
          | NoElse  -> ""
          | Else(b) -> " | else -> " ++ result_text(b))

define outline(body: text) -> text
  = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\n"
    ++ "term Both: Two(Shape, Shape)\n"
    ++ "\n"
    ++ "requirement f(n: integer, s: Shape) -> Shape\n"
    ++ "  = let k = n in let l = s in let r = s in\n"
    ++ "    " ++ body ++ "\n"

requirement match_source(branches: Branches, last: Last) -> text
  = outline(match_text(branches, last))
```

```spec
example match_text([One(TopDot, Fixed(0)), One(TopBox(NameK), BoxK), One(TopPair(NameL, NameR), GiveR)], NoElse)
  = "match s | Dot -> Box(0) | Box(k) -> Box(k) | Pair(l, r) -> r"

example match_text([One(TopPair(IsBox(Is(0)), Any), GiveS), Two(TopDot, TopBox(AnyInt), Fixed(1))], Else(GiveL))
  = "match s | Pair(Box(0), _) -> s | Dot | Box(_) -> Box(1) | else -> l"

example match_text([One(TopPair(IsPair(NameL, IsDot), IsBox(NameK)), BoxK)], Else(Trap))
  = "match s | Pair(Pair(l, Dot), Box(k)) -> Box(k) | else -> Box(1 quot 0)"

example match_text([], Else(GiveS)) = "match s | else -> s"

example match_source([One(TopBox(Is(2)), GiveS)], Else(BoxK))
  = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\nterm Both: Two(Shape, Shape)\n\nrequirement f(n: integer, s: Shape) -> Shape\n  = let k = n in let l = s in let r = s in\n    match s | Box(2) -> s | else -> Box(k)\n"
```

## When a match is refused

The checker turns a `match` down unless all of this is so. These are
the rules a tree can break; the rest come at the end.

**No name is given twice in one pattern.**

**Patterns that share a branch name nothing.** The result could not
know which of them fitted.

**No pattern comes after a plain one for the same case.** A pattern is
plain when it looks inside nothing: the case alone, with a name or an
underscore for each value. A plain pattern fits every value of its case,
so a later pattern for that case could never be reached. This is the old
rule that a case may not have two branches. Nothing subtler is looked
for: the same literal twice is accepted, and so is an `else` that can
never be reached.

**Every case is covered.** Either the match ends with `else`, or every
case of the term has a plain pattern. A pattern that looks inside a
value, with a literal or with another case, does not count towards
covering its case, even when such patterns between them leave nothing
out.

```spec
term Kind: OfDot | OfBox | OfPair | OfNone

term Patterns: list of Pattern, 0..6 items
term Count:    integer, 0..7

define kind(p: Pattern) -> Kind
  = match p
      | IsDot        -> OfDot
      | IsBox(w)     -> OfBox
      | IsPair(a, b) -> OfPair
      | else         -> OfNone

-- How many times a pattern names k.
define times_k(p: Pattern) -> integer
  = match p
      | IsBox(w)     -> if w == NameK then 1 else 0
      | IsPair(a, b) -> times_k(a) + times_k(b)
      | else         -> 0

-- How many times a pattern names l, or r.
define times(p: Pattern, name: Pattern) -> integer
  = if p == name then 1
    else (match p
            | IsPair(a, b) -> times(a, name) + times(b, name)
            | else         -> 0)

define names_nothing(p: Pattern) -> bool
  = times_k(p) + times(p, NameL) + times(p, NameR) == 0

define names_once(p: Pattern) -> bool
  = times_k(p) <= 1 and times(p, NameL) <= 1 and times(p, NameR) <= 1

define takes_anything(p: Pattern) -> bool
  = p == Any or p == NameL or p == NameR

define plain(p: Pattern) -> bool
  = match p
      | IsDot        -> true
      | IsBox(w)     -> w == AnyInt or w == NameK
      | IsPair(a, b) -> takes_anything(a) and takes_anything(b)
      | else         -> false

define branch_sound(branch: Branch) -> bool
  = match branch
      | One(p, b)    -> names_once(whole(p))
      | Two(p, q, b) -> names_nothing(whole(p)) and names_nothing(whole(q))

define branches_sound(branches: Branches, i: Position) -> bool
  = i >= len(branches) or (branch_sound(at(branches, i)) and branches_sound(branches, i + 1))

-- The patterns of the branches from position i on, in the order written.
define patterns(branches: Branches, i: Position) -> list of Pattern
  = if i >= len(branches) then []
    else (match at(branches, i)
            | One(p, b)    -> [whole(p)]
            | Two(p, q, b) -> [whole(p), whole(q)])
         ++ patterns(branches, i + 1)

-- Whether a plain pattern of this kind is among those from position i up to stop.
define plain_among(found: Patterns, k: Kind, i: Count, stop: Count) -> bool
  = i < stop and i < len(found)
    and ((plain(at(found, i)) and kind(at(found, i)) == k) or plain_among(found, k, i + 1, stop))

-- Whether every pattern from position j on can be reached.
define in_order(found: Patterns, j: Count) -> bool
  = j >= len(found)
    or (not plain_among(found, kind(at(found, j)), 0, j) and in_order(found, j + 1))

define covered(found: Patterns, last: Last) -> bool
  = last != NoElse
    or (plain_among(found, OfDot, 0, 7) and plain_among(found, OfBox, 0, 7) and plain_among(found, OfPair, 0, 7))

define match_sound(branches: Branches, last: Last) -> bool
  = branches_sound(branches, 0)
    and in_order(patterns(branches, 0), 0)
    and covered(patterns(branches, 0), last)
```

## Which branch is taken

Branches are tried from the top, and the patterns of one branch from the
left. The first pattern that fits decides: its branch is taken and no
other is looked at. If none fits, the `else` is taken.

In the branch taken, each name in the pattern means the value it stood
for. Every other name keeps the meaning it had outside the `match`.
Only the result of the branch taken is worked out, so a fault in another
branch does not count.

A question is f asked with an Integer and a shape. The tool is given the
source that `match_source` gives, and asked for f of those two.

```spec
term ShapeValue: VDot | VBox(Size) | VPair(ShapeValue, ShapeValue)

term Outcome: Refused | Fault | Gives(ShapeValue)

-- What k, l and r mean.
term Names: Named(Size, ShapeValue, ShapeValue)

define int_fits(w: IntPattern, m: Size) -> bool
  = match w
      | AnyInt -> true
      | NameK  -> true
      | Is(v)  -> v == m

define fits(p: Pattern, v: ShapeValue) -> bool
  = match p
      | IsDot    -> v == VDot
      | IsBox(w) -> (match v
                       | VBox(m) -> int_fits(w, m)
                       | else    -> false)
      | IsPair(a, b)
          -> (match v
                | VPair(x, y) -> fits(a, x) and fits(b, y)
                | else        -> false)
      | else     -> true

-- What k means once p has fitted v, if it meant `before` until then.
define k_after(p: Pattern, v: ShapeValue, before: Size) -> Size
  = match p
      | IsBox(w) -> (match v
                       | VBox(m) -> if w == NameK then m else before
                       | else    -> before)
      | IsPair(a, b)
          -> (match v
                | VPair(x, y) -> k_after(a, x, k_after(b, y, before))
                | else        -> before)
      | else     -> before

-- The same for l or r, whichever `name` is.
define shape_after(p: Pattern, name: Pattern, v: ShapeValue, before: ShapeValue) -> ShapeValue
  = if p == name then v
    else (match p
            | IsPair(a, b)
                -> (match v
                      | VPair(x, y) -> shape_after(a, name, x, shape_after(b, name, y, before))
                      | else        -> before)
            | else -> before)

define after(p: Pattern, v: ShapeValue, names: Names) -> Names
  = match names
      | Named(k, l, r) -> Named(k_after(p, v, k), shape_after(p, NameL, v, l), shape_after(p, NameR, v, r))

define worth(b: Result, s: ShapeValue, names: Names) -> Outcome
  = match b
      | Fixed(m) -> Gives(VBox(m))
      | BoxK     -> (match names | Named(k, l, r) -> Gives(VBox(k)))
      | GiveS    -> Gives(s)
      | GiveL    -> (match names | Named(k, l, r) -> Gives(l))
      | GiveR    -> (match names | Named(k, l, r) -> Gives(r))
      | Trap     -> Fault

define otherwise(last: Last, s: ShapeValue, names: Names) -> Outcome
  = match last
      | NoElse  -> Refused   -- a sound match never gets here
      | Else(b) -> worth(b, s, names)

-- The answer of the branches from position i on.
define taken(branches: Branches, i: Position, last: Last, s: ShapeValue, names: Names) -> Outcome
  = if i >= len(branches) then otherwise(last, s, names)
    else (match at(branches, i)
            | One(p, b)
                -> if fits(whole(p), s) then worth(b, s, after(whole(p), s, names))
                   else taken(branches, i + 1, last, s, names)
            | Two(p, q, b)
                -> if fits(whole(p), s) or fits(whole(q), s) then worth(b, s, names)
                   else taken(branches, i + 1, last, s, names))

requirement match_outcome(branches: Branches, last: Last, n: Size, s: ShapeValue) -> Outcome
  = if not match_sound(branches, last) then Refused
    else taken(branches, 0, last, s, Named(n, s, s))
```

```spec
-- match s | Dot -> Box(0) | Box(k) -> Box(k) | Pair(l, r) -> r
-- The old kind of match: one plain branch for each case.
example match_outcome([One(TopDot, Fixed(0)), One(TopBox(NameK), BoxK), One(TopPair(NameL, NameR), GiveR)], NoElse, 3, VDot) = Gives(VBox(0))
example match_outcome([One(TopDot, Fixed(0)), One(TopBox(NameK), BoxK), One(TopPair(NameL, NameR), GiveR)], NoElse, 3, VBox(2)) = Gives(VBox(2))
example match_outcome([One(TopDot, Fixed(0)), One(TopBox(NameK), BoxK), One(TopPair(NameL, NameR), GiveR)], NoElse, 3, VPair(VDot, VBox(1))) = Gives(VBox(1))

-- match s | Box(_) -> Box(k) | Pair(_, l) -> l | else -> r
-- An underscore names nothing, so k is still n. A name not in the pattern keeps its meaning.
example match_outcome([One(TopBox(AnyInt), BoxK), One(TopPair(Any, NameL), GiveL)], Else(GiveR), 3, VBox(2)) = Gives(VBox(3))
example match_outcome([One(TopBox(AnyInt), BoxK), One(TopPair(Any, NameL), GiveL)], Else(GiveR), 3, VPair(VDot, VBox(1))) = Gives(VBox(1))
example match_outcome([One(TopBox(AnyInt), BoxK), One(TopPair(Any, NameL), GiveL)], Else(GiveR), 3, VDot) = Gives(VDot)

-- match s | Pair(_, _) -> r | else -> s
example match_outcome([One(TopPair(Any, Any), GiveR)], Else(GiveS), 3, VPair(VDot, VBox(1))) = Gives(VPair(VDot, VBox(1)))

-- match s | Box(0) -> Box(1) | Box(k) -> Box(k) | else -> s
-- A literal fits the value equal to it. Branches are tried from the top.
example match_outcome([One(TopBox(Is(0)), Fixed(1)), One(TopBox(NameK), BoxK)], Else(GiveS), 3, VBox(0)) = Gives(VBox(1))
example match_outcome([One(TopBox(Is(0)), Fixed(1)), One(TopBox(NameK), BoxK)], Else(GiveS), 3, VBox(2)) = Gives(VBox(2))
example match_outcome([One(TopBox(Is(0)), Fixed(1)), One(TopBox(NameK), BoxK)], Else(GiveS), 3, VDot) = Gives(VDot)

-- match s | Box(0) -> Box(1) | Box(0) -> Box(2) | else -> s
-- The same literal twice is accepted, and the second is never reached.
example match_outcome([One(TopBox(Is(0)), Fixed(1)), One(TopBox(Is(0)), Fixed(2))], Else(GiveS), 3, VBox(0)) = Gives(VBox(1))

-- match s | Pair(Pair(l, Dot), Box(k)) -> Box(k) | Pair(Box(k), r) -> r | else -> Box(k)
-- A case inside a case inside a case.
example match_outcome([One(TopPair(IsPair(NameL, IsDot), IsBox(NameK)), BoxK), One(TopPair(IsBox(NameK), NameR), GiveR)], Else(BoxK), 3, VPair(VPair(VBox(1), VDot), VBox(2))) = Gives(VBox(2))
example match_outcome([One(TopPair(IsPair(NameL, IsDot), IsBox(NameK)), BoxK), One(TopPair(IsBox(NameK), NameR), GiveR)], Else(BoxK), 3, VPair(VBox(1), VBox(2))) = Gives(VBox(2))
example match_outcome([One(TopPair(IsPair(NameL, IsDot), IsBox(NameK)), BoxK), One(TopPair(IsBox(NameK), NameR), GiveR)], Else(BoxK), 3, VPair(VPair(VBox(1), VBox(0)), VBox(2))) = Gives(VBox(3))

-- match s | Pair(Pair(l, Dot), Box(k)) -> l | else -> s
-- match s | Pair(Box(k), r) -> Box(k) | else -> s
example match_outcome([One(TopPair(IsPair(NameL, IsDot), IsBox(NameK)), GiveL)], Else(GiveS), 3, VPair(VPair(VBox(1), VDot), VBox(2))) = Gives(VBox(1))
example match_outcome([One(TopPair(IsBox(NameK), NameR), BoxK)], Else(GiveS), 3, VPair(VBox(1), VBox(2))) = Gives(VBox(1))

-- match s | Dot | Box(_) -> Box(1) | Pair(Dot, _) | Pair(_, Dot) -> Box(2) | else -> s
-- Patterns that share a branch.
example match_outcome([Two(TopDot, TopBox(AnyInt), Fixed(1)), Two(TopPair(IsDot, Any), TopPair(Any, IsDot), Fixed(2))], Else(GiveS), 3, VDot) = Gives(VBox(1))
example match_outcome([Two(TopDot, TopBox(AnyInt), Fixed(1)), Two(TopPair(IsDot, Any), TopPair(Any, IsDot), Fixed(2))], Else(GiveS), 3, VBox(0)) = Gives(VBox(1))
example match_outcome([Two(TopDot, TopBox(AnyInt), Fixed(1)), Two(TopPair(IsDot, Any), TopPair(Any, IsDot), Fixed(2))], Else(GiveS), 3, VPair(VBox(0), VDot)) = Gives(VBox(2))
example match_outcome([Two(TopDot, TopBox(AnyInt), Fixed(1)), Two(TopPair(IsDot, Any), TopPair(Any, IsDot), Fixed(2))], Else(GiveS), 3, VPair(VBox(0), VBox(0))) = Gives(VPair(VBox(0), VBox(0)))

-- match s | Dot | Box(k) -> s | else -> s
-- match s | Box(k) | Pair(Box(k), _) -> s | else -> s
-- Patterns that share a branch may not name anything, even the same name in both.
example match_outcome([Two(TopDot, TopBox(NameK), GiveS)], Else(GiveS), 3, VDot) = Refused
example match_outcome([Two(TopBox(NameK), TopPair(IsBox(NameK), Any), GiveS)], Else(GiveS), 3, VDot) = Refused

-- match s | Pair(l, l) -> s | else -> s
-- match s | Pair(Box(k), Box(k)) -> s | else -> s
-- match s | Pair(l, Pair(r, l)) -> s | else -> s
-- A name given twice in one pattern.
example match_outcome([One(TopPair(NameL, NameL), GiveS)], Else(GiveS), 3, VDot) = Refused
example match_outcome([One(TopPair(IsBox(NameK), IsBox(NameK)), GiveS)], Else(GiveS), 3, VDot) = Refused
example match_outcome([One(TopPair(NameL, IsPair(NameR, NameL)), GiveS)], Else(GiveS), 3, VDot) = Refused

-- match s | Dot -> s | Box(0) -> s | Pair(_, _) -> s
-- match s | Dot -> s | Box(0) | Box(_) -> Box(1) | Pair(_, _) -> s
-- A pattern that looks inside does not cover its case. A plain one after it does.
example match_outcome([One(TopDot, GiveS), One(TopBox(Is(0)), GiveS), One(TopPair(Any, Any), GiveS)], NoElse, 3, VDot) = Refused
example match_outcome([One(TopDot, GiveS), Two(TopBox(Is(0)), TopBox(AnyInt), Fixed(1)), One(TopPair(Any, Any), GiveS)], NoElse, 3, VBox(2)) = Gives(VBox(1))

-- match s | Dot | Box(_) -> s | Pair(Dot, _) | Pair(Box(_), _) -> s | Pair(Pair(_, _), _) -> s
-- Three patterns that between them leave no pair out still do not cover Pair.
example match_outcome([Two(TopDot, TopBox(AnyInt), GiveS), Two(TopPair(IsDot, Any), TopPair(IsBox(AnyInt), Any), GiveS), One(TopPair(IsPair(Any, Any), Any), GiveS)], NoElse, 3, VDot) = Refused

-- match s
-- match s | Dot -> s | Box(k) -> s
-- No branches at all, and a case with none.
example match_outcome([], NoElse, 3, VDot) = Refused
example match_outcome([One(TopDot, GiveS), One(TopBox(NameK), GiveS)], NoElse, 3, VDot) = Refused

-- match s | else -> Box(k)
example match_outcome([], Else(BoxK), 3, VDot) = Gives(VBox(3))

-- match s | Box(_) -> s | Box(0) -> s | else -> s
-- match s | Dot -> s | Dot -> s | else -> s
-- match s | Pair(l, _) -> s | Dot | Pair(Dot, _) -> s | else -> s
-- A pattern after a plain one for the same case can never be reached.
example match_outcome([One(TopBox(AnyInt), GiveS), One(TopBox(Is(0)), GiveS)], Else(GiveS), 3, VDot) = Refused
example match_outcome([One(TopDot, GiveS), One(TopDot, GiveS)], Else(GiveS), 3, VDot) = Refused
example match_outcome([One(TopPair(NameL, Any), GiveS), Two(TopDot, TopPair(IsDot, Any), GiveS)], Else(GiveS), 3, VDot) = Refused

-- match s | Pair(Dot, _) -> Box(1) | Pair(l, _) -> l | else -> s
-- The other way round is the usual way to write it.
example match_outcome([One(TopPair(IsDot, Any), Fixed(1)), One(TopPair(NameL, Any), GiveL)], Else(GiveS), 3, VPair(VDot, VDot)) = Gives(VBox(1))
example match_outcome([One(TopPair(IsDot, Any), Fixed(1)), One(TopPair(NameL, Any), GiveL)], Else(GiveS), 3, VPair(VBox(2), VDot)) = Gives(VBox(2))

-- match s | Dot -> s | Box(_) -> s | Pair(_, _) -> s | else -> Box(1 quot 0)
-- An else that can never be reached is accepted.
example match_outcome([One(TopDot, GiveS), One(TopBox(AnyInt), GiveS), One(TopPair(Any, Any), GiveS)], Else(Trap), 3, VBox(1)) = Gives(VBox(1))

-- match s | Dot -> Box(1 quot 0) | else -> s
-- Only the branch taken is worked out.
example match_outcome([One(TopDot, Trap)], Else(GiveS), 3, VBox(1)) = Gives(VBox(1))
example match_outcome([One(TopDot, Trap)], Else(GiveS), 3, VDot) = Fault
```

An `else` after branches that already cover every case changes nothing.

```spec
property for all branches: Branches, b: Result, n: Size, s: ShapeValue:
  match_outcome(branches, NoElse, n, s) != Refused implies
    match_outcome(branches, Else(b), n, s) == match_outcome(branches, NoElse, n, s)
```

## A let that takes a case apart

```
let PATTERN = VALUE else OTHERWISE in BODY
```

If the value fits the pattern, the answer is the body, with the names of
the pattern meaning what they stood for. If it does not fit, the answer
is what follows `else`, where those names have no new meaning. Only the
one taken is worked out.

The pattern is a case, with everything inside it that a pattern in a
`match` may have, and under the same rules. The `else` may be left out
only when the pattern cannot fail: it is plain, and its term has no
other case.

```
let Two(l, r) = pair in BODY
```

A `let` with a plain name is the `let` there always was, and takes no
`else`. Like an `if`, a `let` of either kind reaches as far right as it
can.

A `Taken` is the pattern and the value it is tried on. `Whole` tries a
pattern on s. `Halves` tries the pattern `Two(P, Q)` on the value
`Two(s, Box(n))`, whose term has one case. `let_text` spells the let
out, and `let_source` puts it in the same outline.

```spec
term Taken: Whole(Top) | Halves(Pattern, Pattern)

define let_text(taken: Taken, last: Last, body: Result) -> text
  = "let "
    ++ (match taken
          | Whole(p)     -> pattern_text(whole(p)) ++ " = s"
          | Halves(p, q) -> "Two(" ++ pattern_text(p) ++ ", " ++ pattern_text(q) ++ ") = Two(s, Box(n))")
    ++ (match last
          | NoElse  -> ""
          | Else(b) -> " else " ++ result_text(b))
    ++ " in " ++ result_text(body)

requirement let_source(taken: Taken, last: Last, body: Result) -> text
  = outline(let_text(taken, last, body))
```

```spec
example let_text(Whole(TopBox(NameK)), Else(GiveS), BoxK) = "let Box(k) = s else s in Box(k)"
example let_text(Whole(TopPair(IsBox(Is(1)), NameR)), Else(Fixed(0)), GiveR) = "let Pair(Box(1), r) = s else Box(0) in r"
example let_text(Whole(TopDot), NoElse, GiveS) = "let Dot = s in s"
example let_text(Halves(NameL, NameR), NoElse, GiveR) = "let Two(l, r) = Two(s, Box(n)) in r"
example let_text(Halves(IsDot, IsBox(NameK)), Else(Trap), BoxK) = "let Two(Dot, Box(k)) = Two(s, Box(n)) else Box(1 quot 0) in Box(k)"

example let_source(Whole(TopBox(NameK)), Else(GiveS), BoxK)
  = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\nterm Both: Two(Shape, Shape)\n\nrequirement f(n: integer, s: Shape) -> Shape\n  = let k = n in let l = s in let r = s in\n    let Box(k) = s else s in Box(k)\n"
```

The tool is given the source that `let_source` gives, and asked for f of
an Integer and a shape. In the definitions below a pair stands in for a
value of `Two`, since fitting it and naming its halves work the same
way.

```spec
define let_sound(taken: Taken, last: Last) -> bool
  = match taken
      | Whole(p)     -> names_once(whole(p)) and last != NoElse
      | Halves(p, q) -> names_once(IsPair(p, q)) and (last != NoElse or plain(IsPair(p, q)))

define let_pattern(taken: Taken) -> Pattern
  = match taken
      | Whole(p)     -> whole(p)
      | Halves(p, q) -> IsPair(p, q)

define let_value(taken: Taken, n: Size, s: ShapeValue) -> ShapeValue
  = match taken
      | Whole(p)     -> s
      | Halves(p, q) -> VPair(s, VBox(n))

define let_answer(p: Pattern, v: ShapeValue, last: Last, body: Result, s: ShapeValue, names: Names) -> Outcome
  = if fits(p, v) then worth(body, s, after(p, v, names))
    else otherwise(last, s, names)

requirement let_outcome(taken: Taken, last: Last, body: Result, n: Size, s: ShapeValue) -> Outcome
  = if not let_sound(taken, last) then Refused
    else let_answer(let_pattern(taken), let_value(taken, n, s), last, body, s, Named(n, s, s))
```

```spec
-- let Box(k) = s else s in Box(k)
example let_outcome(Whole(TopBox(NameK)), Else(GiveS), BoxK, 3, VBox(1)) = Gives(VBox(1))
example let_outcome(Whole(TopBox(NameK)), Else(GiveS), BoxK, 3, VDot) = Gives(VDot)

-- let Box(k) = s else Box(k) in s
-- After the else, k is what it was outside.
example let_outcome(Whole(TopBox(NameK)), Else(BoxK), GiveS, 3, VPair(VDot, VDot)) = Gives(VBox(3))

-- let Pair(Box(1), r) = s else Box(0) in r
-- Everything a pattern in a match may have.
example let_outcome(Whole(TopPair(IsBox(Is(1)), NameR)), Else(Fixed(0)), GiveR, 3, VPair(VBox(1), VDot)) = Gives(VDot)
example let_outcome(Whole(TopPair(IsBox(Is(1)), NameR)), Else(Fixed(0)), GiveR, 3, VPair(VBox(2), VDot)) = Gives(VBox(0))
example let_outcome(Whole(TopPair(IsBox(Is(1)), NameR)), Else(Fixed(0)), GiveR, 3, VBox(1)) = Gives(VBox(0))

-- let Dot = s else Box(1 quot 0) in s
-- let Dot = s else s in Box(1 quot 0)
-- Only the one taken is worked out.
example let_outcome(Whole(TopDot), Else(Trap), GiveS, 3, VDot) = Gives(VDot)
example let_outcome(Whole(TopDot), Else(Trap), GiveS, 3, VBox(1)) = Fault
example let_outcome(Whole(TopDot), Else(GiveS), Trap, 3, VBox(1)) = Gives(VBox(1))
example let_outcome(Whole(TopDot), Else(GiveS), Trap, 3, VDot) = Fault

-- let Box(k) = s in Box(k)
-- let Dot = s in s
-- Shape has other cases, so the else may not be left out.
example let_outcome(Whole(TopBox(NameK)), NoElse, BoxK, 3, VBox(1)) = Refused
example let_outcome(Whole(TopDot), NoElse, GiveS, 3, VDot) = Refused

-- let Two(l, r) = Two(s, Box(n)) in r
-- let Two(_, l) = Two(s, Box(n)) in l
-- Two is the only case of its term and the pattern is plain, so no else is needed.
example let_outcome(Halves(NameL, NameR), NoElse, GiveR, 3, VDot) = Gives(VBox(3))
example let_outcome(Halves(NameL, NameR), NoElse, GiveL, 3, VDot) = Gives(VDot)
example let_outcome(Halves(Any, NameL), NoElse, GiveL, 3, VDot) = Gives(VBox(3))

-- let Two(Dot, r) = Two(s, Box(n)) in r
-- let Two(Dot, Box(k)) = Two(s, Box(n)) else s in Box(k)
-- A pattern that looks inside can fail, so it needs the else.
example let_outcome(Halves(IsDot, NameR), NoElse, GiveR, 3, VDot) = Refused
example let_outcome(Halves(IsDot, IsBox(NameK)), Else(GiveS), BoxK, 2, VDot) = Gives(VBox(2))
example let_outcome(Halves(IsDot, IsBox(NameK)), Else(GiveS), BoxK, 2, VBox(1)) = Gives(VBox(1))

-- let Two(l, r) = Two(s, Box(n)) else Box(1 quot 0) in l
-- An else that can never be taken is accepted.
example let_outcome(Halves(NameL, NameR), Else(Trap), GiveL, 3, VDot) = Gives(VDot)

-- let Two(l, l) = Two(s, Box(n)) in l
-- let Pair(Box(k), Box(k)) = s else s in s
-- A name given twice.
example let_outcome(Halves(NameL, NameL), NoElse, GiveL, 3, VDot) = Refused
example let_outcome(Whole(TopPair(IsBox(NameK), IsBox(NameK))), Else(GiveS), GiveS, 3, VDot) = Refused
```

A `let` with an `else` says what a `match` of one branch and an `else`
says.

```spec
property for all p: Top, b: Result, other: Result, n: Size, s: ShapeValue:
  let_outcome(Whole(p), Else(other), b, n, s) == match_outcome([One(p, b)], Else(other), n, s)
```

## More that the checker decides

A tree cannot hold a pattern of the wrong type, or a branch that starts
with anything but a case, and some rules need other terms than Shape. So
those are listed one by one. Each `Trial` is a whole spec, which
`pattern_trial` spells out: three terms, and one definition that
differs. The tool is given it and asked only whether the checker accepts
it, which `pattern_accepted` says.

```
term Shape: Dot | Box(integer) | Pair(Shape, Shape)
term Mark: Flag(text, bool)
term Level: Height(f32)
```

The rules:

- A branch starts with a case of the term being taken apart: not an
  underscore, a name or a literal, which is what `else` is for.
- Inside it, each value's pattern is of that value's type: a literal of
  the same type, a case of the same term with a pattern for each of its
  values, no more and no fewer, a name or an underscore.
- A word with a capital letter that is no case is refused, where a name
  could go as much as anywhere.
- A literal may be an Integer, with or without a minus sign, a text, true or
  false. It may not be an f32 or a list.
- What a `match` takes apart is a value of a term with cases. A `match`
  on an Integer with literals for branches is refused.
- An underscore cannot be used as a value, be the name a `let` gives, or
  be a parameter. A name that starts with one can.
- A `let` with a plain name takes no `else`.
- The two ways out of a `let` with an `else` give the same type, and
  what it takes apart is a value of the pattern's term.
- An `else` is the last branch of a `match`.

```spec
term Trial:
  | TextAndBool
  | MinusOne
  | CoveredByPlain
  | NameWithUnderscore
  | LetInBranch
  | StartsWithUnderscore
  | StartsWithName
  | StartsWithLiteral
  | CaseForInt
  | IntForCase
  | TextForInt
  | CapitalName
  | FloatLiteral
  | ListLiteral
  | TooManyValues
  | TooFewValues
  | ValuesForNone
  | CaseOfAnotherTerm
  | MatchOnInt
  | UnderscoreAsValue
  | LetUnderscore
  | ParameterUnderscore
  | NameWithElse
  | ElseOfAnotherType
  | LetOnInt
  | ElseNotLast

define trial_line(trial: Trial) -> text
  = match trial
      | TextAndBool          -> "define h(m: Mark) -> integer = match m | Flag(\"a\", true) -> 1 | Flag(_, false) -> 2 | Flag(_, _) -> 3"
      | MinusOne             -> "define h(s: Shape) -> integer = match s | Box(-1) -> 1 | else -> 2"
      | CoveredByPlain       -> "define h(m: Mark) -> integer = match m | Flag(\"a\", _) -> 1 | Flag(_, _) -> 2"
      | NameWithUnderscore   -> "define h(s: Shape) -> integer = match s | Box(_k) -> _k | else -> 2"
      | LetInBranch          -> "define h(s: Shape) -> integer = match s | Pair(l, _) -> let Box(k) = l else 1 in k | else -> 2"
      | StartsWithUnderscore -> "define h(s: Shape) -> integer = match s | _ -> 1 | else -> 2"
      | StartsWithName       -> "define h(s: Shape) -> integer = match s | t -> 1 | else -> 2"
      | StartsWithLiteral    -> "define h(s: Shape) -> integer = match s | 0 -> 1 | else -> 2"
      | CaseForInt           -> "define h(s: Shape) -> integer = match s | Box(Dot) -> 1 | else -> 2"
      | IntForCase           -> "define h(s: Shape) -> integer = match s | Pair(0, _) -> 1 | else -> 2"
      | TextForInt           -> "define h(s: Shape) -> integer = match s | Box(\"a\") -> 1 | else -> 2"
      | CapitalName          -> "define h(s: Shape) -> integer = match s | Box(K) -> K | else -> 2"
      | FloatLiteral         -> "define h(v: Level) -> integer = match v | Height(1.5) -> 1 | else -> 2"
      | ListLiteral          -> "define h(s: Shape) -> integer = match s | Box([]) -> 1 | else -> 2"
      | TooManyValues        -> "define h(s: Shape) -> integer = match s | Box(_, _) -> 1 | else -> 2"
      | TooFewValues         -> "define h(s: Shape) -> integer = match s | Pair(_) -> 1 | else -> 2"
      | ValuesForNone        -> "define h(s: Shape) -> integer = match s | Dot(_) -> 1 | else -> 2"
      | CaseOfAnotherTerm    -> "define h(s: Shape) -> integer = match s | Pair(Flag(_, _), _) -> 1 | else -> 2"
      | MatchOnInt           -> "define h(i: integer) -> integer = match i | 0 -> 1 | else -> 2"
      | UnderscoreAsValue    -> "define h(s: Shape) -> Shape = match s | Box(_) -> _ | else -> s"
      | LetUnderscore        -> "define h(i: integer) -> integer = let _ = i in 2"
      | ParameterUnderscore  -> "define h(_: integer) -> integer = 2"
      | NameWithElse         -> "define h(s: Shape) -> integer = let t = s else 1 in 2"
      | ElseOfAnotherType    -> "define h(s: Shape) -> integer = let Box(k) = s else \"a\" in k"
      | LetOnInt             -> "define h(i: integer) -> integer = let Box(k) = i else 1 in k"
      | ElseNotLast          -> "define h(s: Shape) -> integer = match s | else -> 1 | Dot -> 2"

requirement pattern_trial(trial: Trial) -> text
  = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\n"
    ++ "term Mark: Flag(text, bool)\n"
    ++ "term Level: Height(f32)\n"
    ++ trial_line(trial) ++ "\n"

requirement pattern_accepted(trial: Trial) -> bool
  = match trial
      | TextAndBool        -> true
      | MinusOne           -> true
      | CoveredByPlain     -> true
      | NameWithUnderscore -> true
      | LetInBranch        -> true
      | else               -> false
```

```spec
example pattern_trial(MinusOne)
  = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\nterm Mark: Flag(text, bool)\nterm Level: Height(f32)\ndefine h(s: Shape) -> integer = match s | Box(-1) -> 1 | else -> 2\n"

example pattern_accepted(TextAndBool) = true
example pattern_accepted(NameWithUnderscore) = true
example pattern_accepted(StartsWithUnderscore) = false
example pattern_accepted(CaseForInt) = false
example pattern_accepted(CapitalName) = false
example pattern_accepted(FloatLiteral) = false
example pattern_accepted(TooManyValues) = false
example pattern_accepted(MatchOnInt) = false
example pattern_accepted(UnderscoreAsValue) = false
example pattern_accepted(LetUnderscore) = false
example pattern_accepted(NameWithElse) = false
example pattern_accepted(ElseNotLast) = false
```

## Not checked

- Which branch is taken when a literal is a text, true, false or below
  zero. Only that the checker accepts them. They fit the value equal to
  them, as an Integer does.
- A `match` or a `let` on anything but a name or a case just built, and
  one inside another beyond the single trial above. A `match` inside a
  branch still needs parentheses.
- More than two patterns sharing a branch. Any number may.
- Terms other than the three here, and patterns deeper than three cases.
- That an underscore is refused in every other place a name can go: a
  requirement's own name, a term, a variable of a property.
- What the checker says when it refuses. Only that it does.

## Open questions

- [x] How is a case told from a name inside a pattern? By its capital letter. A word with one must be a case, so a mistyped case is refused and never quietly becomes a name that fits everything. This means a name given by a pattern can no longer start with a capital.
- [x] May a branch start with an underscore or a name? No. That is what `else` is for, and there stays one way to write it.
- [x] May a match take apart an Integer, a text or a bool, with literals for branches? No. Its value is still of a term with cases; literals go inside a case.
- [x] Which literals may a pattern hold? Ints, texts, true and false. Not f32s, since two f32s are seldom meant to be exactly equal, and not lists.
- [x] May patterns that share a branch name values? No, none of them, not even the same names in each.
- [x] May a name be given twice in one pattern, to ask that two values be equal? No. It is refused.
- [x] When does a match cover every case? When it ends with `else`, or each case has a plain pattern: one that looks inside nothing. Patterns that look inside never count, even when between them they leave nothing out.
- [x] Is a branch that can never be reached refused? Only in the one plain way: a pattern after a plain pattern for the same case. That keeps the old rule against two branches for a case. Subtler ones, and an `else` nothing reaches, are accepted.
- [x] Is an underscore still a name? No, nowhere. A longer name may start with one.
- [x] What may the pattern of a `let` be? A case, with everything that a pattern in a `match` may hold inside.
- [x] Must a `let` that takes a case apart have an `else`? Yes, unless the pattern cannot fail: it is plain and its term has that one case.
- [x] Is an `else` on a `let` whose pattern cannot fail refused? No. It is accepted and never taken.
- [x] Do the names of the pattern mean anything after the `else`? No. They keep whatever meaning they had outside.
