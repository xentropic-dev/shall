# Expressions

An expression is the part of a requirement after its `=`. This file says
how an expression is written and read, what type it has, and what value
it gives. The parser, the type checker and the evaluator in the tool are
matched against it.

All four requirements are written in Shall. `type_of` and `value_of`
are a second statement of the rules, kept apart from the tool's own: a
small checker and a small evaluator for the trees below. They add,
subtract, multiply and compare Integers, and do the same and divide in
64 bits, with Shall's own operators. Those are pinned from first
principles in the whole numbers file and the doubles file, which work
the arithmetic out one digit and one bit at a time. Everything else is
decided here: which type an expression has, which arithmetic is done in
it, what a division of Integers gives, what is a fault, and which parts
are worked out at all.

This file is about expressions in general. The number model has files of
its own, and what they pin is not pinned again here:

- The file for numbers covers all fourteen types for a number, where any
  two of them meet, which written numbers each type takes on, the four
  rounding words, and what the name of each sized type does.
- The file for conversions covers the text of a number and the number a
  text says.
- The file for tolerance covers `within`, and when a Real answer
  matches.

The trees here reach five of the types: Number, Integer, Real, the
8-bit type without a sign, and the 32-bit type for a Real. That is
enough to say how the number model looks from inside an expression.

## An expression as a tree

Shall cannot invent source text that happens to be a valid expression,
but it can invent trees. So every requirement here takes an `Expr`: the
tree an expression stands for.

```spec
term Small: integer, 0..20
term Word:  text, 1..1 chars of "abcde"

term Operator:
  | Implies | Or | And
  | Eq | Ne | Lt | Le | Gt | Ge
  | Join
  | Add | Sub
  | Mul | Over | Div | Mod | Quot | Rem

term Function:
  | Min | Max | Abs | Len | Floor | ToF32 | ToU8 | ToText | CharAt | At | Sqrt | Contains

term Args: list of Expr, 0..3 items

term Expr:
  | Integer(Small)
  | Real(Small)
  | Huge
  | Midway
  | Bool(bool)
  | Text(Word)
  | Var(Word)
  | Neg(Expr)
  | Not(Expr)
  | Bin(Operator, Expr, Expr)
  | If(Expr, Expr, Expr)
  | Let(Word, Expr, Expr)
  | Call(Function, Args)
  | List(Args)
```

`Integer` is a number written without a point. `Real` is one written
with a point: its number and a half, so `Real(3)` is 3.5. Two more
written numbers are chosen for where they fall. `Huge` is
9007199254740993, the first Integer that no Real is equal to. `Midway`
is 1.0000000596046447753906251, a hair above the point halfway between
two neighbours in 32 bits.

`Join` is the operator written `++` and `Over` the one written `/`.
`Div`, `Mod`, `Quot` and `Rem` are the four words for division that
rounds. `ToF32` and `ToU8` are the names of two sized types, written
over a value as a function is. Names are a single letter, from a to e.

## Writing and reading

Operators bind in this order, loosest first: `implies`; `or`; `and`;
`not`; the comparisons; `++`; `+` and `-`; `*` and `/`. The words
`div`, `mod`, `quot` and `rem` bind like `*`. A minus
sign in front of a value binds tighter than all of them. Operators of
the same strength group from the left, except `implies`, which groups
from the right. An `if` or a `let` reaches as far right as it can, so
inside anything else it needs parentheses.

`written` gives an expression as source text with only the parentheses
those rules make necessary. `parsed` gives the tree the parser makes of
that text. The two together pin the rules down: if the parser bound
anything differently, a tree would not come back as itself.

Some trees do not come back as themselves. A minus sign directly in
front of a written number is part of the number, so two of them cancel
and the tree for minus minus 3 comes back as plain 3. One minus sign
stays, in front of zero too: beside a sized type for a Real, minus zero
is the zero below zero. The tree that comes back has the same type and
gives the same value, and two properties at the end of this file say so.

The tables first: how strongly each operator binds, and how each
operator and each function is written.

```spec
term Position: integer, 0..3

define precedence(o: Operator) -> integer
  = match o
      | Implies -> 1
      | Or      -> 2
      | And     -> 3
      | Join    -> 6
      | Add     -> 7
      | Sub     -> 7
      | Mul     -> 8
      | Over    -> 8
      | Div     -> 8
      | Mod     -> 8
      | Quot    -> 8
      | Rem     -> 8
      | else    -> 5   -- the comparisons

define symbol(o: Operator) -> text
  = match o
      | Implies -> "implies"
      | Or      -> "or"
      | And     -> "and"
      | Eq      -> "=="
      | Ne      -> "!="
      | Lt      -> "<"
      | Le      -> "<="
      | Gt      -> ">"
      | Ge      -> ">="
      | Join    -> "++"
      | Add     -> "+"
      | Sub     -> "-"
      | Mul     -> "*"
      | Over    -> "/"
      | Div     -> "div"
      | Mod     -> "mod"
      | Quot    -> "quot"
      | Rem     -> "rem"

define function_name(f: Function) -> text
  = match f
      | Min      -> "min"
      | Max      -> "max"
      | Abs      -> "abs"
      | Len      -> "len"
      | Floor    -> "floor"
      | ToF32    -> "f32"
      | ToU8     -> "u8"
      | ToText   -> "text"
      | CharAt   -> "char_at"
      | At       -> "at"
      | Sqrt     -> "sqrt"
      | Contains -> "contains"
```

An atom never needs parentheses. The definitions after `is_atom` say
when something else can go without them: after a minus sign, after
`not`, and on one side of an operator. The tighter side of an operator
must bind more tightly than the operator itself: the right of most, the
left of `implies`.

```spec
define is_atom(e: Expr) -> bool
  = match e
      | Integer(n)    -> true
      | Real(n)       -> true
      | Huge          -> true
      | Midway        -> true
      | Bool(b)       -> true
      | Text(w)       -> true
      | Var(w)        -> true
      | Call(f, args) -> true
      | List(args)    -> true
      | else          -> false

define bare_after_minus(e: Expr) -> bool
  = match e
      | Neg(x) -> true
      | else   -> is_atom(e)

define bare_after_not(e: Expr) -> bool
  = match e
      | Neg(x)       -> true
      | Not(x)       -> true
      | Bin(o, l, r) -> precedence(o) >= 5
      | else         -> is_atom(e)

define bare_operand(e: Expr, parent: integer, tighter: bool) -> bool
  = match e
      | Neg(x)       -> true
      | Not(x)       -> parent <= 3
      | Bin(o, l, r) -> precedence(o) > parent or (precedence(o) == parent and not tighter)
      | else         -> is_atom(e)

define in_parentheses(e: Expr, bare: bool) -> text
  = if bare then written(e) else "(" ++ written(e) ++ ")"

define operand(e: Expr, parent: integer, tighter: bool) -> text
  = in_parentheses(e, bare_operand(e, parent, tighter))

-- Two minus signs side by side would start a comment.
define minus(inner: text) -> text
  = "-" ++ (if starts_with(inner, "-") then " " else "") ++ inner

-- The arguments from position i on, with ", " between them.
define joined(args: Args, i: Position) -> text
  = if i >= len(args) then ""
    else written(at(args, i))
         ++ (if i + 1 < len(args) then ", " else "")
         ++ joined(args, i + 1)

requirement written(e: Expr) -> text
  = match e
      | Integer(n)    -> text(n)
      | Real(n)       -> text(n) ++ ".5"
      | Huge          -> "9007199254740993"
      | Midway        -> "1.0000000596046447753906251"
      | Bool(b)       -> if b then "true" else "false"
      | Text(w)       -> "\"" ++ w ++ "\""
      | Var(w)        -> w
      | Neg(x)        -> minus(in_parentheses(x, bare_after_minus(x)))
      | Not(x)        -> "not " ++ in_parentheses(x, bare_after_not(x))
      | Bin(o, l, r)  -> operand(l, precedence(o), o == Implies)
                         ++ " " ++ symbol(o) ++ " "
                         ++ operand(r, precedence(o), o != Implies)
      | If(c, t, f)   -> "if " ++ written(c) ++ " then " ++ written(t) ++ " else " ++ written(f)
      | Let(w, v, b)  -> "let " ++ w ++ " = " ++ written(v) ++ " in " ++ written(b)
      | Call(f, args) -> function_name(f) ++ "(" ++ joined(args, 0) ++ ")"
      | List(args)    -> "[" ++ joined(args, 0) ++ "]"
```

`parsed` reads every part of a tree. A minus sign in front of what has
been read cancels one that is already in front of a written number.

```spec
define is_written(e: Expr) -> bool
  = match e
      | Integer(_) | Real(_) | Huge | Midway -> true
      | else                                 -> false

-- What the parser gives for a minus sign in front of a tree it has read.
define negated(inner: Expr) -> Expr
  = match inner
      | Neg(x) -> if is_written(x) then x else Neg(inner)
      | else   -> Neg(inner)

-- The arguments from position i on, each as the parser gives it.
define parsed_from(args: Args, i: Position) -> Args
  = if i >= len(args) then []
    else [parsed(at(args, i))] ++ parsed_from(args, i + 1)

requirement parsed(e: Expr) -> Expr
  = match e
      | Neg(x)        -> negated(parsed(x))
      | Not(x)        -> Not(parsed(x))
      | Bin(o, l, r)  -> Bin(o, parsed(l), parsed(r))
      | If(c, t, f)   -> If(parsed(c), parsed(t), parsed(f))
      | Let(w, v, b)  -> Let(w, parsed(v), parsed(b))
      | Call(f, args) -> Call(f, parsed_from(args, 0))
      | List(args)    -> List(parsed_from(args, 0))
      | else          -> e
```

