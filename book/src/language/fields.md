# Named fields

A case may name the values it carries. It names all of them or none:

```spec
term Reader: Reading(words: list of text, line: natural, done: bool)

define next_line(r: Reader) -> Reader
  = r with line = r.line + 1

define finish(r: Reader) -> Reader
  = r with done = true, words = []

example next_line(Reading(["shall"], 1, false)) = Reading(["shall"], 2, false)
example finish(Reading(["shall"], 2, false)) = Reading([], 2, true)
```

`r.line` reads a field. `r with line = x` gives a copy of `r` with that
field changed and every other field as it was. Several fields may be
given with commas between them, in any order. Each new value is worked
out from `r` as it was, so `p with a = p.b, b = p.a` swaps two fields.

```spec
term Pair: Both(first: integer, second: integer)

define swapped(p: Pair) -> Pair
  = p with first = p.second, second = p.first

example swapped(Both(1, 2)) = Both(2, 1)
```

## How the dot and `with` bind

A dot binds more tightly than any operator, so `r.line + 1` adds one to
the field and `a.b.c` reads a field of `a.b`. `with` changes the single
thing just before it: a name, a call, a field or something in
parentheses. Each new value reaches as far right as it can, so
`r with line = r.line + 1` gives the field the whole sum. Put a copy in
parentheses to read from it or to go on with operators:
`(r with line = 0).words`. A copy written inside another takes the
fields that follow for itself, so give the inner one parentheses when
the outer one has more fields: `a with b = (a.b with c = 1), d = 2`.

```spec
term Page: Sheet(reader: Reader, copies: natural)

define restarted(page: Page) -> Page
  = page with reader = (page.reader with line = 0), copies = 1

define words_at_start(r: Reader) -> list of text
  = (r with line = 0).words

example restarted(Sheet(Reading([], 9, false), 4)) = Sheet(Reading([], 0, false), 1)
```

## Where they work

A dot and `with` work only on a value of a term with exactly one case,
since only then is the field sure to be there. A term with several cases
may name its values for the reader, and `match` takes them apart.

Field names are for reading and copying only. A value is still built by
position, `Reading([], 1, false)`, and patterns take it apart by
position. Two terms may use the same field name, and a field may have
the name of a parameter. As where a case is built, a copy is not checked
against the range of a field's term until the value is handed to a
requirement or given back by one.
