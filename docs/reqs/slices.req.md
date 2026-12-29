# Slices

A slice is a run of neighbouring characters of a text, or of
neighbouring items of a list. It is written as a function of three
arguments:

```
slice(x, from, to)
```

The answer holds the positions from `from` up to, but not including,
`to`. Positions count from zero, as they do for `char_at` and `at`, so
`slice("hello", 1, 3)` is "el" and `slice(x, 0, len(x))` is all of x.

This file gives a small spec that uses slices and a question to put to
it, and says what the answer is. Everything from the source text to the
answer is the tool's real code: the tokenizer, the parser, the checker
and the evaluator.

## A spec as a tree

Every spec here is one requirement, with its result type and its body
left open:

```
requirement f(t: text, l: list of integer, i: integer, j: integer) -> RESULT
  = BODY
```

A `Body` is an expression that gives an Integer, a text or a list of Integers,
and RESULT follows from which. The three kinds of expression are three
terms, so a tree can only be built with the right kind in each place.
What the checker makes of the wrong kind comes later, under
[What the checker accepts](#what-the-checker-accepts).

```spec
term Small:   integer, 0..5
term Letters: text, 0..3 chars of "ab"

term IntExpr:
  | Lit(Small)
  | I
  | J
  | Plus(IntExpr, IntExpr)
  | TextLen(TextExpr)
  | ListLen(ListExpr)

term TextExpr:
  | T
  | Quoted(Letters)
  | TextSlice(TextExpr, IntExpr, IntExpr)
  | TextJoin(TextExpr, TextExpr)

term Elements: list of IntExpr, 0..2 items

term ListExpr:
  | L
  | Items(Elements)
  | ListSlice(ListExpr, IntExpr, IntExpr)
  | ListJoin(ListExpr, ListExpr)

term Body: GiveInt(IntExpr) | GiveText(TextExpr) | GiveList(ListExpr)
```

Each kind of expression stands for a fixed piece of source, which
`slice_source` spells out. A sum or a join is always in parentheses,
since how operators bind is the business of the expressions file.

```spec
term Position: integer, 0..2

define int_text(e: IntExpr) -> text
  = match e
      | Lit(v)     -> text(v)
      | I          -> "i"
      | J          -> "j"
      | Plus(a, b) -> "(" ++ int_text(a) ++ " + " ++ int_text(b) ++ ")"
      | TextLen(x) -> "len(" ++ text_text(x) ++ ")"
      | ListLen(x) -> "len(" ++ list_text(x) ++ ")"

define text_text(e: TextExpr) -> text
  = match e
      | T                  -> "t"
      | Quoted(w)          -> "\"" ++ w ++ "\""
      | TextSlice(x, a, b) -> "slice(" ++ text_text(x) ++ ", " ++ int_text(a) ++ ", " ++ int_text(b) ++ ")"
      | TextJoin(x, y)     -> "(" ++ text_text(x) ++ " ++ " ++ text_text(y) ++ ")"

-- The items from position p on, with ", " between them.
define items_text(items: Elements, p: Position) -> text
  = if p >= len(items) then ""
    else int_text(at(items, p))
         ++ (if p + 1 < len(items) then ", " else "")
         ++ items_text(items, p + 1)

define list_text(e: ListExpr) -> text
  = match e
      | L                  -> "l"
      | Items(items)       -> "[" ++ items_text(items, 0) ++ "]"
      | ListSlice(x, a, b) -> "slice(" ++ list_text(x) ++ ", " ++ int_text(a) ++ ", " ++ int_text(b) ++ ")"
      | ListJoin(x, y)     -> "(" ++ list_text(x) ++ " ++ " ++ list_text(y) ++ ")"

define result_type(body: Body) -> text
  = match body
      | GiveInt(e)  -> "integer"
      | GiveText(e) -> "text"
      | GiveList(e) -> "list of integer"

define body_text(body: Body) -> text
  = match body
      | GiveInt(e)  -> int_text(e)
      | GiveText(e) -> text_text(e)
      | GiveList(e) -> list_text(e)

requirement slice_source(body: Body) -> text
  = "requirement f(t: text, l: list of integer, i: integer, j: integer) -> " ++ result_type(body) ++ "\n"
    ++ "  = " ++ body_text(body) ++ "\n"
```

```spec
example slice_source(GiveText(TextSlice(T, I, J)))
  = "requirement f(t: text, l: list of integer, i: integer, j: integer) -> text\n  = slice(t, i, j)\n"

example slice_source(GiveList(ListSlice(Items([Lit(4), I]), Lit(0), Lit(1))))
  = "requirement f(t: text, l: list of integer, i: integer, j: integer) -> list of integer\n  = slice([4, i], 0, 1)\n"

example slice_source(GiveInt(TextLen(TextSlice(TextJoin(T, Quoted("ab")), Lit(1), Plus(I, Lit(2))))))
  = "requirement f(t: text, l: list of integer, i: integer, j: integer) -> integer\n  = len(slice((t ++ \"ab\"), 1, (i + 2)))\n"

example slice_source(GiveList(ListJoin(L, ListSlice(L, Lit(0), ListLen(L)))))
  = "requirement f(t: text, l: list of integer, i: integer, j: integer) -> list of integer\n  = (l ++ slice(l, 0, len(l)))\n"
```

## The answer to a question

A question is f asked with a text, a list and two Integers. The tool is
given the source that `slice_source` gives for the body, and asked for f
of those four arguments. Every such spec is sound and every argument
satisfies its type, so the answer is either a value or a fault.

```spec
term Sample:  text, 0..4 chars of "ab"
term Digit:   integer, 0..9
term Numbers: list of Digit, 0..3 items
term Place:   integer, -1..5

term Value: Number(integer) | Wording(text) | Listing(list of integer)

term Outcome: Fault | Gives(Value)
```

The rules:

- A slice of a text is a text, and a slice of a list is a list of the
  same kind of item.
- `slice(x, from, to)` holds the characters or items of x at the
  positions from, from + 1 and so on up to to - 1, in order. It is
  to - from long.
- When from and to are the same the slice is empty. That is so even at
  the very end of x, where from and to are both the length of x.
- A slice that asks for what is not there is a fault: from below zero,
  to above the length of x, or from above to. Nothing is cut down to
  fit.
- A fault anywhere in an expression is a fault of the whole.

The definitions below work an answer out in two passes. `int_wrong`,
`text_wrong` and `list_wrong` say whether an expression meets a fault.
`int_worth`, `text_worth` and `list_worth` give its value when it does
not. The four arguments travel together as a `Question`.

`text_between` and `list_between` are a slice said the long way, one
position at a time. `misses` is the whole of the rule for a fault.

```spec
term Question: Asked(Sample, Numbers, Place, Place)

term Reach: integer, -400..400
term Long:  text, 0..64 chars of "ab"
term Row:   list of integer, 0..64 items

define misses(from: Reach, to: Reach, length: Reach) -> bool
  = from < 0 or to > length or from > to

define text_between(x: Long, from: Reach, to: Reach) -> text
  = if misses(from, to, len(x)) or from == to then ""
    else char_at(x, from) ++ text_between(x, from + 1, to)

define list_between(x: Row, from: Reach, to: Reach) -> list of integer
  = if misses(from, to, len(x)) or from == to then []
    else [at(x, from)] ++ list_between(x, from + 1, to)

define int_wrong(e: IntExpr, q: Question) -> bool
  = match e
      | Plus(a, b) -> int_wrong(a, q) or int_wrong(b, q)
      | TextLen(x) -> text_wrong(x, q)
      | ListLen(x) -> list_wrong(x, q)
      | else       -> false

define int_worth(e: IntExpr, q: Question) -> integer
  = match e
      | Lit(v)     -> v
      | I          -> (match q | Asked(t, l, i, j) -> i)
      | J          -> (match q | Asked(t, l, i, j) -> j)
      | Plus(a, b) -> int_worth(a, q) + int_worth(b, q)
      | TextLen(x) -> len(text_worth(x, q))
      | ListLen(x) -> len(list_worth(x, q))

define text_wrong(e: TextExpr, q: Question) -> bool
  = match e
      | TextSlice(x, a, b)
          -> text_wrong(x, q) or int_wrong(a, q) or int_wrong(b, q)
             or misses(int_worth(a, q), int_worth(b, q), len(text_worth(x, q)))
      | TextJoin(x, y) -> text_wrong(x, q) or text_wrong(y, q)
      | else           -> false

define text_worth(e: TextExpr, q: Question) -> text
  = match e
      | T                  -> (match q | Asked(t, l, i, j) -> t)
      | Quoted(w)          -> w
      | TextSlice(x, a, b) -> text_between(text_worth(x, q), int_worth(a, q), int_worth(b, q))
      | TextJoin(x, y)     -> text_worth(x, q) ++ text_worth(y, q)

define items_wrong(items: Elements, p: Position, q: Question) -> bool
  = p < len(items) and (int_wrong(at(items, p), q) or items_wrong(items, p + 1, q))

define items_worth(items: Elements, p: Position, q: Question) -> list of integer
  = if p >= len(items) then []
    else [int_worth(at(items, p), q)] ++ items_worth(items, p + 1, q)

define list_wrong(e: ListExpr, q: Question) -> bool
  = match e
      | L            -> false
      | Items(items) -> items_wrong(items, 0, q)
      | ListSlice(x, a, b)
          -> list_wrong(x, q) or int_wrong(a, q) or int_wrong(b, q)
             or misses(int_worth(a, q), int_worth(b, q), len(list_worth(x, q)))
      | ListJoin(x, y) -> list_wrong(x, q) or list_wrong(y, q)

define list_worth(e: ListExpr, q: Question) -> list of integer
  = match e
      | L                  -> (match q | Asked(t, l, i, j) -> l)
      | Items(items)       -> items_worth(items, 0, q)
      | ListSlice(x, a, b) -> list_between(list_worth(x, q), int_worth(a, q), int_worth(b, q))
      | ListJoin(x, y)     -> list_worth(x, q) ++ list_worth(y, q)

define answer(body: Body, q: Question) -> Outcome
  = match body
      | GiveInt(e)  -> if int_wrong(e, q) then Fault else Gives(Number(int_worth(e, q)))
      | GiveText(e) -> if text_wrong(e, q) then Fault else Gives(Wording(text_worth(e, q)))
      | GiveList(e) -> if list_wrong(e, q) then Fault else Gives(Listing(list_worth(e, q)))

requirement slice_outcome(body: Body, t: Sample, l: Numbers, i: Place, j: Place) -> Outcome
  = answer(body, Asked(t, l, i, j))
```

## Examples: slice_outcome

The middle of a text, and of a list.

| body | t | l | i | j | result |
|---|---|---|---|---|---|
| GiveText(TextSlice(T, I, J)) | "abba" | [] | 1 | 3 | Gives(Wording("bb")) |
| GiveText(TextSlice(T, I, J)) | "abba" | [] | 0 | 1 | Gives(Wording("a")) |
| GiveList(ListSlice(L, I, J)) | "" | [7, 8, 9] | 1 | 3 | Gives(Listing([8, 9])) |
| GiveList(ListSlice(L, I, J)) | "" | [7, 8, 9] | 0 | 2 | Gives(Listing([7, 8])) |

All of it, and none of it. An empty slice may sit anywhere from the
start to the very end.

| body | t | l | i | j | result |
|---|---|---|---|---|---|
| GiveText(TextSlice(T, Lit(0), TextLen(T))) | "abba" | [] | 0 | 0 | Gives(Wording("abba")) |
| GiveText(TextSlice(T, I, J)) | "abba" | [] | 2 | 2 | Gives(Wording("")) |
| GiveText(TextSlice(T, I, J)) | "abba" | [] | 4 | 4 | Gives(Wording("")) |
| GiveText(TextSlice(T, I, J)) | "" | [] | 0 | 0 | Gives(Wording("")) |
| GiveList(ListSlice(L, I, J)) | "" | [7, 8, 9] | 3 | 3 | Gives(Listing([])) |
| GiveList(ListSlice(Items([]), Lit(0), Lit(0))) | "" | [] | 0 | 0 | Gives(Listing([])) |

Asking for what is not there. Nothing is cut down to fit.

| body | t | l | i | j | result |
|---|---|---|---|---|---|
| GiveText(TextSlice(T, I, J)) | "abba" | [] | 2 | 5 | Fault |
| GiveText(TextSlice(T, I, J)) | "abba" | [] | -1 | 2 | Fault |
| GiveText(TextSlice(T, I, J)) | "abba" | [] | 3 | 2 | Fault |
| GiveText(TextSlice(T, I, J)) | "abba" | [] | 5 | 5 | Fault |
| GiveText(TextSlice(T, I, J)) | "" | [] | 0 | 1 | Fault |
| GiveList(ListSlice(L, I, J)) | "" | [7, 8, 9] | 2 | 4 | Fault |
| GiveList(ListSlice(L, I, J)) | "" | [7, 8, 9] | -1 | -1 | Fault |

A slice of a slice counts from the start of the inner one. A fault
inside is a fault of the whole, whatever is done with it.

| body | t | l | i | j | result |
|---|---|---|---|---|---|
| GiveText(TextSlice(TextSlice(T, Lit(1), Lit(4)), Lit(1), Lit(2))) | "abba" | [] | 0 | 0 | Gives(Wording("b")) |
| GiveText(TextSlice(TextSlice(T, Lit(1), Lit(4)), Lit(1), Lit(4))) | "abba" | [] | 0 | 0 | Fault |
| GiveInt(TextLen(TextSlice(T, I, J))) | "abba" | [] | 1 | 4 | Gives(Number(3)) |
| GiveInt(TextLen(TextSlice(T, I, J))) | "abba" | [] | 1 | 5 | Fault |
| GiveList(Items([ListLen(ListSlice(L, I, J))])) | "" | [7] | 0 | 2 | Fault |
| GiveText(TextJoin(TextSlice(T, Lit(2), TextLen(T)), TextSlice(T, Lit(0), Lit(2)))) | "abba" | [] | 0 | 0 | Gives(Wording("baab")) |
| GiveText(TextSlice(TextJoin(T, Quoted("ab")), I, J)) | "b" | [] | 0 | 3 | Gives(Wording("bab")) |
| GiveList(ListSlice(ListJoin(L, Items([I, Lit(5)])), Lit(1), Lit(3))) | "" | [7, 8] | 2 | 0 | Gives(Listing([8, 2])) |

## What always holds

A slice from zero to the length is the whole value.

```spec
property for all t: Sample:
  slice_outcome(GiveText(TextSlice(T, Lit(0), TextLen(T))), t, [], 0, 0) == Gives(Wording(t))

property for all l: Numbers:
  slice_outcome(GiveList(ListSlice(L, Lit(0), ListLen(L))), "", l, 0, 0) == Gives(Listing(l))
```

A slice is a fault exactly when it asks for what is not there, and
otherwise it is to - from long.

```spec
property for all t: Sample, i: Place, j: Place:
  (slice_outcome(GiveText(TextSlice(T, I, J)), t, [], i, j) == Fault)
  == (i < 0 or j > len(t) or i > j)

property for all l: Numbers, i: Place, j: Place:
  (slice_outcome(GiveList(ListSlice(L, I, J)), "", l, i, j) == Fault)
  == (i < 0 or j > len(l) or i > j)

property for all t: Sample, i: Place, j: Place:
  slice_outcome(GiveInt(TextLen(TextSlice(T, I, J))), t, [], i, j) == Fault
  or slice_outcome(GiveInt(TextLen(TextSlice(T, I, J))), t, [], i, j) == Gives(Number(j - i))

property for all l: Numbers, i: Place, j: Place:
  slice_outcome(GiveInt(ListLen(ListSlice(L, I, J))), "", l, i, j) == Fault
  or slice_outcome(GiveInt(ListLen(ListSlice(L, I, J))), "", l, i, j) == Gives(Number(j - i))
```

A value cut in two at any place and joined again is the value. A slice
one long holds what `char_at` gives, or what `at` gives.

```spec
property for all t: Sample, i: Place:
  (0 <= i and i <= len(t)) implies
    slice_outcome(GiveText(TextJoin(TextSlice(T, Lit(0), I), TextSlice(T, I, TextLen(T)))), t, [], i, 0)
    == Gives(Wording(t))

property for all l: Numbers, i: Place:
  (0 <= i and i <= len(l)) implies
    slice_outcome(GiveList(ListJoin(ListSlice(L, Lit(0), I), ListSlice(L, I, ListLen(L)))), "", l, i, 0)
    == Gives(Listing(l))

property for all t: Sample, i: Place:
  (0 <= i and i < len(t)) implies
    slice_outcome(GiveText(TextSlice(T, I, Plus(I, Lit(1)))), t, [], i, 0) == Gives(Wording(char_at(t, i)))

property for all l: Numbers, i: Place:
  (0 <= i and i < len(l)) implies
    slice_outcome(GiveList(ListSlice(L, I, Plus(I, Lit(1)))), "", l, i, 0) == Gives(Listing([at(l, i)]))
```

## What the checker accepts

The trees above cannot hold a slice of the wrong kind of thing, so those
are listed one by one. Each `Trial` is a spec of one or two lines, which
`slice_trial` spells out, and `slice_accepted` says whether the checker
accepts it. The tool is given those lines as a whole spec and asked only
whether it is one.

The rules:

- A slice takes exactly three arguments.
- The first is a text or a list. A text term or a list term will do, and
  so will a list of lists.
- The second and third are Integers. An f32 is not, even a whole one.
- The result has the type of the first argument, without the limits of
  its term: a slice of a text is a text, never a list of characters.
- The items of an empty list have no type yet, so a slice of `[]` fits
  any list.
- The name is taken, like that of every built-in function. A spec may
  not define a requirement called slice.

```spec
term Trial:
  | OfText
  | OfList
  | OfLists
  | OfTextTerm
  | OfListTerm
  | OfNothing
  | OfInt
  | OfBool
  | TwoArguments
  | FourArguments
  | FloatPlace
  | TextPlace
  | TextAsList
  | ListAsText
  | ItemsOfAnotherKind
  | NameTaken

requirement slice_trial(trial: Trial) -> text
  = match trial
      | OfText        -> "define h(t: text) -> text = slice(t, 0, 1)\n"
      | OfList        -> "define h(l: list of integer) -> list of integer = slice(l, 0, 1)\n"
      | OfLists       -> "define h(l: list of list of text) -> list of list of text = slice(l, 0, 1)\n"
      | OfTextTerm    -> "term Word: text, 1..3 chars\ndefine h(w: Word) -> text = slice(w, 0, 1)\n"
      | OfListTerm    -> "term Row: list of bool, 1..3 items\ndefine h(r: Row) -> list of bool = slice(r, 0, 1)\n"
      | OfNothing     -> "define h(i: integer) -> list of text = slice([], 0, i)\n"
      | OfInt         -> "define h(i: integer) -> integer = slice(i, 0, 1)\n"
      | OfBool        -> "define h(c: bool) -> bool = slice(c, 0, 1)\n"
      | TwoArguments  -> "define h(t: text) -> text = slice(t, 0)\n"
      | FourArguments -> "define h(t: text) -> text = slice(t, 0, 1, 2)\n"
      | FloatPlace    -> "define h(t: text) -> text = slice(t, 0.0, 1)\n"
      | TextPlace     -> "define h(t: text) -> text = slice(t, 0, \"1\")\n"
      | TextAsList    -> "define h(t: text) -> list of text = slice(t, 0, 1)\n"
      | ListAsText    -> "define h(l: list of text) -> text = slice(l, 0, 1)\n"
      | ItemsOfAnotherKind -> "define h(l: list of integer) -> list of text = slice(l, 0, 1)\n"
      | NameTaken     -> "define slice(t: text) -> text = t\n"

requirement slice_accepted(trial: Trial) -> bool
  = match trial
      | OfText     -> true
      | OfList     -> true
      | OfLists    -> true
      | OfTextTerm -> true
      | OfListTerm -> true
      | OfNothing  -> true
      | else       -> false
```

## Examples: slice_accepted

| trial | result |
|---|---|
| OfText | true |
| OfLists | true |
| OfNothing | true |
| OfInt | false |
| TwoArguments | false |
| FloatPlace | false |
| TextAsList | false |
| ItemsOfAnotherKind | false |
| NameTaken | false |

## Not checked

- That positions count characters and not bytes. The texts here hold
  only the letters a and b. A slice counts as `len` and `char_at` do.
- Slices of lists of anything but Integers, beyond the checker accepting
  them.
- Positions too large for the trees here to hold. Any Integer that is not a
  position of the value is a fault, however large.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] Is a slice a function or new syntax? A function of three arguments, like `char_at` and `at`. Nothing is added to the tokenizer or to how operators bind.
- [x] Is the end position part of the slice? No. The slice stops just before it, so its length is to - from and two slices that share a position meet without overlapping.
- [x] Is a slice that reaches past the end cut down to fit? No. It is a fault, as asking `char_at` for a place that is not there is.
- [x] Is from above to an empty slice? No, a fault.
- [x] Is an empty slice at the very end allowed? Yes. From and to may both be the length.
- [x] May positions be counted back from the end with negative numbers? No. A negative position is a fault.
- [x] What type has a slice of a text term or a list term? Plain text, or a plain list of the same items. The limits of the term do not carry over.
