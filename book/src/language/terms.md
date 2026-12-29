# Terms and types

A term gives a name to a kind of value and says which values belong to
it. Requirements are written in terms, so that a reader meets a name such
as `Level` and not a bare Integer.

## Types

A type is a base type, a term, or `list of` any type, including another
list. The base types are `text`, `bool` and the types for a number,
which have [pages of their own](numbers/index.md).

## A term with a range

A term for a number may give a range. The two ends of a range belong to
the term, so a `Dozen` may be 0 and may be 12.

```spec
term Count: natural
term Dozen: integer, 0..12
term Level: u8, 1..100
```

A term for a Real may also state a tolerance. That is on
[Tolerance](numbers/tolerance.md).

## Text

A term for a text may limit its length, counted in characters, and may
list the characters it is allowed to hold:

```spec
term Name: text, 1..20 chars
term Row:  text, 6..6 chars of ".#"
```

A `Row` is exactly six characters, each a `.` or a `#`.

## Lists

A term for a list says what its items are and may limit how many there
are:

```spec
term Grid:  list of Row, 6..6 items
term Names: list of Name, 0..10 items
```

A requirement may also use `list of` straight in a parameter or an
answer, with no term and no limit: `list of integer`, or
`list of list of text`.

## What a term refuses

A value that breaks its term is **rejected**: a number outside the
range, a text of the wrong length or with a character that is not
allowed, a list with the wrong number of items or with a bad item. An
implementation must refuse it too.

```spec
requirement greeting(name: Name) -> text
  = "Hello, " ++ name

example greeting("Ada") = "Hello, Ada"
example greeting("") is rejected

requirement corner_is_open(grid: Grid) -> bool
  = char_at(at(grid, 0), 0) == "."

example corner_is_open(["#.....", "......", "......", "......", "......", "......"]) = false
example corner_is_open(["#.....", "......"]) is rejected
```

The whole rule, with what happens inside a spec, is on
[Exact meanings](exact-meanings.md).

## Cases

A term can be one of several cases, each carrying its own values. A case
name starts with a capital letter and is unique in the file. A term may
contain itself:

```spec
term Expr: Number(integer) | Add(Expr, Expr) | Negate(Expr)

requirement value(e: Expr) -> integer
  = match e
      | Number(n)     -> n
      | Add(a, b)     -> value(a) + value(b)
      | Negate(inner) -> 0 - value(inner)

example value(Add(Number(2), Negate(Number(5)))) = -3
```

`Add(a, b)` builds a case from its values, by position. `match` takes
one apart, and is described on [Patterns](patterns.md).

A case may carry nothing, and then it is written as its name alone:

```spec
term Light: Red | Amber | Green

requirement after(light: Light) -> Light
  = match light
      | Red   -> Green
      | Amber -> Red
      | Green -> Amber

example after(Red) = Green
```

A case may also name the values it carries. That is on
[Named fields](fields.md).