```spec
example written(Bin(Add, Integer(1), Bin(Mul, Integer(2), Integer(3)))) = "1 + 2 * 3"
example written(Bin(Mul, Bin(Add, Integer(1), Integer(2)), Integer(3))) = "(1 + 2) * 3"
example written(Bin(Sub, Integer(1), Bin(Sub, Integer(2), Integer(3)))) = "1 - (2 - 3)"
example written(Bin(Sub, Bin(Sub, Integer(1), Integer(2)), Integer(3))) = "1 - 2 - 3"
example written(Bin(Implies, Var("c"), Bin(Implies, Var("c"), Var("c")))) = "c implies c implies c"
example written(Bin(Implies, Bin(Implies, Var("c"), Var("c")), Var("c"))) = "(c implies c) implies c"
example written(Not(Bin(Eq, Var("a"), Integer(1)))) = "not a == 1"
example written(Not(Bin(And, Var("c"), Var("c")))) = "not (c and c)"
example written(Bin(And, Not(Var("c")), Var("c"))) = "not c and c"
example written(Bin(Eq, Not(Var("c")), Var("c"))) = "(not c) == c"
example written(Bin(Sub, Var("a"), Neg(Neg(Integer(1))))) = "a - - -1"
example written(Neg(Bin(Add, Integer(1), Real(2)))) = "-(1 + 2.5)"
example written(Bin(Add, If(Var("c"), Integer(1), Integer(2)), Integer(3))) = "(if c then 1 else 2) + 3"
example written(Let("a", If(Var("c"), Integer(1), Integer(2)), Var("a"))) = "let a = if c then 1 else 2 in a"
example written(Call(At, [List([Text("a"), Text("b")]), Integer(0)])) = "at([\"a\", \"b\"], 0)"

example written(Bin(Mod, Bin(Over, Var("a"), Integer(2)), Bin(Quot, Var("a"), Integer(2)))) = "a / 2 mod (a quot 2)"
example written(Bin(Sub, Bin(Div, Var("a"), Integer(2)), Bin(Rem, Var("a"), Integer(2)))) = "a div 2 - a rem 2"
example written(Call(ToU8, [Bin(Add, Huge, Neg(Midway))])) = "u8(9007199254740993 + -1.0000000596046447753906251)"

example parsed(Neg(Integer(0))) = Neg(Integer(0))
example parsed(Neg(Neg(Integer(0)))) = Integer(0)
example parsed(Neg(Integer(1))) = Neg(Integer(1))
example parsed(Neg(Neg(Integer(1)))) = Integer(1)
example parsed(Neg(Neg(Neg(Real(1))))) = Neg(Real(1))
example parsed(Neg(Neg(Huge))) = Huge
example parsed(Neg(Neg(Neg(Midway)))) = Neg(Midway)
example parsed(Neg(Neg(Var("a")))) = Neg(Neg(Var("a")))
```

## Types

Every expression is either well typed, with one type, or ill typed.
Five names are already given: a is an Integer, b is a text, c is a bool,
d is a `TU8` and e is a `TF32`. A `let` adds a name for its body. Any
other name is unknown, which makes the expression ill typed.

```spec
term Type: TNumber | TInteger | TReal | TU8 | TF32 | TText | TBool | TList(Type) | TAny

term Checked: Well(Type) | IllTyped
```

`TNumber`, `TInteger` and `TReal` are plain types. `TU8` is the sized
type for an Integer from 0 to 255, and `TF32` the sized type for a Real
kept in 32 bits. `TAny` is the type of the items of an empty list.

### Written numbers

A number written without a point is an Integer, and one written with a
point is a Real. A minus sign in front of a written number is part of
it, however many there are.

A written number takes on a sized type when it meets one, if it can:

- An Integer takes on `TU8` when it is from 0 to 255, and `TF32` when 32
  bits hold it exactly. `Huge` takes on neither, and an Integer below
  zero does not take on `TU8`.
- A Real takes on `TF32`, and never `TU8`.

One that cannot stays the Integer or the Real it was written as. Only a
number as it is written does this. A name for a number does not, and
nor does anything worked out from one: each keeps the type it has.

```spec
term Numeral: Wrote(digits: Expr, negative: bool) | NotWritten

-- The written number an expression is, with the minus signs in front of it.
define as_written(e: Expr) -> Numeral
  = match e
      | Integer(_) | Real(_) | Huge | Midway -> Wrote(e, false)
      | Neg(x) -> (let Wrote(digits, negative) = as_written(x) else NotWritten in
                   Wrote(digits, not negative))
      | else   -> NotWritten

define takes_on(digits: Expr, negative: bool, t: Type) -> bool
  = match digits
      | Integer(n)       -> t == TF32 or (t == TU8 and (n == 0 or not negative))
      | Real(_) | Midway -> t == TF32
      | else             -> false

-- The type of an expression once it has met another type.
define settled(e: Expr, own: Type, beside: Type) -> Type
  = let Wrote(digits, negative) = as_written(e) else own in
    if takes_on(digits, negative, beside) then beside else own
```

### Two types meeting

When two types for a number meet, both move up to the nearest type that
holds them both. The file for numbers pins this for every pair of the
fourteen types. For the five here:

| Meeting | Done as |
|---|---|
| a type and itself | that type |
| `TNumber` and any other | `TNumber` |
| `TInteger` and `TU8` | `TInteger` |
| any other two | `TReal` |

So a `TU8` and a `TF32` meet as Reals, and so do a `TF32` and a Real
whose precision is not stated.

```spec
define is_number(t: Type) -> bool
  = match t
      | TNumber | TInteger | TReal | TU8 | TF32 -> true
      | else                                    -> false

define is_real(t: Type) -> bool
  = t == TReal or t == TF32

define meet(a: Type, b: Type) -> Type
  where is_number(a) and is_number(b)
  = if a == b then a
    else if a == TNumber or b == TNumber then TNumber
    else if not is_real(a) and not is_real(b) then TInteger
    else TReal
```

Types that are not both numbers agree when a value of one is a value of
the other as it stands, with nothing done to it. A `TU8` is an Integer
as it stands, and an Integer or a Real is a Number. An Integer is not a
Real as it stands: it would have to become one. `TAny` agrees with any
type, and two lists agree when their items do. So an empty list agrees
with a list of Integers, and a list of Integers does not agree with a
list of Reals.

```spec
term Pair: Both(Type, Type)

-- Whether a value of one type is a value of the other with nothing done to it.
define stands_as(have: Type, need: Type) -> bool
  = have == need
    or (have == TU8 and (need == TInteger or need == TNumber))
    or ((have == TInteger or have == TReal) and need == TNumber)

define agreed(a: Type, b: Type) -> Checked
  = match Both(a, b)
      | Both(TAny, t)            -> Well(t)
      | Both(t, TAny)            -> Well(t)
      | Both(TList(x), TList(y)) -> let Well(item) = agreed(x, y) else IllTyped in
                                    Well(TList(item))
      | else                     -> if stands_as(a, b) then Well(b)
                                    else if stands_as(b, a) then Well(a)
                                    else IllTyped

define well_if(ok: bool, t: Type) -> Checked
  = if ok then Well(t) else IllTyped

-- What `++` can join, and what `len` can measure.
define has_length(t: Type) -> bool
  = match t
      | TText | TList(_) -> true
      | else             -> false
```

### Several parts together

The two sides of an operator, the two arguments of `min` and `max`, the
two branches of an `if` and the items of a list are brought together in
the same way:

- The parts that are not written numbers meet first.
- Each written number then takes on the type they met in, if it can.
- Then all the parts meet.

So in `[d, 5, -5]` the 5 is a `TU8` like d, the -5 stays an Integer, and
the list is a list of Integers.

`others` gives where the parts that are not written numbers meet. It is
`TAny` when there are none. Among numbers, a part whose type is `TAny`
counts as a Number.

```spec
term Types: list of Type, 0..3 items

define as_number(t: Type) -> Type
  = if t == TAny then TNumber else t

define others_from(parts: Args, types: Types, i: Position, so_far: Type) -> Type
  where len(types) == len(parts) and (so_far == TAny or is_number(so_far))
  = if i >= len(parts) then so_far
    else let t = as_number(at(types, i)) in
         if as_written(at(parts, i)) != NotWritten or not is_number(t)
         then others_from(parts, types, i + 1, so_far)
         else others_from(parts, types, i + 1, if so_far == TAny then t else meet(so_far, t))

define others(parts: Args, types: Types) -> Type
  where len(types) == len(parts)
  = others_from(parts, types, 0, TAny)
```

`unified` gives the one type of several parts. When the first part whose
type is known is a number, they must all be numbers, and they meet as
numbers do. Otherwise they must agree, one after another from the left.

```spec
define first_known(types: Types, i: Position) -> Type
  = if i >= len(types) then TAny
    else if at(types, i) != TAny then at(types, i)
    else first_known(types, i + 1)

define all_numbers(types: Types, i: Position) -> bool
  = i >= len(types) or (is_number(as_number(at(types, i))) and all_numbers(types, i + 1))

define met_from(parts: Args, types: Types, i: Position, beside: Type, so_far: Type) -> Type
  where len(types) == len(parts) and all_numbers(types, 0) and (so_far == TAny or is_number(so_far))
  = if i >= len(parts) then so_far
    else let t = settled(at(parts, i), as_number(at(types, i)), beside) in
         met_from(parts, types, i + 1, beside, if so_far == TAny then t else meet(so_far, t))

define agreed_from(types: Types, i: Position, so_far: Type) -> Checked
  = if i >= len(types) then Well(so_far)
    else let Well(both) = agreed(so_far, at(types, i)) else IllTyped in
         agreed_from(types, i + 1, both)

define unified(parts: Args, types: Types) -> Checked
  where len(types) == len(parts)
  = if not is_number(first_known(types, 0)) then agreed_from(types, 0, TAny)
    else if not all_numbers(types, 0) then IllTyped
    else Well(met_from(parts, types, 0, others(parts, types), TAny))
```

### Operators

An operator is given the types of its two sides, once any written number
among them has met the other side.

- `+`, `-` and `*` take any two numbers and give the type where they
  meet.
- `/` takes any two numbers. Between two types for an Integer it gives a
  `TNumber`, since the quotient is an Integer only when the division is
  exact. With a Real on either side it gives the type where they meet.
- `div`, `mod`, `quot` and `rem` take Integers only. They are refused
  when the two sides meet in a type for a Real, and give the type where
  they meet otherwise.
