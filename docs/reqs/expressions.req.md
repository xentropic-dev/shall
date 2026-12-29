# Expressions

An expression is the part of a requirement after its `=`. This file says
how an expression is written and read, what type it has, and what value
it gives. The parser, the type checker and the evaluator in the tool are
matched against it.

`written`, `parsed` and `type_of` are written in Shall. `value_of` is
written in Python, for the reason given in the tokenizer's file: Shall
cannot yet describe all of itself, and Python shares nothing with the
code being checked.

## An expression as a tree

Shall cannot invent source text that happens to be a valid expression,
but it can invent trees. So every requirement here takes an `Expr`: the
tree an expression stands for.

```spec
term Small: integer, 0..20
term Word:  text, 1..1 chars of "abc"

term Operator:
  | Implies | Or | And
  | Eq | Ne | Lt | Le | Gt | Ge
  | Join
  | Add | Sub
  | Mul | Div | Rem

term Function:
  | Min | Max | Abs | Len | Floor | ToF32 | ToText | CharAt | At | Sqrt | Contains

term Args: list of Expr, 0..3 items

term Expr:
  | Int(Small)
  | Float(Small)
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

A float in a tree is its number and a half, so that it is never a whole
number: the float holding 3 is 3.5. `Join` is the operator written `++`.
Names are a single letter, a, b or c.

```python
def kind(e):
    return next(iter(e))


def parts(e):
    return e[kind(e)]
```

## Writing and reading

Operators bind in this order, loosest first: `implies`; `or`; `and`;
`not`; the comparisons; `++`; `+` and `-`; `*`, `/` and `rem`. The
words `div`, `mod`, `quot` and `rem` bind like `*`. A minus
sign in front of a value binds tighter than all of them. Operators of
the same strength group from the left, except `implies`, which groups
from the right. An `if` or a `let` reaches as far right as it can, so
inside anything else it needs parentheses.

`written` gives an expression as source text with only the parentheses
those rules make necessary. `parsed` gives the tree the parser makes of
that text. The two together pin the rules down: if the parser bound
anything differently, a tree would not come back as itself.

Some trees do not come back as themselves. Minus signs directly in front
of a number are folded into it, so two of them cancel and the tree for
minus minus 3 comes back as plain 3. Zero has no negative, so minus zero
comes back as plain zero. The value is the same either way.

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
      | Div     -> 8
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
      | Div     -> "/"
      | Rem     -> "rem"

define function_name(f: Function) -> text
  = match f
      | Min      -> "min"
      | Max      -> "max"
      | Abs      -> "abs"
      | Len      -> "len"
      | Floor    -> "floor"
      | ToF32    -> "f32"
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
      | Int(n)        -> true
      | Float(n)      -> true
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
      | Int(n)        -> text(n)
      | Float(n)      -> text(n) ++ ".5"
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

`parsed` reads every part of a tree, and folds a minus sign once what is
under it has been read.

```spec
define is_number(e: Expr) -> bool
  = match e
      | Int(n)   -> true
      | Float(n) -> true
      | else     -> false

-- What the parser gives for a minus sign in front of a tree it has read.
define negated(inner: Expr) -> Expr
  = if inner == Int(0) then inner
    else (match inner
            | Neg(x) -> if is_number(x) then x else Neg(inner)
            | else   -> Neg(inner))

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
example written(Bin(Add, Int(1), Bin(Mul, Int(2), Int(3)))) = "1 + 2 * 3"
example written(Bin(Mul, Bin(Add, Int(1), Int(2)), Int(3))) = "(1 + 2) * 3"
example written(Bin(Sub, Int(1), Bin(Sub, Int(2), Int(3)))) = "1 - (2 - 3)"
example written(Bin(Sub, Bin(Sub, Int(1), Int(2)), Int(3))) = "1 - 2 - 3"
example written(Bin(Implies, Var("c"), Bin(Implies, Var("c"), Var("c")))) = "c implies c implies c"
example written(Bin(Implies, Bin(Implies, Var("c"), Var("c")), Var("c"))) = "(c implies c) implies c"
example written(Not(Bin(Eq, Var("a"), Int(1)))) = "not a == 1"
example written(Not(Bin(And, Var("c"), Var("c")))) = "not (c and c)"
example written(Bin(And, Not(Var("c")), Var("c"))) = "not c and c"
example written(Bin(Eq, Not(Var("c")), Var("c"))) = "(not c) == c"
example written(Bin(Sub, Var("a"), Neg(Neg(Int(1))))) = "a - - -1"
example written(Neg(Bin(Add, Int(1), Float(2)))) = "-(1 + 2.5)"
example written(Bin(Add, If(Var("c"), Int(1), Int(2)), Int(3))) = "(if c then 1 else 2) + 3"
example written(Let("a", If(Var("c"), Int(1), Int(2)), Var("a"))) = "let a = if c then 1 else 2 in a"
example written(Call(At, [List([Text("a"), Text("b")]), Int(0)])) = "at([\"a\", \"b\"], 0)"

