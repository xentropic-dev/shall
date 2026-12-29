# Preconditions

Some definitions only mean something for some of their inputs: the
character at a position needs the position to be there, and a
subtraction that must not go below zero needs its second number to be
the smaller. A definition may say so, with the word where and a
condition between its result type and its `=`:

```
define NAME(PARAMETERS) -> TYPE where CONDITION = EXPRESSION

define digit_at(digits: text, place: integer) -> integer
  where 0 <= place and place < len(digits)
  = code(char_at(digits, place)) - code("0")
```

A call that breaks the condition is a fault, there and then, whatever
the body would have given. This file gives a small spec with a condition
and a question to put to it, and says what the answer is. Everything
from the source text to the answer is the tool's real code: the
tokenizer, the parser, the checker and the evaluator.

## A spec as a tree

Every spec here has the same outline, with two parts left open:

```
define g(a: integer, b: integer) -> integer where CONDITION
  = a - b

requirement f(a: integer, b: integer) -> integer
  = BODY
```

The condition is about g's own a and b. The body is f's, and may call g
with whatever it likes.

```spec
term Small: integer, 0..3

term Operand: Lit(Small) | A | B

term Condition:
  | Always
  | Less(Operand, Operand)
  | Divides(Operand, Operand)
  | Both(Condition, Condition)
  | Either(Condition, Condition)

term IntExpr:
  | Num(Small)
  | GivenA
  | GivenB
  | Plus(IntExpr, IntExpr)
  | CallG(IntExpr, IntExpr)
  | Pick(IntExpr, IntExpr, IntExpr, IntExpr)
```

`Divides` asks whether its first operand divides its second, and is
there because it is a fault when the first is zero. `Pick` compares its
first two parts and gives the third if the first is less, the fourth if
not. Each stands for a fixed piece of source, which `guard_source`
spells out.

```spec
define operand_text(o: Operand) -> text
  = match o
      | Lit(v) -> text(v)
      | A      -> "a"
      | B      -> "b"

define condition_text(c: Condition) -> text
  = match c
      | Always        -> "true"
      | Less(x, y)    -> operand_text(x) ++ " < " ++ operand_text(y)
      | Divides(x, y) -> operand_text(y) ++ " rem " ++ operand_text(x) ++ " == 0"
      | Both(c1, c2)   -> "(" ++ condition_text(c1) ++ " and " ++ condition_text(c2) ++ ")"
      | Either(c1, c2) -> "(" ++ condition_text(c1) ++ " or " ++ condition_text(c2) ++ ")"

define int_text(e: IntExpr) -> text
  = match e
      | Num(v)      -> text(v)
      | GivenA      -> "a"
      | GivenB      -> "b"
      | Plus(x, y)  -> "(" ++ int_text(x) ++ " + " ++ int_text(y) ++ ")"
      | CallG(x, y) -> "g(" ++ int_text(x) ++ ", " ++ int_text(y) ++ ")"
      | Pick(x, y, p, q)
          -> "(if " ++ int_text(x) ++ " < " ++ int_text(y) ++ " then " ++ int_text(p) ++ " else " ++ int_text(q) ++ ")"

requirement guard_source(condition: Condition, body: IntExpr) -> text
  = "define g(a: integer, b: integer) -> integer where " ++ condition_text(condition) ++ "\n"
    ++ "  = a - b\n"
    ++ "\n"
    ++ "requirement f(a: integer, b: integer) -> integer\n"
    ++ "  = " ++ int_text(body) ++ "\n"
```

```spec
example guard_source(Less(B, A), CallG(GivenA, GivenB))
  = "define g(a: integer, b: integer) -> integer where b < a\n  = a - b\n\nrequirement f(a: integer, b: integer) -> integer\n  = g(a, b)\n"

example guard_source(Both(Less(Lit(0), A), Divides(A, B)), Pick(GivenB, GivenA, CallG(GivenA, Num(1)), Plus(GivenA, Num(2))))
  = "define g(a: integer, b: integer) -> integer where (0 < a and b rem a == 0)\n  = a - b\n\nrequirement f(a: integer, b: integer) -> integer\n  = (if b < a then g(a, 1) else (a + 2))\n"

example guard_source(Either(Always, Less(A, Lit(3))), Num(0))
  = "define g(a: integer, b: integer) -> integer where (true or a < 3)\n  = a - b\n\nrequirement f(a: integer, b: integer) -> integer\n  = 0\n"
```

## The answer to a question

A question is f asked with two Integers. The tool is given the source that
`guard_source` gives, and asked for f of those two. Every such spec is
sound and every argument satisfies its type, so the answer is either a
value or a fault.