- `++` joins two texts or two lists that agree.
- `<`, `<=`, `>` and `>=` take any two numbers.
- `==` and `!=` are refused when either side is a `TReal`, since a Real
  whose precision is not stated is held approximately. They take any
  other two numbers, a `TF32` among them. They take two values that are
  not numbers when the types agree, and that is all the refusal looks
  at: two lists of Reals may be compared. A number is not compared with
  a value whose type is `TAny`.
- `and`, `or`, `implies` and `not` need bools. A minus sign needs a
  number and gives its type.

```spec
define both_numbers(a: Type, b: Type) -> bool
  = is_number(a) and is_number(b)

-- The type of a quotient of two numbers that meet in a type.
define quotient_type(m: Type) -> Type
  = if m == TInteger or m == TU8 then TNumber else m

define operator_type(o: Operator, a: Type, b: Type) -> Checked
  = match o
      | Add | Sub | Mul        -> if both_numbers(a, b) then Well(meet(a, b)) else IllTyped
      | Over                   -> if both_numbers(a, b) then Well(quotient_type(meet(a, b))) else IllTyped
      | Div | Mod | Quot | Rem -> if both_numbers(a, b) and not is_real(meet(a, b)) then Well(meet(a, b))
                                  else IllTyped
      | Join                   -> let Well(both) = agreed(a, b) else IllTyped in
                                  well_if(has_length(both), both)
      | Eq | Ne                -> if both_numbers(a, b) then well_if(a != TReal and b != TReal, TBool)
                                  else if is_number(a) or is_number(b) then IllTyped
                                  else (let Well(_) = agreed(a, b) else IllTyped in Well(TBool))
      | Lt | Le | Gt | Ge      -> well_if(both_numbers(a, b), TBool)
      | Implies | Or | And     -> well_if(a == TBool and b == TBool, TBool)
```

### Functions

A function is given its arguments and the type of each, in order.

- `min` and `max` take two numbers and give the type where they meet.
  `abs` gives the type it was given.
- `floor` takes any number and gives an Integer. `text` takes any number
  and gives a text.
- `sqrt` gives a `TReal` or a `TF32` the same type, and for any other
  number a `TReal`.
- `len` measures a text or any list, and gives an Integer.
- `at` gives an item of whatever list it is handed, and `char_at` a
  character of a text. The position is an Integer of any type for one,
  or a `TNumber`, which is checked by its value. A type for a Real is
  refused.
- `f32` takes any number, or a text to read, and gives a `TF32`.
- `u8` takes an Integer of any type for one, or a `TNumber`. A type for
  a Real is refused: a rounding word says which Integer is meant. A
  written Integer from 0 to 255 handed straight to it is a `TU8`
  already.

```spec
define is_place(t: Type) -> bool
  = t == TInteger or t == TU8 or t == TNumber

define declared(given: Types, takes: Types, gives: Type) -> Checked
  = well_if(given == takes, gives)

-- A function of one number: the type it gives for the type it is given.
define of_number(given: Types, gives: Type) -> Checked
  = well_if(len(given) == 1 and is_number(at(given, 0)), gives)

define function_type(f: Function, args: Args, given: Types) -> Checked
  where len(given) == len(args)
  = match f
      | Min | Max -> if len(given) == 2 and both_numbers(at(given, 0), at(given, 1))
                     then unified(args, given) else IllTyped
      | Abs       -> if len(given) == 1 then of_number(given, at(given, 0)) else IllTyped
      | Floor     -> of_number(given, TInteger)
      | ToText    -> of_number(given, TText)
      | Sqrt      -> if len(given) == 1 and is_real(at(given, 0)) then Well(at(given, 0))
                     else of_number(given, TReal)
      | Len       -> if len(given) == 1 and has_length(at(given, 0))
                     then Well(TInteger) else IllTyped
      | At        -> if len(given) == 2 and is_place(at(given, 1))
                     then (let TList(item) = at(given, 0) else IllTyped in Well(item))
                     else IllTyped
      | CharAt    -> well_if(len(given) == 2 and at(given, 0) == TText and is_place(at(given, 1)), TText)
      | Contains  -> declared(given, [TText, TText], TBool)
      | ToF32     -> if given == [TText] then Well(TF32) else of_number(given, TF32)
      | ToU8      -> if len(given) == 1 and is_real(settled(at(args, 0), at(given, 0), TU8)) then IllTyped
                     else of_number(given, TU8)
```

### The type of a tree

The names an expression may use are kept as a list, the newest first. A
`let` puts its name at the front, so a name is looked for from the front
and the newest of two with the same letter is the one found.

```spec
term Name: Named(name: Word, type: Type)

define given_names() -> list of Name
  = [Named("a", TInteger), Named("b", TText), Named("c", TBool), Named("d", TU8), Named("e", TF32)]

define type_named(w: Word, names: list of Name) -> Checked
  = if len(names) == 0 then IllTyped
    else if at(names, 0).name == w then Well(at(names, 0).type)
    else type_named(w, slice(names, 1, len(names)))
```

`type_in` gives the type of an expression among some names. A part that
is ill typed makes the whole ill typed: each `let` that ends in
`else IllTyped` passes that up. `types_from` gives the type of each
argument from position i on.

A written number on its own has the type it was written as. The name a
`let` gives to one has that type too, and is not a written number.

```spec
term Several: Each(Types) | SomeIll

define types_from(args: Args, i: Position, names: list of Name) -> Several
  = if i >= len(args) then Each([])
    else let Well(t) = type_in(at(args, i), names) else SomeIll in
         let Each(rest) = types_from(args, i + 1, names) else SomeIll in
         Each([t] ++ rest)

define type_in(e: Expr, names: list of Name) -> Checked
  = match e
      | Integer(_) | Huge -> Well(TInteger)
      | Real(_) | Midway  -> Well(TReal)
      | Bool(_)       -> Well(TBool)
      | Text(_)       -> Well(TText)
      | Var(w)        -> type_named(w, names)
      | Bin(o, l, r)  -> let Well(a) = type_in(l, names) else IllTyped in
                         let Well(b) = type_in(r, names) else IllTyped in
                         let beside = others([l, r], [a, b]) in
                         operator_type(o, settled(l, a, beside), settled(r, b, beside))
      | Not(x)        -> well_if(type_in(x, names) == Well(TBool), TBool)
      | Neg(x)        -> let Well(t) = type_in(x, names) else IllTyped in
                         well_if(is_number(t), t)
      | If(c, t, f)   -> let Well(TBool) = type_in(c, names) else IllTyped in
                         let Well(a) = type_in(t, names) else IllTyped in
                         let Well(b) = type_in(f, names) else IllTyped in
                         unified([t, f], [a, b])
      | Let(w, v, b)  -> let Well(t) = type_in(v, names) else IllTyped in
                         type_in(b, [Named(w, t)] ++ names)
      | List(args)    -> let Each(given) = types_from(args, 0, names) else IllTyped in
                         let Well(item) = unified(args, given) else IllTyped in
                         Well(TList(item))
      | Call(f, args) -> let Each(given) = types_from(args, 0, names) else IllTyped in
                         function_type(f, args, given)

requirement type_of(e: Expr) -> Checked
  = type_in(e, given_names())
```

A written number takes on the sized type it meets, and anything else
meets it as it is.

```spec
example type_of(Bin(Add, Var("d"), Integer(5))) = Well(TU8)
example type_of(Bin(Add, Var("d"), Neg(Integer(5)))) = Well(TInteger)
example type_of(Bin(Add, Var("d"), Var("a"))) = Well(TInteger)
example type_of(Let("a", Integer(5), Bin(Add, Var("d"), Var("a")))) = Well(TInteger)
example type_of(Bin(Add, Var("d"), Real(1))) = Well(TReal)
example type_of(Bin(Add, Var("d"), Var("e"))) = Well(TReal)
example type_of(Bin(Mul, Var("e"), Integer(3))) = Well(TF32)
example type_of(Bin(Mul, Var("e"), Var("a"))) = Well(TReal)
example type_of(Bin(Mul, Var("e"), Huge)) = Well(TReal)
example type_of(Bin(Add, Var("e"), Neg(Midway))) = Well(TF32)
example type_of(Bin(Add, Var("a"), Integer(1))) = Well(TInteger)
example type_of(Bin(Add, Var("a"), Real(1))) = Well(TReal)
example type_of(Neg(Var("d"))) = Well(TU8)
example type_of(Neg(Var("b"))) = IllTyped
```

`/` gives a Number between Integers, and the four words stay among them.

```spec
example type_of(Bin(Over, Var("a"), Integer(2))) = Well(TNumber)
example type_of(Bin(Over, Var("d"), Var("d"))) = Well(TNumber)
example type_of(Bin(Over, Var("a"), Real(2))) = Well(TReal)
example type_of(Bin(Over, Var("e"), Integer(2))) = Well(TF32)
example type_of(Bin(Add, Var("e"), Bin(Over, Var("a"), Integer(2)))) = Well(TNumber)
example type_of(Bin(Div, Var("a"), Integer(2))) = Well(TInteger)
example type_of(Bin(Mod, Var("d"), Integer(7))) = Well(TU8)
example type_of(Bin(Quot, Bin(Over, Var("a"), Integer(2)), Integer(2))) = Well(TNumber)
example type_of(Bin(Rem, Var("a"), Real(2))) = IllTyped
example type_of(Bin(Div, Var("e"), Integer(2))) = IllTyped
```

`==` is refused beside a Real whose precision is not stated.

```spec
example type_of(Bin(Eq, Real(1), Real(1))) = IllTyped
example type_of(Bin(Eq, Var("a"), Real(1))) = IllTyped
example type_of(Bin(Ne, Var("e"), Bin(Mul, Var("e"), Var("a")))) = IllTyped
example type_of(Bin(Eq, Var("e"), Real(1))) = Well(TBool)
example type_of(Bin(Eq, Bin(Over, Var("a"), Integer(2)), Integer(1))) = Well(TBool)
example type_of(Bin(Lt, Var("a"), Real(1))) = Well(TBool)
example type_of(Bin(Eq, List([Real(1)]), List([Real(1)]))) = Well(TBool)
example type_of(Bin(Eq, Call(At, [List([]), Integer(0)]), Integer(1))) = IllTyped
example type_of(Bin(Eq, Call(At, [List([]), Integer(0)]), Text("a"))) = Well(TBool)
example type_of(Bin(Lt, Var("b"), Var("b"))) = IllTyped
example type_of(Bin(Eq, Var("b"), Var("b"))) = Well(TBool)
```