example parsed(Neg(Int(0))) = Int(0)
example parsed(Neg(Neg(Int(0)))) = Int(0)
example parsed(Neg(Int(1))) = Neg(Int(1))
example parsed(Neg(Neg(Int(1)))) = Int(1)
example parsed(Neg(Neg(Neg(Float(1))))) = Neg(Float(1))
example parsed(Neg(Neg(Var("a")))) = Neg(Neg(Var("a")))
```

## Types

Every expression is either well typed, with one type, or ill typed.
Three names are already given: a is an int, b is a text and c is a bool.
A `let` adds a name for its body; any other name is unknown, which makes
the expression ill typed.

```spec
term Type: TInt | TF32 | TText | TBool | TList(Type) | TAny

term Checked: Well(Type) | IllTyped
```

The rules:

- Arithmetic needs two ints or two f32s, never one of each, and gives the
  same. `rem` needs two ints.
- `++` joins two texts or two lists of the same kind.
- `==` and `!=` need two values of the same type. The other comparisons
  need two ints or two f32s.
- `and`, `or`, `implies` and `not` need bools. A minus sign needs an int
  or an f32.
- The condition of an `if` is a bool, and its two branches have the same
  type.
- Every item of a list has the same type. The items of an empty list are
  `TAny`, which agrees with any type.
- A function needs the number and types of arguments it is declared with.

Two types agree when there is one type both can be, and `meet` gives it.
`TAny` can be any type, and two lists agree when their items do. So an
empty list agrees with a list of ints, and the two together are a list
of ints. When there is no such type, `meet` gives `IllTyped`.

```spec
term Pair: Both(Type, Type)

define meet(a: Type, b: Type) -> Checked
  = match Both(a, b)
      | Both(TAny, t)            -> Well(t)
      | Both(t, TAny)            -> Well(t)
      | Both(TList(x), TList(y)) -> let Well(item) = meet(x, y) else IllTyped in
                                    Well(TList(item))
      | else                     -> well_if(a == b, a)

define well_if(ok: bool, t: Type) -> Checked
  = if ok then Well(t) else IllTyped

define is_numeric(t: Type) -> bool
  = match t
      | TInt | TF32 -> true
      | else        -> false

-- What `++` can join, and what `len` can measure.
define has_length(t: Type) -> bool
  = match t
      | TText | TList(_) -> true
      | else             -> false
```

An operator is given the types of its two sides. The arithmetic and the
ordering comparisons want the very same type on both sides, so a value
whose type is `TAny` will not do for them. `++`, `==` and `!=` only want
the two sides to agree.

```spec
define operator_type(o: Operator, a: Type, b: Type) -> Checked
  = match o
      | Add | Sub | Mul | Div -> well_if(a == b and is_numeric(a), a)
      | Rem                   -> well_if(a == TInt and b == TInt, TInt)
      | Join                  -> let Well(both) = meet(a, b) else IllTyped in
                                 well_if(has_length(both), both)
      | Eq | Ne               -> let Well(_) = meet(a, b) else IllTyped in
                                 Well(TBool)
      | Lt | Le | Gt | Ge     -> well_if(a == b and is_numeric(a), TBool)
      | Implies | Or | And    -> well_if(a == TBool and b == TBool, TBool)
```

A function is given the types of its arguments, in order. Most functions
take one fixed list of types. `min`, `max` and `abs` work on ints and on
f32s and give what they were given, `len` measures a text or any list,
and `at` gives an item of whatever list it is handed.

```spec
term Types: list of Type, 0..3 items