```spec
term Outcome: Fault | Gives(integer)
```

The rules:

- When a definition with a condition is called, the condition is worked
  out first, with the parameters meaning the arguments of that call. If
  it is true, the answer is the body's. If it is false, the call is a
  fault.
- A fault while working the condition out is a fault of the call, as it
  would be in the body. `and` and `or` in a condition leave their right
  side alone when the left settles it, as they do anywhere.
- The condition is asked of every call, whoever makes it: a requirement,
  another definition, or the definition itself.
- A call that is never worked out breaks nothing. The condition of a
  definition nobody calls does not matter.
- A condition of `true` is no condition.

`breaks` says whether working a condition out is a fault, and `holds`
whether it is true when it is not. A call keeps the condition when it is
`met`. `wrong` says whether an expression meets a fault, and `worth`
gives its value when it does not.

```spec
term Reach: integer, -100..100

define operand(o: Operand, a: Reach, b: Reach) -> integer
  = match o
      | Lit(v) -> v
      | A      -> a
      | B      -> b

define breaks(c: Condition, a: Reach, b: Reach) -> bool
  = match c
      | Always         -> false
      | Less(x, y)     -> false
      | Divides(x, y)  -> operand(x, a, b) == 0
      | Both(c1, c2)   -> breaks(c1, a, b) or (holds(c1, a, b) and breaks(c2, a, b))
      | Either(c1, c2) -> breaks(c1, a, b) or (not holds(c1, a, b) and breaks(c2, a, b))

define holds(c: Condition, a: Reach, b: Reach) -> bool
  = match c
      | Always         -> true
      | Less(x, y)     -> operand(x, a, b) < operand(y, a, b)
      | Divides(x, y)  -> operand(x, a, b) != 0 and operand(y, a, b) rem operand(x, a, b) == 0
      | Both(c1, c2)   -> holds(c1, a, b) and holds(c2, a, b)
      | Either(c1, c2) -> holds(c1, a, b) or holds(c2, a, b)

define met(c: Condition, a: Reach, b: Reach) -> bool
  = not breaks(c, a, b) and holds(c, a, b)

define wrong(e: IntExpr, c: Condition, a: Small, b: Small) -> bool
  = match e
      | Plus(x, y)  -> wrong(x, c, a, b) or wrong(y, c, a, b)
      | CallG(x, y) -> wrong(x, c, a, b) or wrong(y, c, a, b)
                       or not met(c, worth(x, c, a, b), worth(y, c, a, b))
      | Pick(x, y, p, q)
          -> wrong(x, c, a, b) or wrong(y, c, a, b)
             or (if worth(x, c, a, b) < worth(y, c, a, b) then wrong(p, c, a, b) else wrong(q, c, a, b))
      | else        -> false

define worth(e: IntExpr, c: Condition, a: Small, b: Small) -> integer
  = match e
      | Num(v)      -> v
      | GivenA      -> a
      | GivenB      -> b
      | Plus(x, y)  -> worth(x, c, a, b) + worth(y, c, a, b)
      | CallG(x, y) -> worth(x, c, a, b) - worth(y, c, a, b)
      | Pick(x, y, p, q)
          -> if worth(x, c, a, b) < worth(y, c, a, b) then worth(p, c, a, b) else worth(q, c, a, b)

requirement guard_outcome(condition: Condition, body: IntExpr, a: Small, b: Small) -> Outcome
  = if wrong(body, condition, a, b) then Fault
    else Gives(worth(body, condition, a, b))
```

## Examples: guard_outcome

g gives a - b where b < a, and f is `g(a, b)`.

| condition | body | a | b | result |
|---|---|---|---|---|
| Less(B, A) | CallG(GivenA, GivenB) | 3 | 1 | Gives(2) |
| Less(B, A) | CallG(GivenA, GivenB) | 1 | 3 | Fault |
| Less(B, A) | CallG(GivenA, GivenB) | 2 | 2 | Fault |

The condition is about the arguments of the call, not the caller's names.
Here f is `g(b, a)`, and then `g(g(a, b), 1)`.

| condition | body | a | b | result |
|---|---|---|---|---|
| Less(B, A) | CallG(GivenB, GivenA) | 1 | 3 | Gives(2) |
| Less(B, A) | CallG(GivenB, GivenA) | 3 | 1 | Fault |
| Less(B, A) | CallG(CallG(GivenA, GivenB), Num(1)) | 3 | 1 | Gives(1) |
| Less(B, A) | CallG(CallG(GivenA, GivenB), Num(1)) | 2 | 1 | Fault |
| Less(B, A) | CallG(CallG(GivenA, GivenB), Num(1)) | 1 | 2 | Fault |

