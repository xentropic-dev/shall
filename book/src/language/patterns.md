# Patterns

A term can be one of several cases, and `match` takes such a value
apart.

```spec
term Expr: Number(integer) | Add(Expr, Expr) | Negate(Expr)

requirement value(e: Expr) -> integer
  = match e
      | Number(n)     -> n
      | Add(a, b)     -> value(a) + value(b)
      | Negate(inner) -> 0 - value(inner)
```

Each branch starts with a pattern, the shape a value must have for the
branch to be taken. Branches are tried from the top and the first that
fits is taken. A `match` inside a branch needs parentheses around it.

## What a pattern may be

A pattern is a case with a pattern for each value it carries. Inside the
parentheses a pattern is one of:

- a name, which fits any value and names it for the branch;
- `_`, which fits any value and names nothing;
- an Integer, a text, `true` or `false`, which fits the value equal to
  it. An Integer may have a minus sign, and must be one the type of the
  value can hold. A number with a point or a list may not be written;
- another case, with patterns of its own, as deep as needed.

```spec
define simpler(e: Expr) -> Expr
  = match e
      | Add(Number(0), x)     -> x
      | Negate(Negate(x))     -> x
      | Number(_) | Add(_, _) -> e
      | else                  -> e

example simpler(Add(Number(0), Number(7))) = Number(7)
example simpler(Negate(Negate(Number(7)))) = Number(7)
example simpler(Negate(Number(7))) = Negate(Number(7))
```

A word that starts with a capital letter is a case and must be one, so a
mistyped case is an error and not a name that fits everything. Any other
word is a name. A name may appear once in a pattern. `_` may appear any
number of times, but only in patterns: it is not a value and cannot be
the name of anything.

## Several patterns in a branch

Several patterns may share a branch, with `|` between them. The branch is
taken when any of them fits. Patterns that share a branch cannot give
names; use `_`.

## Covering every case

A branch must start with a case. `| else -> ...` takes whatever is left
and comes last. Without an `else`, every case needs a pattern that looks
inside nothing, such as `Add(a, b)` or `Add(_, _)`. Patterns that look
inside, such as `Add(Number(0), x)`, never count as covering their case,
even when together they leave nothing out. A pattern that comes after
one that already takes every value of its case is an error, since it
could never be reached.

## A match inside a branch

```spec
define is_double_negative(e: Expr) -> bool
  = match e
      | Negate(inner) -> (match inner
                            | Negate(_) -> true
                            | else      -> false)
      | else          -> false

example is_double_negative(Negate(Negate(Number(1)))) = true
example is_double_negative(Negate(Number(1))) = false
```

## Taking one case apart with `let`

A `let` can take one case apart, and says what to give when the value is
some other shape:

```spec
define sum_of_an_add(e: Expr) -> integer
  = let Add(a, b) = e else 0 in value(a) + value(b)

example sum_of_an_add(Add(Number(2), Number(3))) = 5
example sum_of_an_add(Number(2)) = 0
```

If `e` fits the pattern the answer is what follows `in`, with the names
of the pattern. If not, it is what follows `else`, where those names
mean nothing new. The pattern follows the same rules as in a `match`.

The `else` may be left out only when the pattern cannot fail: the term
has that one case, and the pattern looks inside nothing.

```spec
term Point: At(integer, integer)

define steps_from_origin(p: Point) -> natural
  = let At(x, y) = p in abs(x) + abs(y)

example steps_from_origin(At(3, -4)) = 7
```

A `let` that gives a value a plain name, `let total = a + b in ...`,
takes no `else`, and its name starts without a capital letter.