define declared(given: Types, takes: Types, gives: Type) -> Checked
  = well_if(given == takes, gives)

define function_type(f: Function, given: Types) -> Checked
  = match f
      | Min | Max -> if given == [TInt, TInt] or given == [TF32, TF32]
                     then Well(at(given, 0)) else IllTyped
      | Abs       -> if given == [TInt] or given == [TF32]
                     then Well(at(given, 0)) else IllTyped
      | Len       -> if len(given) == 1 and has_length(at(given, 0))
                     then Well(TInt) else IllTyped
      | At        -> if len(given) == 2 and at(given, 1) == TInt
                     then (let TList(item) = at(given, 0) else IllTyped in Well(item))
                     else IllTyped
      | Floor     -> declared(given, [TF32], TInt)
      | ToF32     -> declared(given, [TInt], TF32)
      | ToText    -> declared(given, [TInt], TText)
      | CharAt    -> declared(given, [TText, TInt], TText)
      | Sqrt      -> declared(given, [TF32], TF32)
      | Contains  -> declared(given, [TText, TText], TBool)
```

The names an expression may use are kept as a list, the newest first. A
`let` puts its name at the front, so a name is looked for from the front
and the newest of two with the same letter is the one found.

```spec
term Name: Named(name: Word, type: Type)

define given_names() -> list of Name
  = [Named("a", TInt), Named("b", TText), Named("c", TBool)]

define type_named(w: Word, names: list of Name) -> Checked
  = if len(names) == 0 then IllTyped
    else if at(names, 0).name == w then Well(at(names, 0).type)
    else type_named(w, slice(names, 1, len(names)))
```

`type_in` gives the type of an expression among some names. A part that
is ill typed makes the whole ill typed: each `let` that ends in
`else IllTyped` passes that up. The two definitions before it work
through arguments from position i on. `types_from` gives the type of each, for a
function. `item_type` gives the one type they all agree on, starting
from the type agreed so far, for a list.

```spec
term Several: Each(Types) | SomeIll

define types_from(args: Args, i: Position, names: list of Name) -> Several
  = if i >= len(args) then Each([])
    else let Well(t) = type_in(at(args, i), names) else SomeIll in
         let Each(rest) = types_from(args, i + 1, names) else SomeIll in
         Each([t] ++ rest)

define item_type(args: Args, i: Position, so_far: Type, names: list of Name) -> Checked
  = if i >= len(args) then Well(so_far)
    else let Well(t) = type_in(at(args, i), names) else IllTyped in
         let Well(both) = meet(so_far, t) else IllTyped in
         item_type(args, i + 1, both, names)

define type_in(e: Expr, names: list of Name) -> Checked
  = match e
      | Int(_)        -> Well(TInt)
      | Float(_)      -> Well(TF32)
      | Bool(_)       -> Well(TBool)
      | Text(_)       -> Well(TText)
      | Var(w)        -> type_named(w, names)
      | Bin(o, l, r)  -> let Well(a) = type_in(l, names) else IllTyped in
                         let Well(b) = type_in(r, names) else IllTyped in
                         operator_type(o, a, b)
      | Not(x)        -> well_if(type_in(x, names) == Well(TBool), TBool)
      | Neg(x)        -> let Well(t) = type_in(x, names) else IllTyped in
                         well_if(is_numeric(t), t)
      | If(c, t, f)   -> let Well(TBool) = type_in(c, names) else IllTyped in
                         let Well(a) = type_in(t, names) else IllTyped in
                         let Well(b) = type_in(f, names) else IllTyped in
                         meet(a, b)
      | Let(w, v, b)  -> let Well(t) = type_in(v, names) else IllTyped in
                         type_in(b, [Named(w, t)] ++ names)
      | List(args)    -> let Well(item) = item_type(args, 0, TAny, names) else IllTyped in
                         Well(TList(item))
      | Call(f, args) -> let Each(given) = types_from(args, 0, names) else IllTyped in
                         function_type(f, given)

requirement type_of(e: Expr) -> Checked
  = type_in(e, given_names())