A call that is never worked out breaks nothing. f is
`(if b < a then g(a, b) else 0)`, and then `(a + b)` beside a condition
nothing could meet.

| condition | body | a | b | result |
|---|---|---|---|---|
| Less(B, A) | Pick(GivenB, GivenA, CallG(GivenA, GivenB), Num(0)) | 3 | 1 | Gives(2) |
| Less(B, A) | Pick(GivenB, GivenA, CallG(GivenA, GivenB), Num(0)) | 1 | 3 | Gives(0) |
| Less(B, A) | Pick(GivenA, GivenB, CallG(GivenA, GivenB), Num(0)) | 1 | 3 | Fault |
| Less(A, A) | Plus(GivenA, GivenB) | 1 | 3 | Gives(4) |
| Less(A, A) | CallG(GivenA, GivenB) | 1 | 3 | Fault |

A condition of `true` is no condition.

| condition | body | a | b | result |
|---|---|---|---|---|
| Always | CallG(GivenA, GivenB) | 1 | 3 | Gives(-2) |

A fault in the condition is a fault of the call. The condition is
`b % a == 0`, and f is `g(0, a)`, `g(2, a)` and `g(a, b)`.

| condition | body | a | b | result |
|---|---|---|---|---|
| Divides(A, B) | CallG(Num(0), GivenA) | 3 | 0 | Fault |
| Divides(A, B) | CallG(Num(2), GivenA) | 3 | 0 | Fault |
| Divides(A, B) | CallG(Num(2), GivenA) | 2 | 0 | Gives(0) |
| Divides(A, B) | CallG(GivenA, GivenB) | 1 | 3 | Gives(-2) |
| Divides(A, B) | CallG(GivenA, GivenB) | 3 | 0 | Gives(3) |

The right side of `and` and of `or` is left alone when the left settles
it. The conditions are `(a < 1 or b % a == 0)`, the same the other way
round, and `(0 < a and b % a == 0)`. f is `g(a, b)`.

| condition | body | a | b | result |
|---|---|---|---|---|
| Either(Less(A, Lit(1)), Divides(A, B)) | CallG(GivenA, GivenB) | 0 | 3 | Gives(-3) |
| Either(Less(A, Lit(1)), Divides(A, B)) | CallG(GivenA, GivenB) | 2 | 3 | Fault |
| Either(Less(A, Lit(1)), Divides(A, B)) | CallG(GivenA, GivenB) | 3 | 3 | Gives(0) |
| Either(Divides(A, B), Less(A, Lit(1))) | CallG(GivenA, GivenB) | 0 | 3 | Fault |
| Either(Divides(A, B), Less(A, Lit(1))) | CallG(GivenA, GivenB) | 3 | 3 | Gives(0) |
| Both(Less(Lit(0), A), Divides(A, B)) | CallG(GivenA, GivenB) | 0 | 3 | Fault |
| Both(Less(Lit(0), A), Divides(A, B)) | CallG(GivenA, GivenB) | 2 | 3 | Fault |
| Both(Less(Lit(0), A), Divides(A, B)) | CallG(GivenA, GivenB) | 1 | 3 | Gives(-2) |
| Both(Divides(A, B), Less(Lit(0), A)) | CallG(GivenA, GivenB) | 0 | 3 | Fault |

## What always holds

With the condition b < a, a call gives a - b exactly when b is the
smaller, and is a fault otherwise. A body that looks before it calls is
never a fault: the second property is about
`(if b < a then g(a, b) else g((b + 1), a))`. There are sixteen
questions, so both are proved.

```spec
property for all a: Small, b: Small:
  guard_outcome(Less(B, A), CallG(GivenA, GivenB), a, b)
  == (if b < a then Gives(a - b) else Fault)

property for all a: Small, b: Small:
  guard_outcome(Less(B, A), Pick(GivenB, GivenA, CallG(GivenA, GivenB), CallG(Plus(GivenB, Num(1)), GivenA)), a, b)
  != Fault
```

A condition of `true` never makes a fault, and neither does any
condition on a definition that is not called.

```spec
property for all body: IntExpr, a: Small, b: Small:
  guard_outcome(Always, body, a, b) != Fault

property for all condition: Condition, a: Small, b: Small:
  guard_outcome(condition, Plus(GivenA, GivenB), a, b) == Gives(a + b)
```

A stricter condition never turns a fault into an answer, and never
changes an answer it leaves standing.

```spec
property for all c1: Condition, c2: Condition, body: IntExpr, a: Small, b: Small:
  guard_outcome(Both(c1, c2), body, a, b) == Fault
  or guard_outcome(Both(c1, c2), body, a, b) == guard_outcome(c1, body, a, b)
```