The name of a type, and a position.

```spec
example type_of(Call(ToF32, [Real(1)])) = Well(TF32)
example type_of(Call(ToF32, [Var("b")])) = Well(TF32)
example type_of(Call(ToF32, [Var("c")])) = IllTyped
example type_of(Call(ToU8, [Integer(7)])) = Well(TU8)
example type_of(Call(ToU8, [Bin(Over, Var("a"), Integer(2))])) = Well(TU8)
example type_of(Call(ToU8, [Real(1)])) = IllTyped
example type_of(Call(ToU8, [Var("e")])) = IllTyped
example type_of(Call(ToU8, [Var("b")])) = IllTyped
example type_of(Call(At, [List([Real(1)]), Var("a")])) = Well(TReal)
example type_of(Call(At, [List([Text("a")]), Var("d")])) = Well(TText)
example type_of(Call(At, [List([Text("a")]), Bin(Over, Var("a"), Integer(3))])) = Well(TText)
example type_of(Call(At, [List([Text("a")]), Real(1)])) = IllTyped
example type_of(Call(CharAt, [Var("b"), Call(Floor, [Real(1)])])) = Well(TText)
```

Lists, branches and the other functions.

```spec
example type_of(Bin(Join, Var("b"), Text("a"))) = Well(TText)
example type_of(Bin(Join, List([]), List([Integer(1)]))) = Well(TList(TInteger))
example type_of(Bin(Join, List([]), List([]))) = Well(TList(TAny))
example type_of(List([Integer(1), Text("a")])) = IllTyped
example type_of(List([Integer(1), Real(1)])) = Well(TList(TReal))
example type_of(List([Var("d"), Integer(5)])) = Well(TList(TU8))
example type_of(List([Var("d"), Integer(5), Neg(Integer(5))])) = Well(TList(TInteger))
example type_of(List([List([]), List([Bool(true)])])) = Well(TList(TList(TBool)))
example type_of(List([List([Var("d")]), List([Integer(1)])])) = Well(TList(TList(TInteger)))
example type_of(List([List([Integer(1)]), List([Real(1)])])) = IllTyped
example type_of(If(Var("c"), Integer(1), Real(1))) = Well(TReal)
example type_of(If(Var("c"), Var("b"), Real(1))) = IllTyped
example type_of(If(Var("c"), Call(At, [List([]), Integer(0)]), Integer(1))) = Well(TNumber)
example type_of(Let("c", Integer(1), Bin(Add, Var("c"), Var("a")))) = Well(TInteger)
example type_of(Call(Min, [Integer(1)])) = IllTyped
example type_of(Call(Min, [Var("d"), Integer(5)])) = Well(TU8)
example type_of(Call(Max, [Var("a"), Real(1)])) = Well(TReal)
example type_of(Call(Abs, [Var("d")])) = Well(TU8)
example type_of(Call(Sqrt, [Var("a")])) = Well(TReal)
example type_of(Call(Sqrt, [Var("e")])) = Well(TF32)
example type_of(Call(Floor, [Var("e")])) = Well(TInteger)
example type_of(Call(ToText, [Var("e")])) = Well(TText)
```

## Values

A well-typed expression either gives a value or goes wrong, which is a
fault. The given names hold -7, "ab", true, 250 and the number of 32
bits nearest to one tenth. The first is below zero so that division is
often asked about a number below zero.

```spec
term V: VInteger(integer) | VReal(f64) | VF32(f32) | VText(text) | VBool(bool) | VList(list of V)

term Outcome: Gives(V) | Fault | Ill

term Result: Done(V) | Failed

term Bound: Holds(name: Word, value: V)

define given_values() -> list of Bound
  = [Holds("a", VInteger(-7)), Holds("b", VText("ab")), Holds("c", VBool(true)),
     Holds("d", VInteger(250)), Holds("e", VF32(0.1))]

define value_named(w: Word, values: list of Bound) -> Result
  = if len(values) == 0 then Failed
    else if at(values, 0).name == w then Done(at(values, 0).value)
    else value_named(w, slice(values, 1, len(values)))
```

A value is held as what it is. An Integer is a `VInteger`, of any size,
whether its type is plain or `TU8`. A Real whose precision is not stated
is worked out in 64 bits, and is a `VReal`. A `TF32` is a `VF32`. A
`TNumber` is a `VInteger` or a `VReal`, whichever its value turned out
to be.

The rules:

- Integers are exact at any size. `+`, `-` and `*` never fail on them.
- In a `TU8` the answer must still fit: one below 0 or above 255 is a
  fault. A minus sign in front of a `TU8` is zero minus it, so it is a
  fault unless the number is zero.
- An Integer with a Real gives a Real. The Integer becomes the Real
  equal to it, and when there is none that is a fault.
- A `VReal` is rounded after each operation to 64 bits, and a `VF32` to
  32, to nearest, a tie going to the neighbour whose last binary digit
  is zero. A result too large to hold is a fault.
- `/` gives the true quotient: an Integer when it divides exactly, and
  otherwise the Real nearest to the quotient, rounded once. With a Real
  on either side it is a division of Reals.
- `div` and `mod` round down, and `quot` and `rem` toward zero. What is
  left is the first number less the quotient times the second.
- Dividing by zero is a fault, whichever way it is written.
- `<`, `<=`, `>` and `>=` compare two numbers as the numbers they are,
  with nothing rounded. `==` is a fault when a `TNumber` beside it
  turned out to be a Real.
- `and`, `or` and `implies` work out their right side only when the left
  does not settle the answer, and an `if` works out only the branch it
  takes. A fault in a part that is not worked out does not count.
- `at` and `char_at` count from zero, and asking for a place that is not
  there is a fault. So is a position that turned out to be a Real.
- `min` and `max` give their second argument only when it is strictly
  smaller, or strictly larger.

### Written numbers

A written Integer is that Integer. A written Real is the Real nearest to
what was written. `Real(n)` is n and a half, which 64 bits and 32 bits
both hold exactly. `Midway` is a little more than 1 and a 16777216th.
The nearest Real in 64 bits is exactly 1 and a 16777216th. In 32 bits
that falls halfway between 1 and the next number up, and the little more
decides it: the nearest is the next number up, whose bits are
1065353217.

So a written number that takes on `TF32` is rounded once, from its
digits. Rounding `Midway` to 64 bits and then to 32 gives 1 instead,
since a tie goes to the neighbour whose last binary digit is zero.

A written zero with a minus sign is the Integer zero. When it takes on
`TF32` it is the zero below zero.

```spec
define signed(d: f64, negative: bool) -> f64
  = if negative then -d else d

define signed_single(x: f32, negative: bool) -> f32
  = if negative then -x else x

-- A written number that has met no sized type it can take on.
define own_value(digits: Expr, negative: bool) -> Result
  = match digits
      | Integer(n) -> Done(VInteger(if negative then -n else n))
      | Huge       -> Done(VInteger(if negative then -9007199254740993 else 9007199254740993))
      | Real(n)    -> Done(VReal(signed(f64(2 * n + 1) / 2.0, negative)))
      | Midway     -> Done(VReal(signed(f64(16777217) / f64(16777216), negative)))
      | else       -> Failed

-- A written number that has taken on a sized type.
define taken(digits: Expr, negative: bool, t: Type) -> Result
  = match digits
      | Integer(n) -> if t == TU8 then Done(VInteger(n))
                      else Done(VF32(signed_single(f32(n), negative)))
      | Real(n)    -> Done(VF32(signed_single(f32(2 * n + 1) / 2.0, negative)))
      | Midway     -> Done(VF32(signed_single(f32_from_bits(1065353217), negative)))
      | else       -> Failed
```

### Integers

Division of Integers is built here from addition, subtraction,
multiplication and comparison. `times_into` counts how many times one
Integer goes into another, by doubling.

```spec
term Power: integer, 0..1200

-- Two to the power 64 is 18446744073709551616.
define two_to(k: Power) -> integer
  = if k == 0 then 1
    else if k < 64 then 2 * two_to(k - 1)
    else 18446744073709551616 * two_to(k - 64)

-- How many times b goes into a, with nothing below zero.
define times_into(a: integer, b: integer) -> integer
  where a >= 0 and b > 0
  = if a < b then 0
    else let twice = 2 * times_into(a, 2 * b) in
         if a - twice * b >= b then twice + 1 else twice

-- The quotient rounded toward zero.
define toward_zero(a: integer, b: integer) -> integer
  where b != 0
  = let size = times_into(abs(a), abs(b)) in
    if (a < 0) != (b < 0) then -size else size

-- The quotient rounded down.
define rounded_down(a: integer, b: integer) -> integer
  where b != 0
  = let q = toward_zero(a, b) in
    if q * b != a and (a < 0) != (b < 0) then q - 1 else q
```

When a division is not exact, its answer is the Real nearest to the true
quotient. A Real has 53 binary digits. So the top or the bottom is
doubled until the top holds the bottom at least two to the power 52
times and fewer than two to the power 53. The nearest Integer to that
many times, a half going to the even one, is then the 53 digits. The
doublings are undone at the end by a power of two, which is exact.

The smallest Real is two to the power -1074, and a quotient smaller than
53 digits of that has fewer digits. A quotient of two to the power 1024
or more after rounding is too large, and a fault.