```

```spec
example type_of(Bin(Add, Var("a"), Int(1))) = Well(TInt)
example type_of(Bin(Add, Var("a"), Float(1))) = IllTyped
example type_of(Bin(Join, Var("b"), Text("a"))) = Well(TText)
example type_of(Bin(Join, List([]), List([Int(1)]))) = Well(TList(TInt))
example type_of(Bin(Join, List([]), List([]))) = Well(TList(TAny))
example type_of(List([Int(1), Text("a")])) = IllTyped
example type_of(List([List([]), List([Bool(true)])])) = Well(TList(TList(TBool)))
example type_of(If(Var("c"), Int(1), Float(1))) = IllTyped
example type_of(Let("c", Int(1), Bin(Add, Var("c"), Var("a")))) = Well(TInt)
example type_of(Call(Min, [Int(1)])) = IllTyped
example type_of(Call(At, [List([Float(1)]), Var("a")])) = Well(TF32)
example type_of(Bin(Lt, Var("b"), Var("b"))) = IllTyped
example type_of(Bin(Eq, Var("b"), Var("b"))) = Well(TBool)
```

## Values

A well-typed expression either gives a value or goes wrong. The given
names hold 3, "ab" and true.

```spec
term V: VInt(integer) | VF32(f32) | VText(text) | VBool(bool) | VList(list of V)

term Outcome: Gives(V) | Fault | Ill

requirement value_of(e: Expr) -> Outcome in python
```

The rules:

- An int is a 64-bit signed integer. A result that does not fit is a
  fault. Integer `/` rounds toward zero and `rem` takes the sign of its
  left side. Dividing by zero is a fault.
- An f32 is IEEE 754 single precision. Each operation is rounded on its
  own, to nearest, ties to even. A result that is infinite or not a
  number is a fault.
- `and`, `or` and `implies` work out their right side only when the left
  does not settle the answer, and an `if` works out only the branch it
  takes. A fault in a part that is not worked out does not count.
- `at` and `char_at` count from zero, and asking for a place that is not
  there is a fault.
- `min` and `max` of two f32s give the second only when it is strictly
  smaller, or strictly larger.

The Python does f32 arithmetic in double precision and rounds each
result to single. For `+`, `-`, `*`, `/` and the square root, that gives
exactly the correctly rounded single-precision result.

An ill-typed expression has no value, so `value_of` must first tell
whether its expression is well typed. Python cannot call a requirement
written in Shall, so it keeps a copy of the type rules, in which a type
is a word, or a pair for a list. The property at the end of this section
says the copy and `type_of` agree on which expressions are ill typed.

```python
class Ill(Exception):
    pass


def is_list(t):
    return isinstance(t, tuple)


def meet(a, b):
    """The one type both can be, or None."""
    if a == "any":
        return b
    if b == "any":
        return a
    if is_list(a) and is_list(b):
        item = meet(a[1], b[1])
        return None if item is None else ("list", item)
    return a if a == b else None


def need(ok):
    if not ok:
        raise Ill()


def function_type(name, given):
    if name in ("Min", "Max"):
        need(given in (["int", "int"], ["f32", "f32"]))
        return given[0]
    if name == "Abs":
        need(given in (["int"], ["f32"]))
        return given[0]
    if name == "Len":
        need(len(given) == 1 and (given[0] == "text" or is_list(given[0])))
        return "int"
    if name == "At":
        need(len(given) == 2 and is_list(given[0]) and given[1] == "int")
        return given[0][1]
    takes, gives = {"Floor": (["f32"], "int"), "ToF32": (["int"], "f32"), "ToText": (["int"], "text"),
                    "CharAt": (["text", "int"], "text"), "Sqrt": (["f32"], "f32"),
                    "Contains": (["text", "text"], "bool")}[name]
    need(given == takes)
    return gives