## What the checker accepts

Each `Trial` is a spec of one or two lines, which `guard_trial` spells
out, and `guard_accepted` says whether the checker accepts it. The tool
is given those lines as a whole spec and asked only whether it is one.

The rules:

- The condition comes after the result type and before the `=`. There is
  at most one; two conditions are joined with `and`.
- It is an expression that gives a bool, and may use what the body may:
  the parameters, other requirements and definitions, and the definition
  itself.
- Only a definition may have one. A requirement with a condition is
  refused: what a requirement refuses is for its terms to say, since
  implementations must refuse the same.
- The word where is reserved, and cannot be a name.

```spec
term Trial:
  | OnDefinition
  | NoParameters
  | CallsAnother
  | CallsItself
  | WithLet
  | OnRequirement
  | NotBool
  | UnknownName
  | Twice
  | Empty
  | AfterBody
  | BeforeResult
  | AsName

requirement guard_trial(trial: Trial) -> text
  = match trial
      | OnDefinition  -> "define h(a: integer) -> integer where a > 0 = a\n"
      | NoParameters  -> "define h() -> integer where true = 1\n"
      | CallsAnother  -> "define p(a: integer) -> bool = a > 0\ndefine h(a: integer) -> integer where p(a) = a\n"
      | CallsItself   -> "define h(a: integer) -> integer where a <= 0 or h(a - 1) >= 0 = a\n"
      | WithLet       -> "define h(a: integer) -> integer where let c = a + 1 in c > 0 = a\n"
      | OnRequirement -> "requirement h(a: integer) -> integer where a > 0 = a\n"
      | NotBool       -> "define h(a: integer) -> integer where a + 1 = a\n"
      | UnknownName   -> "define h(a: integer) -> integer where q > 0 = a\n"
      | Twice         -> "define h(a: integer) -> integer where a > 0 where a < 9 = a\n"
      | Empty         -> "define h(a: integer) -> integer where = a\n"
      | AfterBody     -> "define h(a: integer) -> integer = a where a > 0\n"
      | BeforeResult  -> "define h(a: integer) where a > 0 -> integer = a\n"
      | AsName        -> "define h(where: integer) -> integer = where\n"

requirement guard_accepted(trial: Trial) -> bool
  = match trial
      | OnDefinition -> true
      | NoParameters -> true
      | CallsAnother -> true
      | CallsItself  -> true
      | WithLet      -> true
      | else         -> false
```

## Examples: guard_accepted

| trial | result |
|---|---|
| OnDefinition | true |
| CallsItself | true |
| OnRequirement | false |
| NotBool | false |
| Twice | false |
| AfterBody | false |
| AsName | false |

## Not checked

The second half of what a condition is for cannot be asked through a
spec, because it is about `shall hold` and not about an answer. It is
meant to work like this:

- `shall hold` tries every definition on inputs it invents. For a
  definition with a condition it works the condition out first and
  passes over an input that breaks it. Such an input is not a problem
  and is not counted among those tried.
- An input for which the condition itself is a fault is a problem, and
  is reported like any other input with no answer.
- When every input can be listed, the definition is proved for all those
  that keep the condition, and the count says how many that was.
- If none of the inputs tried keeps the condition, hold reports that as
  a problem, since nothing was checked.
- The language server does the same.
- An example for a definition, given arguments that break its condition,
  fails. It cannot be written `is rejected`: that is for arguments that
  break their terms.

Also not checked:

- Whether the condition is asked before the arguments are checked
  against their terms, or after. After: an argument that breaks its term
  is a fault without the condition being looked at. Either way the call
  is a fault.
- Conditions over anything but two Integers, and conditions that call other
  definitions, beyond the checker accepting them.
- That a call is still worked out only once, condition and all.
- What the checker says when it refuses a spec. Only that it does.

## Open questions

- [x] Where does the condition go? Between the result type and the `=`, after the word where. It reads as part of what the definition is, before what it gives.
- [x] What happens to a call that breaks it? It is a fault, the same as a call whose argument breaks a term.
- [x] Is a fault in the condition different from a false one? No. Both are a fault of the call.
- [x] May a requirement have a condition? No, it is refused. A requirement's limits are its terms, which implementations refuse by too.
- [x] May a condition call the definition it belongs to? Yes. Like any call that never ends, one that goes round for ever is a fault.
- [x] May there be two conditions? No. One, joined with `and`.
- [x] Is where a reserved word now? Yes.
- [x] Does hold report a definition whose condition nothing it tried could meet? Yes, as a problem.
