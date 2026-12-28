# Expressions

An expression is the part of a requirement after its `=`. This file says
how an expression is written and read, what type it has, and what value
it gives. The parser, the type checker and the evaluator in the tool are
matched against it.

The requirements are written in Python, for the reason given in the
tokenizer's file: Shall cannot yet describe all of itself, and Python
shares nothing with the code being checked.

## An expression as a tree

Shall cannot invent source text that happens to be a valid expression,
but it can invent trees. So every requirement here takes an `Expr`: the
tree an expression stands for.

```spec
term Small: int, 0..20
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


PRECEDENCE = {"Implies": 1, "Or": 2, "And": 3,
              "Eq": 5, "Ne": 5, "Lt": 5, "Le": 5, "Gt": 5, "Ge": 5,
              "Join": 6, "Add": 7, "Sub": 7, "Mul": 8, "Div": 8, "Rem": 8}

SYMBOL = {"Implies": "implies", "Or": "or", "And": "and",
          "Eq": "==", "Ne": "!=", "Lt": "<", "Le": "<=", "Gt": ">", "Ge": ">=",
          "Join": "++", "Add": "+", "Sub": "-", "Mul": "*", "Div": "/", "Rem": "%"}

FUNCTION = {"Min": "min", "Max": "max", "Abs": "abs", "Len": "len", "Floor": "floor",
            "ToF32": "to_f32", "ToText": "to_text", "CharAt": "char_at", "At": "at",
            "Sqrt": "sqrt", "Contains": "contains"}

ATOMS = ("Int", "Float", "Bool", "Text", "Var", "Call", "List")
```

## Writing and reading

Operators bind in this order, loosest first: `implies`; `or`; `and`;
`not`; the comparisons; `++`; `+` and `-`; `*`, `/` and `%`. A minus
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

```spec
requirement written(e: Expr) -> text in python
requirement parsed(e: Expr) -> Expr in python
```

```python
def in_parentheses(e, bare):
    return write(e) if bare else "(" + write(e) + ")"


def operand(e, parent, tighter):
    """One side of an operator. The tighter side must bind more tightly than
    the operator itself: the right of most, the left of implies."""
    k = kind(e)
    if k == "Neg":
        bare = True
    elif k == "Not":
        bare = parent <= 3
    elif k == "Bin":
        own = PRECEDENCE[kind(parts(e)[0])]
        bare = own > parent or (own == parent and not tighter)
    else:
        bare = k in ATOMS
    return in_parentheses(e, bare)


def write(e):
    k, p = kind(e), parts(e)
    if k == "Int":
        return str(p[0])
    if k == "Float":
        return str(p[0]) + ".5"
    if k == "Bool":
        return "true" if p[0] else "false"
    if k == "Text":
        return '"' + p[0] + '"'
    if k == "Var":
        return p[0]
    if k == "Neg":
        inner = in_parentheses(p[0], kind(p[0]) in ATOMS or kind(p[0]) == "Neg")
        # Two minus signs side by side would start a comment.
        return "-" + (" " if inner.startswith("-") else "") + inner
    if k == "Not":
        inner = p[0]
        bare = (kind(inner) in ATOMS or kind(inner) in ("Neg", "Not")
                or (kind(inner) == "Bin" and PRECEDENCE[kind(parts(inner)[0])] >= 5))
        return "not " + in_parentheses(inner, bare)
    if k == "Bin":
        name = kind(p[0])
        right = name == "Implies"
        return (operand(p[1], PRECEDENCE[name], right) + " " + SYMBOL[name] + " "
                + operand(p[2], PRECEDENCE[name], not right))
    if k == "If":
        return "if " + write(p[0]) + " then " + write(p[1]) + " else " + write(p[2])
    if k == "Let":
        return "let " + p[0] + " = " + write(p[1]) + " in " + write(p[2])
    if k == "Call":
        return FUNCTION[kind(p[0])] + "(" + ", ".join(write(a) for a in p[1]) + ")"
    if k == "List":
        return "[" + ", ".join(write(a) for a in p[0]) + "]"


def written(e):
    return write(e)


def parsed(e):
    k, p = kind(e), parts(e)
    if k == "Neg":
        inner = parsed(p[0])
        if inner == {"Int": [0]}:
            return inner
        if kind(inner) == "Neg" and kind(parts(inner)[0]) in ("Int", "Float"):
            return parts(inner)[0]
        return {"Neg": [inner]}
    if k == "Not":
        return {k: [parsed(p[0])]}
    if k == "Bin":
        return {k: [p[0], parsed(p[1]), parsed(p[2])]}
    if k == "If":
        return {k: [parsed(p[0]), parsed(p[1]), parsed(p[2])]}
    if k == "Let":
        return {k: [p[0], parsed(p[1]), parsed(p[2])]}
    if k == "Call":
        return {k: [p[0], [parsed(a) for a in p[1]]]}
    if k == "List":
        return {k: [[parsed(a) for a in p[0]]]}
    return e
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

requirement type_of(e: Expr) -> Checked in python
```

The rules:

- Arithmetic needs two ints or two f32s, never one of each, and gives the
  same. `%` needs two ints.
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


def type_tree(t):
    if is_list(t):
        return {"TList": [type_tree(t[1])]}
    return {{"int": "TInt", "f32": "TF32", "text": "TText", "bool": "TBool", "any": "TAny"}[t]: []}


def type_of(e):
    try:
        return {"Well": [type_tree(infer(e, GIVEN_TYPES))]}
    except Ill:
        return {"IllTyped": []}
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
term V: VInt(int) | VF32(f32) | VText(text) | VBool(bool) | VList(list of V)

term Outcome: Gives(V) | Fault | Ill

requirement value_of(e: Expr) -> Outcome in python
```

The rules:

- An int is a 64-bit signed integer. A result that does not fit is a
  fault. Integer `/` rounds toward zero and `%` takes the sign of its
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
  `ends_with`, `code`, `char`, `f32_of` and `fits_f32`.
- Whether an implementation refuses a tree that breaks its terms. Shall
  does not yet invent broken values for a term with cases.

## Open questions

- [x] How can expressions be generated? As trees, since random text is almost never an expression.
- [x] How is the parser checked without a second parser? By writing a tree out with the fewest parentheses and requiring it to come back as itself.
- [x] Does every tree come back as itself? No. Minus signs in front of a number fold into it, so pairs of them cancel, and minus zero is zero. Matching the parser found the pairs; the rule here records what the parser does, since the value is the same.
- [x] What names may an expression use? a, b and c, an int, a text and a bool, plus any a `let` adds.
- [x] What is the type of an empty list's items? `TAny`, which agrees with any type.