def infer(e, names):
    k, p = kind(e), parts(e)
    if k in ("Int", "Float", "Bool", "Text"):
        return {"Int": "int", "Float": "f32", "Bool": "bool", "Text": "text"}[k]
    if k == "Var":
        need(p[0] in names)
        return names[p[0]]
    if k == "Neg":
        t = infer(p[0], names)
        need(t in ("int", "f32"))
        return t
    if k == "Not":
        need(infer(p[0], names) == "bool")
        return "bool"
    if k == "Bin":
        name = kind(p[0])
        a, b = infer(p[1], names), infer(p[2], names)
        if name in ("Add", "Sub", "Mul", "Div"):
            need(a == b and a in ("int", "f32"))
            return a
        if name == "Rem":
            need(a == "int" and b == "int")
            return "int"
        if name == "Join":
            both = meet(a, b)
            need(both == "text" or is_list(both))
            return both
        if name in ("Eq", "Ne"):
            need(meet(a, b) is not None)
            return "bool"
        if name in ("Lt", "Le", "Gt", "Ge"):
            need(a == b and a in ("int", "f32"))
            return "bool"
        need(a == "bool" and b == "bool")
        return "bool"
    if k == "If":
        need(infer(p[0], names) == "bool")
        both = meet(infer(p[1], names), infer(p[2], names))
        need(both is not None)
        return both
    if k == "Let":
        return infer(p[2], {**names, p[0]: infer(p[1], names)})
    if k == "Call":
        return function_type(kind(p[0]), [infer(a, names) for a in p[1]])
    if k == "List":
        item = "any"
        for each in p[0]:
            item = meet(item, infer(each, names))
            need(item is not None)
        return ("list", item)


GIVEN_TYPES = {"a": "int", "b": "text", "c": "bool"}
```

```python
import math
import struct
from fractions import Fraction


class Fault(Exception):
    pass


def f32(x):
    """A double rounded to the nearest f32. A fault if there is none."""
    try:
        rounded = struct.unpack("f", struct.pack("f", x))[0]
    except OverflowError:
        raise Fault()
    if math.isinf(rounded) or math.isnan(rounded):
        raise Fault()
    return rounded


def int64(n):
    if not -2 ** 63 <= n < 2 ** 63:
        raise Fault()
    return n


def toward_zero(a, b):
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def nearest_f32(n):
    """The f32 nearest to a whole number, ties to even, worked out exactly."""
    if n == 0:
        return 0.0
    x = Fraction(abs(n))
    exponent = x.numerator.bit_length() - 1
    spacing = Fraction(2) ** (exponent - 23)
    return math.copysign(float(round(x / spacing) * spacing), n)


def apply(name, v):
    if name == "Min":
        return min(v) if isinstance(v[0], int) else (v[1] if v[1] < v[0] else v[0])
    if name == "Max":
        return max(v) if isinstance(v[0], int) else (v[1] if v[1] > v[0] else v[0])
    if name == "Abs":
        return int64(abs(v[0])) if isinstance(v[0], int) else abs(v[0])
    if name == "Len":
        return len(v[0])
    if name == "Floor":
        whole = math.floor(v[0])
        if not abs(whole) < f32(9.0e18):
            raise Fault()
        return whole
    if name == "ToF32":
        return nearest_f32(v[0])
    if name == "ToText":
        return str(v[0])
    if name in ("CharAt", "At"):
        if not 0 <= v[1] < len(v[0]):
            raise Fault()
        return v[0][v[1]]
    if name == "Sqrt":
        if v[0] < 0:
            raise Fault()
        return f32(math.sqrt(v[0]))
    if name == "Contains":
        return v[1] in v[0]


def run(e, names):
    k, p = kind(e), parts(e)
    if k == "Float":
        return p[0] + 0.5
    if k in ("Int", "Bool", "Text"):
        return p[0]
    if k == "Var":
        return names[p[0]]
    if k == "Neg":
        v = run(p[0], names)
        return int64(-v) if isinstance(v, int) else -v
    if k == "Not":
        return not run(p[0], names)
    if k == "Bin":
        name = kind(p[0])
        a = run(p[1], names)
        if name == "And":
            return a and run(p[2], names)
        if name == "Or":
            return a or run(p[2], names)
        if name == "Implies":
            return (not a) or run(p[2], names)
        b = run(p[2], names)
        whole = isinstance(a, int)
        if name == "Add":
            return int64(a + b) if whole else f32(a + b)
        if name == "Sub":
            return int64(a - b) if whole else f32(a - b)
        if name == "Mul":
            return int64(a * b) if whole else f32(a * b)
        if name == "Div":
            if b == 0:
                raise Fault()
            return int64(toward_zero(a, b)) if whole else f32(a / b)
        if name == "Rem":
            if b == 0:
                raise Fault()
            return a - toward_zero(a, b) * b
        if name == "Join":
            return a + b
        return {"Eq": a == b, "Ne": a != b, "Lt": a < b, "Le": a <= b, "Gt": a > b, "Ge": a >= b}[name]
    if k == "If":
        return run(p[1], names) if run(p[0], names) else run(p[2], names)
    if k == "Let":
        return run(p[2], {**names, p[0]: run(p[1], names)})
    if k == "Call":
        return apply(kind(p[0]), [run(a, names) for a in p[1]])
    if k == "List":
        return [run(a, names) for a in p[0]]


