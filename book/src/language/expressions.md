# Expressions

An expression is what stands after the `=` of a requirement or a
definition. It is worked out to a value and changes nothing.

| | |
|---|---|
| Arithmetic | `+ - * /` on any two numbers; `div mod quot rem` on two Integers |
| Text and lists | `++` joins two texts or two lists; `[a, b, c]` writes a list, `[]` an empty one |
| Cases | `Add(a, b)` builds one; `match` takes one apart; `let Add(a, b) = E else F in B` takes one case apart |
| Fields | `r.line` reads a named field; `r with line = A, done = B` is a copy with those fields changed |
| Comparison | `==` and `!=` on anything but a plain Real; `< <= > >=` on any two numbers; `A within T of B` on any two numbers |
| Logic | `and`, `or`, `not`, `implies` |
| Choice | `if C then A else B` |
| Naming | `let name = A in B` |
| Numbers | `min max abs sqrt floor ceil trunc round` |
| From one number type to another | the name of a sized type: `i64(n)`, `u8(n)`, `f32(x)`, `f64(x)`; `bits f32_from_bits f64_from_bits` |
| Numbers and text | `text(n)`, `integer(t)`, `real(t)`, `f32(t)`, `f64(t)` |
| Text | `len char_at slice starts_with ends_with contains code char` |
| Lists | `len at slice` |

Cases and `match` are on [Patterns](patterns.md), fields on
[Named fields](fields.md), and everything about numbers on
[Numbers](numbers/index.md).

`--` starts a comment.

## Choosing and naming

```spec
term Mark: integer, 0..100

requirement grade(mark: Mark) -> text
  = if mark >= 70 then "distinction"   -- the first condition that is true
    else if mark >= 40 then "pass"
    else "fail"

requirement spread(low: Mark, high: Mark) -> natural
  = let gap = high - low in
    abs(gap)

example grade(70) = "distinction"
example spread(60, 45) = 15
```

## Text

`len` and `code` give Integers. A position handed to `at`, `char_at` or
`slice` is an Integer of any type, checked by its value. Positions count
from zero.

`code` gives the Unicode number of a one-character text and `char` goes
back.

```spec
define initial(word: text) -> text
  where len(word) >= 1
  = char_at(word, 0)

term Letter: text, 1..1 chars of "abcdefghijklmnopqrstuvwxy"

define next_letter(letter: Letter) -> text
  = char(code(letter) + 1)

example initial("shall") = "s"
example next_letter("a") = "b"

define is_question(sentence: text) -> bool
  = ends_with(sentence, "?") and not starts_with(sentence, "?")

example is_question("Does it hold?") = true
```

## Slices

`slice(x, from, to)` gives the characters of a text, or the items of a
list, from position `from` up to but not including `to`. Positions count
from zero, so `slice("hello", 1, 3)` is `"el"`, `slice(x, 0, len(x))` is
all of `x`, and a slice where `from` equals `to` is empty. A slice of a
text is a text and a slice of a list is a list of the same items.

```spec
define part(x: text, from: natural, to: natural) -> text
  where from <= to and to <= len(x)
  = slice(x, from, to)

example part("hello", 1, 3) = "el"
example part("hello", 0, 5) = "hello"
example part("hello", 2, 2) = ""
```

A slice that asks for what is not there is an error in the spec. The
`where` above keeps `part` to the slices that are there.

## Lists

```spec
define last(items: list of integer) -> integer
  where len(items) >= 1
  = at(items, len(items) - 1)

define all_but_first(items: list of integer) -> list of integer
  where len(items) >= 1
  = slice(items, 1, len(items))

example last([3, 1, 2]) = 2
example all_but_first([3, 1, 2]) = [1, 2]
example all_but_first([3] ++ [1, 2]) = [1, 2]
example all_but_first([7]) = []
```

There is no map or filter. Working through a list means a definition
that calls itself with a position, or with what is left of the list:

```spec
define total(items: list of integer) -> integer
  = if len(items) == 0 then 0
    else at(items, 0) + total(slice(items, 1, len(items)))

example total([3, 1, 2]) = 6
example total([]) = 0
```