```spec
term Scaled: Scale(top: integer, bottom: integer, power: integer)

define scaled(top: integer, bottom: integer, power: integer) -> Scaled
  where top > 0 and bottom > 0
  = if top >= bottom * two_to(53) then scaled(top, bottom * 2, power + 1)
    else if top < bottom * two_to(52) and power > -1074 then scaled(top * 2, bottom, power - 1)
    else Scale(top, bottom, power)

define is_odd(n: integer) -> bool
  where n >= 0
  = n - 2 * times_into(n, 2) == 1

-- The Integer nearest to top over bottom, a half going to the even one.
define nearest_count(top: integer, bottom: integer) -> integer
  where top >= 0 and bottom > 0
  = let whole = times_into(top, bottom) in
    let twice = (top - whole * bottom) * 2 in
    if twice > bottom or (twice == bottom and is_odd(whole)) then whole + 1 else whole

-- A count of at most 53 binary digits times two to a power, as a Real.
-- Two to the power 1074 is itself too large for a Real, so a division by
-- more than two to the power 1000 is done in two steps. Both are exact.
define counted(count: integer, power: integer) -> Result
  where 0 <= count and count <= two_to(53) and -1074 <= power and power <= 1100
  = if power < -1000 then Done(VReal(f64(count) / f64(two_to(1000)) / f64(two_to(-power - 1000))))
    else if power < 0 then Done(VReal(f64(count) / f64(two_to(-power))))
    else if count * two_to(power) >= two_to(1024) then Failed
    else Done(VReal(f64(count * two_to(power))))

define quotient(a: integer, b: integer) -> Result
  where b != 0
  = let q = toward_zero(a, b) in
    if q * b == a then Done(VInteger(q))
    else if abs(a) >= abs(b) * two_to(1100) then Failed
    else let s = scaled(abs(a), abs(b), 0) in
         let Done(VReal(size)) = counted(nearest_count(s.top, s.bottom), s.power) else Failed in
         Done(VReal(signed(size, (a < 0) != (b < 0))))

define whole_arithmetic(o: Operator, a: integer, b: integer) -> Result
  = match o
      | Add  -> Done(VInteger(a + b))
      | Sub  -> Done(VInteger(a - b))
      | Mul  -> Done(VInteger(a * b))
      | else -> if b == 0 then Failed
                else (match o
                        | Over -> quotient(a, b)
                        | Div  -> Done(VInteger(rounded_down(a, b)))
                        | Mod  -> Done(VInteger(a - rounded_down(a, b) * b))
                        | Quot -> Done(VInteger(toward_zero(a, b)))
                        | Rem  -> Done(VInteger(a - toward_zero(a, b) * b))
                        | else -> Failed)

-- In the 8-bit type the answer must still fit.
define fitted(v: V) -> Result
  = let VInteger(n) = v else Failed in
    if 0 <= n and n <= 255 then Done(v) else Failed
```

An Integer has a Real equal to it when, with every factor of two taken
out, what is left has at most 53 binary digits, and the Integer is
smaller than two to the power 1024.

```spec
define odd_part(n: integer) -> integer
  where n != 0
  = if n == 2 * toward_zero(n, 2) then odd_part(toward_zero(n, 2)) else n

define real_equal_to(n: integer) -> Result
  = if n == 0 then Done(VReal(0.0))
    else if abs(odd_part(n)) < two_to(53) and abs(n) < two_to(1024) then Done(VReal(f64(n)))
    else Failed
```

### Reals

A `VReal` is worked out in 64 bits. Each of `+`, `-`, `*` and `/` on two
of them is Shall's own, and gives the nearest Real to the exact answer.
What is decided here is when the answer would be too large, which has to
be known before the operation is done.

- A sum is too large when half the one and half the other make two to
  the power 1023 or more. Halving loses nothing that could matter.
- A product can only be too large when both numbers are 1 or more and
  one of them is large. Then each is first divided by two to the power
  600, which is exact, and the product of those says how large the real
  one would be.
- A quotient can only be too large when the bottom is less than 1. The
  top and the bottom are scaled the same way.

```spec
define real_sum(p: f64, q: f64) -> Result
  = if abs(p / 2.0 + q / 2.0) >= f64(two_to(1023)) then Failed
    else Done(VReal(p + q))

define real_product(p: f64, q: f64) -> Result
  = let large = f64(two_to(500)) in
    let scale = f64(two_to(600)) in
    if abs(p) < 1.0 or abs(q) < 1.0 or (abs(p) < large and abs(q) < large) then Done(VReal(p * q))
    else if abs((p / scale) * (q / scale)) >= 1.0 / f64(two_to(176)) then Failed
    else Done(VReal(p * q))

define real_quotient(p: f64, q: f64) -> Result
  where q != 0.0
  = let scale = f64(two_to(600)) in
    if abs(q) >= 1.0 or abs(p) < 1.0 / f64(two_to(51)) then Done(VReal(p / q))
    else if abs((p / scale) / (q * scale)) >= 1.0 / f64(two_to(176)) then Failed
    else Done(VReal(p / q))

define real_arithmetic(o: Operator, p: f64, q: f64) -> Result
  = match o
      | Add  -> real_sum(p, q)
      | Sub  -> real_sum(p, -q)
      | Mul  -> real_product(p, q)
      | Over -> if q == 0.0 then Failed else real_quotient(p, q)
      | else -> Failed
```

A `VF32` is worked out in 64 bits and the answer rounded to 32. For one
of `+`, `-`, `*`, `/` and the square root that is the same as rounding
the exact answer to 32 bits once, because 64 bits keep more than twice
the digits of 32. The answer is too large when its size is two to the
power 128 less two to the power 103, or more: that is halfway from the
largest number of 32 bits to the one that would follow it.

```spec
define single_limit() -> integer
  = two_to(128) - two_to(103)

-- A Real rounded to 32 bits.
define single_of(d: f64) -> Result
  = if abs(d) >= f64(single_limit()) then Failed else Done(VF32(f32(d)))

define single_arithmetic(o: Operator, x: f32, y: f32) -> Result
  = match o
      | Add  -> single_of(f64(x) + f64(y))
      | Sub  -> single_of(f64(x) - f64(y))
      | Mul  -> single_of(f64(x) * f64(y))
      | Over -> if y == 0.0 then Failed else single_of(f64(x) / f64(y))
      | else -> Failed
```

### Arithmetic

Before an operation, each side is carried to the type where the two
meet. An Integer carried to `TReal` becomes the Real equal to it, or is
a fault. A `VF32` carried to `TReal` or `TNumber` becomes the same
number in 64 bits. Nothing else changes.

Two Integers are then worked out as Integers, two `VF32` in 32 bits and
two `VReal` in 64. Only in a `TNumber` can an Integer still be beside a
Real: it becomes the Real equal to it, and the four words, which take
Integers only, are a fault.

```spec
define carried(v: V, need: Type) -> Result
  = match v
      | VInteger(n) -> if need == TReal then real_equal_to(n) else Done(v)
      | VF32(x)     -> if need == TReal or need == TNumber then Done(VReal(f64(x))) else Done(v)
      | else        -> Done(v)

term Values: Two(V, V)

define arithmetic(o: Operator, p: V, q: V) -> Result
  = match Two(p, q)
      | Two(VInteger(a), VInteger(b)) -> whole_arithmetic(o, a, b)
      | Two(VF32(x), VF32(y))         -> single_arithmetic(o, x, y)
      | Two(VReal(x), VReal(y))       -> real_arithmetic(o, x, y)
      | Two(VInteger(a), VReal(y))    -> let Done(VReal(x)) = real_equal_to(a) else Failed in
                                         real_arithmetic(o, x, y)
      | Two(VReal(x), VInteger(b))    -> let Done(VReal(y)) = real_equal_to(b) else Failed in
                                         real_arithmetic(o, x, y)
      | else                          -> Failed

-- A minus sign in front of a value of some type.
define opposite(t: Type, v: V) -> Result
  = match v
      | VInteger(n) -> if t == TU8 then fitted(VInteger(0 - n)) else Done(VInteger(0 - n))
      | VReal(d)    -> Done(VReal(-d))
      | VF32(x)     -> Done(VF32(-x))
      | else        -> Failed
```

### Comparison

An Integer and a Real are compared with nothing rounded. The Integer is
first compared with the Real rounded down, which is an Integer of
whatever size. When those are equal, the Real is the larger if it has
anything after its point.

```spec
term Order: Below | Level | Above | NoOrder

define stands(n: integer, d: f64) -> Order
  = let under = floor(d) in
    if n < under then Below
    else if n > under then Above
    else if abs(d) < f64(two_to(53)) and f64(under) < d then Below
    else Level

define turned(o: Order) -> Order
  = match o
      | Below -> Above
      | Above -> Below
      | else  -> o

define real_order(p: f64, q: f64) -> Order
  = if p < q then Below else if p > q then Above else Level

-- How one number stands to another.
define order(x: V, y: V) -> Order
  = match Two(x, y)
      | Two(VInteger(a), VInteger(b)) -> if a < b then Below else if a > b then Above else Level
      | Two(VInteger(a), VReal(q))    -> stands(a, q)
      | Two(VInteger(a), VF32(q))     -> stands(a, f64(q))
      | Two(VReal(p), VInteger(b))    -> turned(stands(b, p))
      | Two(VF32(p), VInteger(b))     -> turned(stands(b, f64(p)))
      | Two(VReal(p), VReal(q))       -> real_order(p, q)
      | Two(VReal(p), VF32(q))        -> real_order(p, f64(q))
      | Two(VF32(p), VReal(q))        -> real_order(f64(p), q)
      | Two(VF32(p), VF32(q))         -> real_order(f64(p), f64(q))
      | else                          -> NoOrder

define compared(o: Operator, how: Order) -> Result
  = if how == NoOrder then Failed
    else match o
      | Lt   -> Done(VBool(how == Below))
      | Le   -> Done(VBool(how != Above))
      | Gt   -> Done(VBool(how == Above))
      | Ge   -> Done(VBool(how != Below))
      | else -> Failed
```

Two values are the same when they are the same text, the same bool, the
same number, or lists of the same length whose items are the same. Two
numbers are the same when neither is below the other, so the two zeros
of a `TF32` are the same.