GIVEN_VALUES = {"a": 3, "b": "ab", "c": True}


def value_tree(v):
    if isinstance(v, bool):
        return {"VBool": [v]}
    if isinstance(v, int):
        return {"VInt": [v]}
    if isinstance(v, float):
        return {"VF32": [{"f32": "0x" + struct.pack(">f", v).hex()}]}
    if isinstance(v, str):
        return {"VText": [v]}
    return {"VList": [[value_tree(each) for each in v]]}


def value_of(e):
    try:
        infer(e, GIVEN_TYPES)
    except Ill:
        return {"Ill": []}
    try:
        return {"Gives": [value_tree(run(e, GIVEN_VALUES))]}
    except Fault:
        return {"Fault": []}
```

```spec
example value_of(Bin(Add, Var("a"), Bin(Mul, Int(2), Int(5)))) = Gives(VInt(13))
example value_of(Bin(Div, Neg(Int(7)), Int(2))) = Gives(VInt(-3))
example value_of(Bin(Rem, Neg(Int(7)), Int(2))) = Gives(VInt(-1))
example value_of(Bin(Div, Var("a"), Int(0))) = Fault
example value_of(Bin(Div, Float(1), Float(0))) = Gives(VF32(3.0))
example value_of(Bin(Or, Var("c"), Bin(Eq, Bin(Div, Int(1), Int(0)), Int(1)))) = Gives(VBool(true))
example value_of(Bin(And, Var("c"), Bin(Eq, Bin(Div, Int(1), Int(0)), Int(1)))) = Fault
example value_of(If(Var("c"), Int(1), Bin(Div, Int(1), Int(0)))) = Gives(VInt(1))
example value_of(Call(CharAt, [Var("b"), Int(1)])) = Gives(VText("b"))
example value_of(Call(CharAt, [Var("b"), Int(2)])) = Fault
example value_of(Call(Sqrt, [Float(2)])) = Gives(VF32(1.5811388))
example value_of(Call(Floor, [Neg(Float(2))])) = Gives(VInt(-3))
example value_of(Bin(Join, List([]), List([Int(1), Var("a")]))) = Gives(VList([VInt(1), VInt(3)]))
example value_of(Let("a", Text("c"), Bin(Join, Var("a"), Var("b")))) = Gives(VText("cab"))
example value_of(Bin(Add, Var("a"), Var("b"))) = Ill

property for all e: Expr: (type_of(e) == IllTyped) == (value_of(e) == Ill)
```

## Not checked

- What the parser does with text that is not an expression. Only text
  that `written` produces is read back.
- Negative numbers, numbers above 20 and names longer than one letter as
  they appear in source. The trees here do not hold them.
- Terms with cases, `match`, and one requirement calling another. Those
  need a whole spec around the expression, not an expression alone.
- The functions not listed in `Function`: `ceil`, `trunc`, `starts_with`,
  `ends_with`, `code`, `char`, `bits` and the names of the types other
  than `f32`.
- Whether an implementation refuses a tree that breaks its terms. Shall
  does not yet invent broken values for a term with cases.

## Open questions

- [x] How can expressions be generated? As trees, since random text is almost never an expression.
- [x] How is the parser checked without a second parser? By writing a tree out with the fewest parentheses and requiring it to come back as itself.
- [x] Does every tree come back as itself? No. Minus signs in front of a number fold into it, so pairs of them cancel, and minus zero is zero. Matching the parser found the pairs; the rule here records what the parser does, since the value is the same.
- [x] What names may an expression use? a, b and c, an int, a text and a bool, plus any a `let` adds.
- [x] What is the type of an empty list's items? `TAny`, which agrees with any type.