```spec
define same(x: V, y: V) -> bool
  = match Two(x, y)
      | Two(VText(s), VText(t)) -> s == t
      | Two(VBool(p), VBool(q)) -> p == q
      | Two(VList(p), VList(q)) -> same_items(p, q)
      | else                    -> order(x, y) == Level

define same_items(p: list of V, q: list of V) -> bool
  = len(p) == len(q)
    and (len(p) == 0
         or (same(at(p, 0), at(q, 0)) and same_items(slice(p, 1, len(p)), slice(q, 1, len(q)))))

define is_plain_real(v: V) -> bool
  = match v
      | VReal(_) -> true
      | else     -> false
```

### An operator and its two sides

Both sides are worked out, the left one first. A written number among
them is worked out as the type it took on.

```spec
define joined_values(x: V, y: V) -> Result
  = match Two(x, y)
      | Two(VText(s), VText(t)) -> Done(VText(s ++ t))
      | Two(VList(p), VList(q)) -> Done(VList(p ++ q))
      | else                    -> Failed

define operated(o: Operator, a: Type, b: Type, x: V, y: V) -> Result
  = match o
      | Add | Sub | Mul | Over | Div | Mod | Quot | Rem
             -> if not both_numbers(a, b) then Failed
                else let m = meet(a, b) in
                     let Done(p) = carried(x, m) else Failed in
                     let Done(q) = carried(y, m) else Failed in
                     let Done(v) = arithmetic(o, p, q) else Failed in
                     if m == TU8 and o != Over then fitted(v) else Done(v)
      | Join -> joined_values(x, y)
      | Eq   -> if is_plain_real(x) or is_plain_real(y) then Failed else Done(VBool(same(x, y)))
      | Ne   -> if is_plain_real(x) or is_plain_real(y) then Failed else Done(VBool(not same(x, y)))
      | Lt | Le | Gt | Ge -> compared(o, order(x, y))
      | else -> Failed
```

### Functions

Every argument is worked out before the function is. `f32` rounds an
Integer or a Real to 32 bits once, and is a fault when the nearest would
be too large. Handed a text, it reads the number the text says: digits,
or digits, a point and digits, with at most a minus sign in front. Any
other text is a fault. `u8` is a fault for an Integer that does not fit,
and for a `TNumber` that turned out to be a Real.

`sqrt` of an Integer is the root of the Real equal to it. The root of a
number below zero is a fault.

What `floor` and `sqrt` give for a Real, the text of a Real, and the
number a text says are Shall's own here. The numbers file, the doubles
file and the conversions file pin them.

```spec
define all_digits(t: text) -> bool
  = len(t) > 0 and (len(t) == 1 or all_digits(slice(t, 1, len(t)))) and contains("0123456789", char_at(t, 0))

-- Where the first point of a text is, or its length when it has none.
define point_of(t: text) -> integer
  = if len(t) == 0 or char_at(t, 0) == "." then 0
    else 1 + point_of(slice(t, 1, len(t)))

define read_single(t: text) -> Result
  = let size = if starts_with(t, "-") then slice(t, 1, len(t)) else t in
    let point = point_of(size) in
    let before = slice(size, 0, point) in
    if not all_digits(before) then Failed
    else if point < len(size) and not all_digits(slice(size, point + 1, len(size))) then Failed
    else if integer(before) >= single_limit() then Failed
    else Done(VF32(f32(t)))

define to_single(v: V) -> Result
  = match v
      | VInteger(n) -> if abs(n) >= single_limit() then Failed else Done(VF32(f32(n)))
      | VReal(d)    -> single_of(d)
      | VF32(_)     -> Done(v)
      | VText(t)    -> read_single(t)
      | else        -> Failed

define root(v: V) -> Result
  = match v
      | VInteger(n) -> let Done(VReal(d)) = real_equal_to(n) else Failed in root(VReal(d))
      | VReal(d)    -> if d < 0.0 then Failed else Done(VReal(sqrt(d)))
      | VF32(x)     -> if x < 0.0 then Failed else single_of(sqrt(f64(x)))
      | else        -> Failed

define of_one(f: Function, x: V) -> Result
  = match f
      | Abs    -> (match x
                     | VInteger(n) -> Done(VInteger(abs(n)))
                     | VReal(d)    -> Done(VReal(abs(d)))
                     | VF32(s)     -> Done(VF32(abs(s)))
                     | else        -> Failed)
      | Floor  -> (match x
                     | VInteger(_) -> Done(x)
                     | VReal(d)    -> Done(VInteger(floor(d)))
                     | VF32(s)     -> Done(VInteger(floor(s)))
                     | else        -> Failed)
      | ToText -> (match x
                     | VInteger(n) -> Done(VText(text(n)))
                     | VReal(d)    -> Done(VText(text(d)))
                     | VF32(s)     -> Done(VText(text(s)))
                     | else        -> Failed)
      | Len    -> (match x
                     | VText(t)     -> Done(VInteger(len(t)))
                     | VList(items) -> Done(VInteger(len(items)))
                     | else         -> Failed)
      | Sqrt   -> root(x)
      | ToF32  -> to_single(x)
      | ToU8   -> fitted(x)
      | else   -> Failed

define of_two(f: Function, m: Type, x: V, y: V) -> Result
  = match f
      | Min | Max -> if not is_number(m) then Failed
                     else let Done(p) = carried(x, m) else Failed in
                          let Done(q) = carried(y, m) else Failed in
                          if order(q, p) == (if f == Min then Below else Above) then Done(q) else Done(p)
      | At        -> let VList(items) = x else Failed in
                     let VInteger(i) = y else Failed in
                     if 0 <= i and i < len(items) then Done(at(items, i)) else Failed
      | CharAt    -> let VText(t) = x else Failed in
                     let VInteger(i) = y else Failed in
                     if 0 <= i and i < len(t) then Done(VText(char_at(t, i))) else Failed
      | Contains  -> let VText(s) = x else Failed in
                     let VText(t) = y else Failed in
                     Done(VBool(contains(s, t)))
      | else      -> Failed
```

### The value of a tree

`run` gives the value of an expression among some names. A part that is
a fault makes the whole a fault, unless it is never worked out.

`value_beside` gives the value of one part of several, where `beside` is
the type the parts that are not written numbers met in. `values_from`
does so for each argument from position i on.

```spec
define value_beside(e: Expr, names: list of Name, values: list of Bound, beside: Type) -> Result
  = let Wrote(digits, negative) = as_written(e) else run(e, names, values) in
    if takes_on(digits, negative, beside) then taken(digits, negative, beside)
    else own_value(digits, negative)

define values_from(args: Args, i: Position, names: list of Name, values: list of Bound, beside: Type) -> Result
  = if i >= len(args) then Done(VList([]))
    else let Done(v) = value_beside(at(args, i), names, values, beside) else Failed in
         let Done(VList(rest)) = values_from(args, i + 1, names, values, beside) else Failed in
         Done(VList([v] ++ rest))

define all_carried(items: list of V, need: Type) -> Result
  = if len(items) == 0 then Done(VList([]))
    else let Done(first) = carried(at(items, 0), need) else Failed in
         let Done(VList(rest)) = all_carried(slice(items, 1, len(items)), need) else Failed in
         Done(VList([first] ++ rest))

-- The type a written argument of a function meets.
define meets(f: Function, args: Args, given: Types) -> Type
  where len(given) == len(args)
  = match f
      | Min | Max -> others(args, given)
      | ToF32     -> TF32
      | ToU8      -> TU8
      | else      -> TAny

define applied(f: Function, args: Args, names: list of Name, values: list of Bound) -> Result
  = let Each(given) = types_from(args, 0, names) else Failed in
    let Well(gives) = function_type(f, args, given) else Failed in
    let Done(VList(v)) = values_from(args, 0, names, values, meets(f, args, given)) else Failed in
    if len(v) == 1 then of_one(f, at(v, 0))
    else if len(v) == 2 then of_two(f, gives, at(v, 0), at(v, 1))
    else Failed

define run(e: Expr, names: list of Name, values: list of Bound) -> Result
  = match e
      | Integer(_) | Real(_) | Huge | Midway -> own_value(e, false)
      | Bool(b)       -> Done(VBool(b))
      | Text(w)       -> Done(VText(w))
      | Var(w)        -> value_named(w, values)
      | Neg(x)        -> (match as_written(e)
                            | Wrote(digits, negative) -> own_value(digits, negative)
                            | NotWritten -> let Well(t) = type_in(x, names) else Failed in
                                            let Done(v) = run(x, names, values) else Failed in
                                            opposite(t, v))
      | Not(x)        -> let Done(VBool(b)) = run(x, names, values) else Failed in
                         Done(VBool(not b))
      | Bin(o, l, r)  -> (match o
                            | And     -> let Done(VBool(left)) = run(l, names, values) else Failed in
                                         if left then run(r, names, values) else Done(VBool(false))
                            | Or      -> let Done(VBool(left)) = run(l, names, values) else Failed in
                                         if left then Done(VBool(true)) else run(r, names, values)
                            | Implies -> let Done(VBool(left)) = run(l, names, values) else Failed in
                                         if left then run(r, names, values) else Done(VBool(true))
                            | else    -> let Well(a) = type_in(l, names) else Failed in
                                         let Well(b) = type_in(r, names) else Failed in
                                         let beside = others([l, r], [a, b]) in
                                         let Done(x) = value_beside(l, names, values, beside) else Failed in
                                         let Done(y) = value_beside(r, names, values, beside) else Failed in
                                         operated(o, settled(l, a, beside), settled(r, b, beside), x, y))
      | If(c, t, f)   -> let Done(VBool(yes)) = run(c, names, values) else Failed in
                         let Well(a) = type_in(t, names) else Failed in
                         let Well(b) = type_in(f, names) else Failed in
                         let Well(shared) = unified([t, f], [a, b]) else Failed in
                         let Done(v) = value_beside(if yes then t else f, names, values, others([t, f], [a, b])) else Failed in
                         carried(v, shared)
      | Let(w, v, b)  -> let Well(t) = type_in(v, names) else Failed in
                         let Done(x) = run(v, names, values) else Failed in
                         run(b, [Named(w, t)] ++ names, [Holds(w, x)] ++ values)
      | List(args)    -> let Each(given) = types_from(args, 0, names) else Failed in
                         let Well(shared) = unified(args, given) else Failed in
                         let Done(VList(items)) = values_from(args, 0, names, values, others(args, given)) else Failed in
                         all_carried(items, shared)
      | Call(f, args) -> applied(f, args, names, values)

requirement value_of(e: Expr) -> Outcome
  = if type_of(e) == IllTyped then Ill
    else let Done(v) = run(e, given_names(), given_values()) else Fault in
         Gives(v)
```

Integers are exact at any size.

```spec
example value_of(Bin(Add, Var("a"), Bin(Mul, Integer(2), Integer(5)))) = Gives(VInteger(3))
example value_of(Bin(Mul, Bin(Mul, Huge, Huge), Huge)) = Gives(VInteger(730750818665451702490757660178213618792745926657))
example value_of(Bin(Sub, Integer(3), Integer(5))) = Gives(VInteger(-2))
```

`/` gives the true quotient. Three goes into `Huge` exactly. Seven does
not, and the Reals near that quotient are a quarter apart.

```spec
example value_of(Bin(Over, Integer(6), Integer(2))) = Gives(VInteger(3))
example value_of(Bin(Over, Integer(7), Integer(2))) = Gives(VReal(3.5))
example value_of(Bin(Over, Neg(Integer(7)), Integer(2))) = Gives(VReal(-3.5))
example value_of(Bin(Over, Integer(1), Integer(10))) = Gives(VReal(0.1))
example value_of(Bin(Over, Integer(1), Integer(3))) = Gives(VReal(0.3333333333333333))
example value_of(Bin(Over, Huge, Integer(3))) = Gives(VInteger(3002399751580331))
example value_of(Bin(Over, Huge, Integer(7))) = Gives(VReal(1286742750677284.75))
example value_of(Bin(Over, Var("a"), Integer(2))) = Gives(VReal(-3.5))
example value_of(Bin(Over, Var("a"), Integer(7))) = Gives(VInteger(-1))
example value_of(Bin(Over, Var("d"), Integer(5))) = Gives(VInteger(50))
example value_of(Bin(Over, Var("d"), Integer(4))) = Gives(VReal(62.5))
example value_of(Bin(Over, Real(1), Real(0))) = Gives(VReal(3.0))
example value_of(Bin(Over, Integer(6), Real(1))) = Gives(VReal(4.0))
example value_of(Bin(Over, Var("e"), Integer(3))) = Gives(VF32(0.033333335))
example value_of(Bin(Over, Var("a"), Integer(0))) = Fault
example value_of(Bin(Over, Real(1), Integer(0))) = Fault
example value_of(Bin(Over, Var("e"), Integer(0))) = Fault
```

`div` and `mod` round down, `quot` and `rem` toward zero.

```spec
example value_of(Bin(Div, Neg(Integer(7)), Integer(2))) = Gives(VInteger(-4))
example value_of(Bin(Mod, Neg(Integer(7)), Integer(2))) = Gives(VInteger(1))
example value_of(Bin(Quot, Neg(Integer(7)), Integer(2))) = Gives(VInteger(-3))
example value_of(Bin(Rem, Neg(Integer(7)), Integer(2))) = Gives(VInteger(-1))
example value_of(Bin(Div, Integer(7), Neg(Integer(2)))) = Gives(VInteger(-4))
example value_of(Bin(Mod, Integer(7), Neg(Integer(2)))) = Gives(VInteger(-1))
example value_of(Bin(Quot, Integer(7), Neg(Integer(2)))) = Gives(VInteger(-3))
example value_of(Bin(Rem, Integer(7), Neg(Integer(2)))) = Gives(VInteger(1))
example value_of(Bin(Div, Neg(Integer(7)), Neg(Integer(2)))) = Gives(VInteger(3))
example value_of(Bin(Mod, Neg(Integer(7)), Neg(Integer(2)))) = Gives(VInteger(-1))
example value_of(Bin(Quot, Neg(Integer(7)), Neg(Integer(2)))) = Gives(VInteger(3))
example value_of(Bin(Rem, Neg(Integer(7)), Neg(Integer(2)))) = Gives(VInteger(-1))
example value_of(Bin(Div, Neg(Integer(6)), Integer(2))) = Gives(VInteger(-3))
example value_of(Bin(Mod, Neg(Integer(6)), Integer(2))) = Gives(VInteger(0))
example value_of(Bin(Div, Var("a"), Integer(2))) = Gives(VInteger(-4))
example value_of(Bin(Mod, Var("a"), Integer(2))) = Gives(VInteger(1))
example value_of(Bin(Quot, Var("a"), Integer(2))) = Gives(VInteger(-3))
example value_of(Bin(Rem, Var("a"), Integer(2))) = Gives(VInteger(-1))
example value_of(Bin(Div, Var("a"), Integer(0))) = Fault
example value_of(Bin(Mod, Var("a"), Integer(0))) = Fault
example value_of(Bin(Quot, Var("a"), Integer(0))) = Fault
example value_of(Bin(Rem, Var("a"), Integer(0))) = Fault
```

In a sized type the answer must fit. d is 250. A written 5 beside it is
a `TU8`, so the sum must fit. A written -6 is not one, and neither is a
name for 6, so those sums are of Integers.

```spec
example value_of(Bin(Add, Var("d"), Integer(5))) = Gives(VInteger(255))
example value_of(Bin(Add, Var("d"), Integer(6))) = Fault
example value_of(Bin(Add, Var("d"), Neg(Integer(6)))) = Gives(VInteger(244))
example value_of(Let("a", Integer(6), Bin(Add, Var("d"), Var("a")))) = Gives(VInteger(256))
example value_of(Bin(Sub, Integer(3), Var("d"))) = Fault
example value_of(Bin(Sub, Var("a"), Var("d"))) = Gives(VInteger(-257))
example value_of(Bin(Mul, Var("d"), Integer(2))) = Fault
example value_of(Bin(Mod, Var("d"), Integer(7))) = Gives(VInteger(5))
example value_of(Neg(Var("d"))) = Fault
example value_of(Neg(Bin(Sub, Var("d"), Var("d")))) = Gives(VInteger(0))
example value_of(Call(ToU8, [Bin(Add, Var("d"), Var("a"))])) = Gives(VInteger(243))
example value_of(Call(ToU8, [Bin(Mul, Var("d"), Var("a"))])) = Fault
example value_of(Call(ToU8, [Bin(Over, Integer(6), Integer(3))])) = Gives(VInteger(2))
example value_of(Call(ToU8, [Bin(Over, Var("a"), Integer(2))])) = Fault
example value_of(Call(ToU8, [Neg(Integer(1))])) = Fault
```

In 32 bits each operation is rounded on its own. e is the number of 32
bits nearest to a tenth. A written 7 beside it is a `TF32`, and seven
times e is rounded to 32 bits. The name a holds -7 as an Integer, so
there the product is a Real in 64 bits, which holds it exactly.

```spec
example value_of(Bin(Mul, Var("e"), Integer(7))) = Gives(VF32(0.7))
example value_of(Bin(Mul, Var("e"), Var("a"))) = Gives(VReal(-0.7000000104308128))
example value_of(Bin(Add, Var("e"), Real(0))) = Gives(VF32(0.6))
example value_of(Bin(Add, Var("d"), Var("e"))) = Gives(VReal(250.10000000149012))
example value_of(Bin(Eq, Var("e"), Real(0))) = Gives(VBool(false))
example value_of(Bin(Eq, Call(ToF32, [Real(0)]), Real(0))) = Gives(VBool(true))
example value_of(Bin(Mul, Neg(Integer(0)), Var("e"))) = Gives(VF32(-0.0))
example value_of(Bin(Mul, Call(ToF32, [Bin(Mul, Huge, Huge)]), Call(ToF32, [Bin(Mul, Huge, Huge)]))) = Fault
example value_of(Call(ToF32, [Bin(Mul, Bin(Mul, Huge, Huge), Huge)])) = Fault
```

A written number takes on `TF32` in one rounding. `Midway` handed to the
name of the type is the number above 1. Named first, it is a Real, and
rounding that to 32 bits gives 1.

```spec
example value_of(Call(ToF32, [Midway])) = Gives(VF32(1.0000001))
example value_of(Let("a", Midway, Call(ToF32, [Var("a")]))) = Gives(VF32(1.0))
example value_of(Midway) = Gives(VReal(1.000000059604644775390625))
example value_of(Bin(Add, Var("e"), Midway)) = Gives(VF32(1.1000001))
example value_of(Bin(Lt, Call(ToF32, [Midway]), Midway)) = Gives(VBool(false))
example value_of(Let("a", Midway, Bin(Lt, Var("a"), Call(ToF32, [Midway])))) = Gives(VBool(true))
example value_of(Call(ToF32, [Neg(Midway)])) = Gives(VF32(-1.0000001))
example value_of(Call(ToF32, [Huge])) = Gives(VF32(9007199254740992.0))
```

An Integer beside a Real becomes the Real equal to it. No Real is equal
to `Huge`. One is equal to the Integer after it. A comparison changes
neither side, so it is no fault.

```spec
example value_of(Bin(Add, Var("a"), Real(1))) = Gives(VReal(-5.5))
example value_of(Bin(Mul, Real(1), Integer(2))) = Gives(VReal(3.0))
example value_of(Bin(Add, Huge, Real(0))) = Fault
example value_of(Bin(Mul, Var("e"), Huge)) = Fault
example value_of(Bin(Add, Bin(Add, Huge, Integer(1)), Real(0))) = Gives(VReal(9007199254740994.0))
example value_of(Bin(Lt, Huge, Real(0))) = Gives(VBool(false))
example value_of(Bin(Gt, Huge, Call(ToF32, [Huge]))) = Gives(VBool(true))
example value_of(Call(Sqrt, [Huge])) = Fault
example value_of(List([Huge, Real(0)])) = Fault
```

A `TNumber` is an Integer or a Real, as its value turns out.

```spec
example value_of(Bin(Add, Bin(Over, Integer(6), Integer(2)), Integer(1))) = Gives(VInteger(4))
example value_of(Bin(Add, Bin(Over, Integer(7), Integer(2)), Integer(1))) = Gives(VReal(4.5))
example value_of(Bin(Eq, Bin(Over, Integer(6), Integer(2)), Integer(3))) = Gives(VBool(true))
example value_of(Bin(Eq, Bin(Over, Integer(7), Integer(2)), Integer(3))) = Fault
example value_of(Bin(Lt, Bin(Over, Integer(7), Integer(2)), Integer(3))) = Gives(VBool(false))
example value_of(Bin(Div, Bin(Over, Integer(6), Integer(2)), Integer(2))) = Gives(VInteger(1))
example value_of(Bin(Div, Bin(Over, Integer(7), Integer(2)), Integer(2))) = Fault
example value_of(Bin(Eq, List([Bin(Add, Bin(Over, Integer(7), Integer(2)), Bin(Over, Integer(7), Integer(2)))]), List([Integer(7)]))) = Gives(VBool(true))
example value_of(Bin(Eq, List([Real(1)]), List([Real(1)]))) = Gives(VBool(true))
```

A part that is not worked out is no fault.

```spec
example value_of(Bin(Or, Var("c"), Bin(Eq, Bin(Over, Integer(1), Integer(0)), Integer(1)))) = Gives(VBool(true))
example value_of(Bin(And, Var("c"), Bin(Eq, Bin(Over, Integer(1), Integer(0)), Integer(1)))) = Fault
example value_of(Bin(And, Not(Var("c")), Bin(Eq, Bin(Over, Integer(1), Integer(0)), Integer(1)))) = Gives(VBool(false))
example value_of(Bin(Implies, Not(Var("c")), Bin(Eq, Bin(Over, Integer(1), Integer(0)), Integer(1)))) = Gives(VBool(true))
example value_of(Bin(Implies, Var("c"), Bin(Eq, Bin(Over, Integer(1), Integer(0)), Integer(1)))) = Fault
example value_of(If(Var("c"), Integer(1), Bin(Over, Integer(1), Integer(0)))) = Gives(VInteger(1))
example value_of(If(Var("c"), Integer(1), Bin(Add, Huge, Real(0)))) = Gives(VReal(1.0))
example value_of(If(Not(Var("c")), Integer(1), Bin(Over, Integer(1), Integer(0)))) = Fault
```

Positions, functions, lists and names.

```spec
example value_of(Call(CharAt, [Var("b"), Integer(1)])) = Gives(VText("b"))
example value_of(Call(CharAt, [Var("b"), Integer(2)])) = Fault
example value_of(Call(CharAt, [Var("b"), Neg(Integer(1))])) = Fault
example value_of(Call(At, [List([Text("a"), Text("b")]), Bin(Over, Integer(2), Integer(2))])) = Gives(VText("b"))
example value_of(Call(At, [List([Text("a"), Text("b")]), Bin(Over, Integer(1), Integer(2))])) = Fault
example value_of(Call(At, [List([Text("a"), Text("b")]), Var("d")])) = Fault
example value_of(Call(Sqrt, [Real(2)])) = Gives(VReal(1.5811388300841898))
example value_of(Call(Sqrt, [Call(ToF32, [Real(2)])])) = Gives(VF32(1.5811388))
example value_of(Call(Sqrt, [Integer(16)])) = Gives(VReal(4.0))
example value_of(Call(Sqrt, [Neg(Real(2))])) = Fault
example value_of(Call(Sqrt, [Var("a")])) = Fault
example value_of(Neg(Var("a"))) = Gives(VInteger(7))
example value_of(Call(Abs, [Var("a")])) = Gives(VInteger(7))
example value_of(Call(Floor, [Neg(Real(2))])) = Gives(VInteger(-3))
example value_of(Call(Floor, [Var("a")])) = Gives(VInteger(-7))
example value_of(Call(Abs, [Neg(Real(2))])) = Gives(VReal(2.5))
example value_of(Call(Min, [Var("a"), Real(2)])) = Gives(VReal(-7.0))
example value_of(Call(Max, [Var("a"), Real(2)])) = Gives(VReal(2.5))
example value_of(Call(Max, [Var("d"), Integer(5)])) = Gives(VInteger(250))
example value_of(Call(Min, [Call(ToF32, [Neg(Integer(0))]), Call(ToF32, [Integer(0)])])) = Gives(VF32(-0.0))
example value_of(Call(ToText, [Bin(Over, Integer(6), Integer(2))])) = Gives(VText("3"))
example value_of(Call(ToText, [Bin(Over, Integer(7), Integer(2))])) = Gives(VText("3.5"))
example value_of(Call(ToText, [Bin(Mul, Real(1), Integer(2))])) = Gives(VText("3.0"))
example value_of(Call(ToF32, [Call(ToText, [Real(2)])])) = Gives(VF32(2.5))
example value_of(Call(ToF32, [Var("b")])) = Fault
example value_of(Bin(Join, List([]), List([Integer(1), Var("a")]))) = Gives(VList([VInteger(1), VInteger(-7)]))
example value_of(List([Integer(1), Real(1)])) = Gives(VList([VReal(1.0), VReal(1.5)]))
example value_of(List([Var("d"), Var("e")])) = Gives(VList([VReal(250.0), VReal(0.10000000149011612)]))
example value_of(Let("a", Text("c"), Bin(Join, Var("a"), Var("b")))) = Gives(VText("cab"))
example value_of(Bin(Add, Var("a"), Var("b"))) = Ill
example value_of(Bin(Eq, Real(1), Real(1))) = Ill
```

A Real too large for 64 bits is a fault. Here a is made seven times two
to the power 106, below zero, and squared three times over.

```spec
example value_of(Let("a", Bin(Mul, Call(ToF32, [Bin(Mul, Huge, Huge)]), Var("a")),
                 Let("a", Bin(Mul, Var("a"), Var("a")),
                 Let("a", Bin(Mul, Var("a"), Var("a")),
                 Let("a", Bin(Mul, Var("a"), Var("a")),
                 Bin(Lt, Bin(Mul, Var("a"), Real(1)), Bin(Mul, Var("a"), Real(2)))))))) = Gives(VBool(true))

example value_of(Let("a", Bin(Mul, Call(ToF32, [Bin(Mul, Huge, Huge)]), Var("a")),
                 Let("a", Bin(Mul, Var("a"), Var("a")),
                 Let("a", Bin(Mul, Var("a"), Var("a")),
                 Let("a", Bin(Mul, Var("a"), Var("a")),
                 Bin(Mul, Var("a"), Var("a"))))))) = Fault
```

## What always holds

The value an expression gives belongs to the type the checker gave it.

```spec
define belongs(v: V, t: Type) -> bool
  = match v
      | VInteger(n)  -> t == TInteger or t == TNumber or (t == TU8 and 0 <= n and n <= 255)
      | VReal(_)     -> t == TReal or t == TNumber
      | VF32(_)      -> t == TF32
      | VText(_)     -> t == TText
      | VBool(_)     -> t == TBool
      | VList(items) -> (let TList(item) = t else false in all_belong(items, item))

define all_belong(items: list of V, t: Type) -> bool
  = len(items) == 0 or (belongs(at(items, 0), t) and all_belong(slice(items, 1, len(items)), t))

property for all e: Expr:
  let Gives(v) = value_of(e) else true in
  let Well(t) = type_of(e) else false in
  belongs(v, t)
```

An expression has a value, or is a fault, exactly when it is well typed.
Reading a tree back changes neither its type nor what it gives.

```spec
property for all e: Expr: (type_of(e) == IllTyped) == (value_of(e) == Ill)
property for all e: Expr: type_of(parsed(e)) == type_of(e)
property for all e: Expr: value_of(parsed(e)) == value_of(e)
```

## Not checked

- What the parser does with text that is not an expression. Only text
  that `written` produces is read back.
- Numbers above 20 other than `Huge`, written Reals other than a number
  and a half and `Midway`, and names longer than one letter. The trees
  here do not hold them.
- The nine types for a number these trees do not reach, and the
  functions not listed in `Function`: `ceil`, `trunc` and `round`,
  `slice`, `starts_with`, `ends_with`, `code`, `char`, `bits` and the
  names of the other types. The files for numbers, conversions, slices
  and bits pin those.
- `within`. The file for tolerance pins it.
- Terms with cases, `match`, and one requirement calling another. Those
  need a whole spec around the expression, not an expression alone.
- A sum or a quotient of Reals too large for 64 bits, and a quotient of
  Integers too large or too small for a Real. `value_of` says what each
  is, but a tree that reaches one is too deep to be made up and too long
  to write here. One product that is too large is among the examples.
- An unknown name. Every name a tree can hold is given.
- Whether an implementation refuses a tree that breaks its terms. Shall
  does not yet invent broken values for a term with cases.

## Open questions

- [x] How can expressions be generated? As trees, since random text is almost never an expression.
- [x] How is the parser checked without a second parser? By writing a tree out with the fewest parentheses and requiring it to come back as itself.
- [x] Does every tree come back as itself? No. A minus sign in front of a written number is part of it, so pairs of them cancel. Matching the parser found the pairs; the rule here records what the parser does, since the type and the value are the same.
- [x] Is minus zero read back as zero? No. The minus sign stays, because a written zero with one is the zero below zero once it takes on a sized type for a Real.
- [x] What names may an expression use? The letters a to e: an Integer, a text, a bool, a number of 8 bits and a number of 32 bits, plus any a `let` adds.
- [x] What is the type of an empty list's items? `TAny`, which agrees with any type. Among numbers it counts as a Number.
- [x] Is a name for a written number a written number? No. It has the type the number was written as, and takes on nothing.
- [x] May two lists of Reals be compared with `==`? Yes. The refusal looks at the two sides only, and a list is not a Real.
- [x] Do a list of Integers and a list of Reals make a list of lists? No. Lists agree only when no item has to be changed, and an Integer would have to become a Real.
- [x] How is 32-bit arithmetic stated without assuming it? In 64 bits, with the answer rounded to 32. For one operation that is the same as rounding once.
