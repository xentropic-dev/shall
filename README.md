# Shall

Executable requirements in Markdown. You write what the software shall do
once, as a document people can read, and `shall` checks any implementation
against it, in any language.

This is a prototype.

## Install

On Linux or macOS:

    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh

This downloads the latest release for your machine, checks its checksum
and puts `shall` in `~/.local/bin`. Check it worked:

    shall --version

Other ways to run the installer:

    # a specific release
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | SHALL_VERSION=v0.1.1 sh

    # a different directory
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | SHALL_INSTALL_DIR=~/bin sh

    # for every user on the machine
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sudo SHALL_INSTALL_DIR=/usr/local/bin sh

    # with wget instead of curl
    wget -qO- https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh

To read the script before running it:

    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh -o install.sh
    less install.sh
    sh install.sh

To update, run the installer again. To uninstall, delete the binary:

    rm ~/.local/bin/shall

Prebuilt binaries exist for Linux and macOS on x86-64 and ARM. Anywhere
else, or to build from source, with Rust installed:

    cargo install --git https://github.com/xentropic-dev/shall shall

## The idea

A requirements file is ordinary Markdown. Fenced blocks tagged `spec` hold
the requirements as small pure functions; everything else is prose.

````markdown
# Fibonacci

The Fibonacci sequence starts 0, 1, and every later number is the sum of
the two before it.

```spec
term Index: int, 0..90

requirement fibonacci(n: Index) -> int
  = if n < 2 then n
    else fibonacci(n - 1) + fibonacci(n - 2)
```
````

Because a requirement can be run, `shall` computes the right answer for
any input itself. To check an implementation it invents inputs, computes
each expected answer from the spec, asks the implementation the same
question and compares. Nobody writes expected values by hand.

The spec is written to be obviously right, not fast. The implementation
can be as clever as it likes, in any language, as long as the answers
agree.

## Examples

Five specs in `examples`, each implemented in Rust, Python and Go:

| Spec | What it shows |
|---|---|
| `fizzbuzz.req.md` | The smallest useful spec. All 100 valid inputs are tried, so a pass is a proof. |
| `leap_year.req.md` | One requirement built on another, and properties proved over every year and month. |
| `fibonacci.req.md` | A recursive spec matched by iterative implementations. |
| `roman.req.md` | A helper written with `define`, which implementations do not have to provide. |
| `shortest_path.req.md` | Lists and a grid. The spec tries every route; the implementations use A*. |

Run them all:

    examples/run.sh

This needs Rust, Go and Python 3. It checks each spec, then matches the
three implementations against it. Last, it runs a Fibonacci written with
Binet's closed-form formula in floating point, which looks right and
fails from the 71st number on:

    ✗ fibonacci  82 of 103 match (every valid input)
        fibonacci(n=71)
          expected  308061521170129
          got       308061521170130

## Commands

| Command | What it does |
|---|---|
| `shall hold FILE` | Checks the spec itself: types, examples, properties, and that every requirement gives an answer. |
| `shall match FILE -- COMMAND...` | Checks an implementation against the spec. |
| `shall give FILE REQUIREMENT ARG...` | Computes one answer from the spec. |
| `shall decide FILE` | Lists the open questions. |
| `shall lsp` | Runs as a language server on standard input and output. |

`hold` and `match` take `--cases N` (generated inputs per requirement)
and `--seed N` (repeat an earlier run exactly). `match` also takes
`--only NAME`. By default each check tries up to 10,000 generated inputs
and stops early after a few seconds if the spec is slow to run; with
`--cases N` it runs exactly N however long that takes. Without `--seed` every run uses fresh inputs,
so an implementation cannot pass by special-casing what it saw last time.

## What Markdown means

- **`spec` blocks** are the program. Other code blocks are ignored.
- **A name in backticks in prose**, such as `` `Force` ``, must be defined
  in the spec. Rename a term and the prose fails until it is updated.
- **A table under a heading `Examples: name`** gives examples for that
  requirement: one column per parameter plus `result`. A result of
  `rejected` means the input must be refused.
- **An unchecked task item**, `- [ ]`, is an open question. `shall match`
  refuses to run while any remain.

Errors name the section they are in, for example
`leap_year.req.md:38 (Leap years › Days in a month): ...`.

## The language

```
term NAME: int | f32 | big | f64 | text | bool
term NAME: int, LO..HI
term NAME: f32, LO..HI
term NAME: big, LO..HI
term NAME: f64, LO..HI
term NAME: text, LO..HI chars
term NAME: text, LO..HI chars of "ALLOWED CHARACTERS"
term NAME: list of TYPE, LO..HI items
term NAME: CASE(TYPE, ...) | CASE | ...
term NAME: CASE(FIELD: TYPE, ...) | ...

requirement NAME(PARAM: TYPE, ...) -> TYPE = EXPRESSION
define      NAME(PARAM: TYPE, ...) -> TYPE = EXPRESSION
define      NAME(PARAM: TYPE, ...) -> TYPE where CONDITION = EXPRESSION

property for all NAME: TYPE, ...: EXPRESSION

example NAME(ARG, ...) = EXPRESSION
example NAME(ARG, ...) is rejected
```

A `requirement` is something implementations must do. A `define` is a
helper the spec uses to state its requirements; `shall hold` checks it,
but implementations are never asked for it.

A type is a base type, a term, or `list of` any type, including another
list. The base types are `int`, `f32`, `big`, `f64`, `text` and `bool`. A
`big` is a whole number of any size and an `f64` is a double; each has a
section below.

A term can be one of several cases, each carrying its own values. A case
name starts with a capital letter and is unique in the file. A term may
contain itself:

```
term Expr: Number(int) | Add(Expr, Expr) | Negate(Expr)

requirement value(e: Expr) -> int
  = match e
      | Number(n)     -> n
      | Add(a, b)     -> value(a) + value(b)
      | Negate(inner) -> 0 - value(inner)
```

`match` takes such a value apart. Each branch starts with a pattern, the
shape a value must have for the branch to be taken. Branches are tried
from the top and the first that fits is taken. A `match` inside a branch
needs parentheses around it.

A pattern is a case with a pattern for each value it carries. Inside the
parentheses a pattern is one of:

- a name, which fits any value and names it for the branch;
- `_`, which fits any value and names nothing;
- an int, a text, `true` or `false`, which fits the value equal to it.
  An int may have a minus sign. An f32 or a list may not be written, and
  a number in a pattern is never a big or an f64;
- another case, with patterns of its own, as deep as needed.

```
define simpler(e: Expr) -> Expr
  = match e
      | Add(Number(0), x)     -> x
      | Negate(Negate(x))     -> x
      | Number(_) | Add(_, _) -> e
      | else                  -> e
```

A word that starts with a capital letter is a case and must be one, so a
mistyped case is an error and not a name that fits everything. Any other
word is a name. A name may appear once in a pattern. `_` may appear any
number of times, but only in patterns: it is not a value and cannot be
the name of anything.

Several patterns may share a branch, with `|` between them. The branch is
taken when any of them fits. Patterns that share a branch cannot give
names; use `_`.

A branch must start with a case. `| else -> ...` takes whatever is left
and comes last. Without an `else`, every case needs a pattern that looks
inside nothing, such as `Add(a, b)` or `Add(_, _)`. Patterns that look
inside, such as `Add(Number(0), x)`, never count as covering their case,
even when together they leave nothing out. A pattern that comes after
one that already takes every value of its case is an error, since it
could never be reached.

A `let` can take one case apart, and says what to give when the value is
some other shape:

```
let Add(a, b) = e else 0 in value(a) + value(b)
```

If `e` fits the pattern the answer is what follows `in`, with the names
of the pattern. If not, it is what follows `else`, where those names
mean nothing new. The pattern follows the same rules as in a `match`.
The `else` may be left out only when the pattern cannot fail: the term
has that one case, and the pattern looks inside nothing. A `let` that
gives a value a plain name, `let total = a + b in ...`, takes no `else`,
and its name starts without a capital letter.

### Named fields

A case may name the values it carries. It names all of them or none:

```
term Reader: Reading(words: list of text, line: int, done: bool)

define next_line(r: Reader) -> Reader
  = r with line = r.line + 1

define finish(r: Reader) -> Reader
  = r with done = true, words = []
```

`r.line` reads a field. `r with line = x` gives a copy of `r` with that
field changed and every other field as it was. Several fields may be
given with commas between them, in any order. Each new value is worked
out from `r` as it was, so `p with a = p.b, b = p.a` swaps two fields.

A dot binds more tightly than any operator, so `r.line + 1` adds one to
the field and `a.b.c` reads `c` from `a.b`. `with` changes the single
thing just before it: a name, a call, a field or something in
parentheses. Each new value reaches as far right as it can, so
`r with line = r.line + 1` gives the field the whole sum. Put a copy in
parentheses to read from it or to go on with operators:
`(r with line = 0).words`. A copy written inside another takes the
fields that follow for itself, so give the inner one parentheses when
the outer one has more fields: `a with b = (a.b with c = 1), d = 2`.

A dot and `with` work only on a value of a term with exactly one case,
since only then is the field sure to be there. A term with several cases
may name its values for the reader, and `match` takes them apart.

Field names are for reading and copying only. A value is still built by
position, `Reading([], 1, false)`, and patterns take it apart by
position. Two terms may use the same field name, and a field may have
the name of a parameter. As where a case is built, a copy is not checked
against the range of a field's term until the value is handed to a
requirement or given back by one.

### Conditions

Some definitions only mean something for some inputs. A `define` may say
so with `where` and a condition, between its result type and its `=`:

```
define digit_at(digits: text, place: int) -> int
  where 0 <= place and place < len(digits)
  = code(char_at(digits, place)) - code("0")
```

The condition is a bool. It may use the parameters and call other
requirements and definitions, and there is one of them; join two with
`and`. Every call works the condition out first, with the arguments of
that call. If it is false, or cannot be worked out, the call is an error
in the spec, whatever the body would have given.

`shall hold` tries a definition only on inputs that keep its condition,
and its count is of those. An input for which the condition itself
cannot be worked out is reported. So is a condition that none of the
inputs tried could keep, since then nothing was checked.

Only a `define` may have a condition. What a requirement refuses is for
its terms to say, because implementations must refuse the same inputs.

### Whole numbers of any size

An `int` stops at 9223372036854775807, and a sum that goes past it is an
error in the spec. A `big` is a whole number with no limit. It is a base
type, written where `int` could be:

```
term Count: big
term Dozen: big, 0..12
term Places: int, 0..100

define ten_to(k: Places) -> big
  = if k == 0 then to_big(1) else to_big(10) * ten_to(k - 1)
```

No number written in a spec is a big, and a big is never mixed with an
int. For a big `n`, `n + 1` and `n < 0` are errors; write
`n + to_big(1)` and `n < to_big(0)`. A big is made from an int, or read
from a text of digits:

| | |
|---|---|
| `to_big(i)` | The big equal to an int. |
| `big_of(t)` | The big written out in a text: `big_of("123")`. The text is one or more of the digits 0 to 9 and nothing else. Zeros in front change nothing. An empty text, a minus sign, a dot or a space is an error in the spec. |
| `to_int(n)` | The int equal to a big. An error in the spec when there is none. |
| `fits_int(n)` | Whether there is one: whether `n` is from -9223372036854775808 to 9223372036854775807. |
| `to_text(n)` | A big written in digits, with a minus sign in front when it is below zero and no zeros in front. |

`+ - * / %`, a minus sign in front, the comparisons, `abs`, `min` and
`max` take bigs as they take ints, and give bigs. A number below zero is
written with the minus sign outside: `-big_of("123")`. No other built-in
function takes a big, and none turns one straight into an f32 or an f64.

The two ends of a ranged term are written as ints, so a range cannot
reach past an int. The values of such a term are still bigs.

### Doubles

An `f32` keeps 24 binary digits. An `f64` is IEEE 754 double precision:
it keeps 53, and reaches far beyond any f32. It is for saying what
software that works in f32 should have got: whether the sum of two f32s
can be held at all, or which f32 lies nearest to an answer worked out
more exactly. It is a base type:

```
term Ratio: f64
term Share: f64, 0.0..1.0

define mean(a: f32, b: f32) -> f32
  = to_f32((to_f64(a) + to_f64(b)) / to_f64(2))
```

No number written in a spec is an f64: `1.5` is an f32. An f64 is never
mixed with an f32 or an int. For an f64 `d`, `d + 1.5` and `d * 2` are
errors; write `d + to_f64(1.5)` and `d * to_f64(2)`. An f64 is made from
an f32 or an int, and turned back where an f32 or an int is wanted:

| | |
|---|---|
| `to_f64(x)` | The f64 equal to an f32. Every f32 has one, and a zero keeps its sign. |
| `to_f64(i)` | The f64 nearest to an int. Every int from -2^53 to 2^53 is its own f64. |
| `to_f32(d)` | The f32 nearest to an f64. An error in the spec when there is none, which is when rounding would give 2^128 or more. An f64 too small for an f32 becomes zero. |
| `fits_f32(d)` | Whether there is one. |
| `floor(d)`, `ceil(d)`, `trunc(d)` | The whole number at or below, at or above, and toward zero, as an int. An error in the spec when it is not an int. |

`+ - * /`, a minus sign in front, the comparisons, `abs`, `min`, `max`
and `sqrt` take f64s as they take f32s, and give f64s. `%` and `to_text`
do not take one.

An f64 has digits enough that rounding twice does no harm here: for
`+ - * /` and `sqrt`, the operation done on f64s and brought back with
`to_f32` is exactly the f32 that the same operation gives on the f32s.
Where the f32 operation would be too large and an error, the f64 one is
not, and `fits_f32` says which it is:

```
term Sum: Is(f32) | TooLarge

define sum(a: f32, b: f32) -> Sum
  = let exact = to_f64(a) + to_f64(b) in
    if fits_f32(exact) then Is(to_f32(exact)) else TooLarge
```

The two ends of a ranged term are written as f32s, with decimal points,
and are those f32s exactly. The values of such a term are still f64s.

### The bits of an f32

An f32 is 32 bits: a sign, eight bits of exponent and 23 of fraction.
Read as one number from 0 to 4294967295, sign bit highest, those bits
name the f32 exactly. Two functions go between the f32 and the number:

| | |
|---|---|
| `f32_from_bits(n)` | The f32 whose 32 bits are the int `n`. |
| `bits_of(x)` | The int whose 32 bits are the f32 `x`. |

```
define next_above(x: f32) -> f32
  = f32_from_bits(bits_of(x) + 1)
```

They are for a spec that must say exactly which f32 is meant, without
trusting anything that reads a decimal: the f32 nearest to a quantity
worked out in whole numbers, or the f32 next above another.

The number is `sign * 2147483648 + exponent * 8388608 + fraction`, with
the sign 0 or 1, the exponent from 0 to 255 and the fraction from 0 to
8388607:

- Exponent 1 to 254: the size is `8388608 + fraction`, times two to the
  power of the exponent less 150. So 1065353216, which is exponent 127
  and fraction 0, is 8388608 times 2^-23, or `1.0`.
- Exponent 0: the size is the fraction times 2^-149. These are zero and
  the numbers too small for the rule above. 1 is the smallest f32 above
  zero.
- Exponent 255: an infinity, or not a number at all. No f32 in a spec is
  either, so `f32_from_bits` of such a number is an error in the spec.
  2139095039 is the largest f32.

A sign of 1 puts the number below zero. On its own, as 2147483648, it
is the zero below zero, which is equal to `0.0` and has different bits.
`f32_from_bits` of a number below 0 or above 4294967295 is an error in
the spec. For f32s at or above zero the bits are in the order of the
f32s, so one more in the bits is the next f32 up. Only an f32 is taken
apart this way: there is no such pair for an f64.

### Expressions

| | |
|---|---|
| Arithmetic | `+ - * /` on two ints, two bigs, two f32s or two f64s, never mixed; `%` on two ints or two bigs |
| Text and lists | `++` joins two texts or two lists; `[a, b, c]` writes a list, `[]` an empty one |
| Cases | `Add(a, b)` builds one; `match` takes one apart; `let Add(a, b) = E else F in B` takes one case apart |
| Fields | `r.line` reads a named field; `r with line = A, done = B` is a copy with those fields changed |
| Comparison | `==` and `!=` on anything; `< <= > >=` on two numbers of the same type |
| Logic | `and`, `or`, `not`, `implies` |
| Choice | `if C then A else B` |
| Naming | `let name = A in B` |
| Numbers | `min max abs sqrt floor ceil trunc` |
| From one number type to another | `to_f32 to_f64 to_big to_int fits_f32 fits_int f32_from_bits bits_of` |
| Numbers from text | `f32_of fits_f32 big_of` |
| Text | `to_text len char_at slice starts_with ends_with contains code char` |
| Lists | `len at slice` |

`--` starts a comment. A number may not run straight into a name:
`10px` is an error, not ten followed by a name. `where` and `with` are
reserved words, like `if` and `match`, and cannot be names. The name of
a built-in function cannot be given to a requirement or a definition.

A number written with a decimal point is an f32 and one without is an
int. `abs`, `min` and `max` take ints, bigs, f32s or f64s, both
arguments of `min` and `max` being the same type, and give that type.
`sqrt` takes an f32 or an f64 and gives the same. `floor`, `ceil` and
`trunc` take an f32 or an f64 and give an int. `to_text` takes an int or
a big.

`slice(x, from, to)` gives the characters of a text, or the items of a
list, from position `from` up to but not including `to`. Positions count
from zero, so `slice("hello", 1, 3)` is `"el"`, `slice(x, 0, len(x))` is
all of `x`, and a slice where `from` equals `to` is empty. A slice of a
text is a text and a slice of a list is a list of the same items.

`code` gives the Unicode number of a one-character text and `char` goes
back. `f32_of` gives the f32 nearest to a decimal written out in a text,
and `fits_f32` says whether there is one.

There are no loops. A requirement or definition may call itself, and
that is how repetition is written. Each distinct call is computed once
per question, so the plain recursive definition of Fibonacci runs in
linear time. A recursion that goes more than 10,000 calls deep, or a
question that takes more than 5,000,000 calls, is reported as an error
in the spec.

Exact meanings, which implementations must share:

- `int` is a 64-bit signed integer. Overflow is an error in the spec.
  Integer `/` rounds toward zero, and `%` takes the sign of its left
  side, as in C, Go and Rust but not Python.
- `f32` is IEEE 754 single precision. Each operation is rounded on its
  own, to nearest, ties to even. A result that is infinite or not a
  number is an error in the spec.
- `floor`, `ceil` and `trunc` turn an f32 or an f64 into an int. For an
  f64 it is an error in the spec when the whole number is not an int:
  below -2^63, or 2^63 and above. An f32 is turned away a little
  earlier: when the whole number is nine million million million
  (9.0e18) or more, either side of zero.
- `to_f32` rounds an int to the nearest f32, and an f64 to the nearest
  f32, each in one rounding, ties to even. So `to_f32(to_f64(i))` is
  rounded twice, and for a long int it can differ from `to_f32(i)`.
  `to_f64` of an f32 is exact, and of an int is one rounding.
- `big` is a whole number of any size, and its arithmetic never
  overflows. `/` rounds toward zero and `%` takes the sign of its left
  side, as for an int, so `(a / b) * b + a % b` is always `a`. Dividing
  by zero is an error in the spec, and so is its remainder. There is one
  zero.
- `f64` is IEEE 754 double precision. Each operation is rounded on its
  own, to nearest, ties to even, and a product and a sum are never
  fused into one operation. A result that is infinite or not a number is
  an error in the spec: one that would be 2^1024 or more after rounding,
  a division by zero, the square root of a number below zero. A result
  too small to hold is rounded like any other, to zero if need be, and
  is not an error.
- For an f32 and an f64 alike, a zero has a sign. The two zeros are
  equal in every comparison. A minus sign in front changes the sign and
  nothing else, and `abs` clears it. `min` and `max` give their second
  argument only when it is strictly smaller, or strictly larger, so of
  two zeros they give the first.
- `f32_from_bits` is an error in the spec for a number below 0 or above
  4294967295, and for bits that are an infinity or not a number.
- Text length counts characters (Unicode scalar values), not bytes.
  `char_at` and `at` count from zero; asking for a position that is not
  there is an error in the spec.
- `slice` counts the same way. A slice that asks for what is not there
  is an error in the spec: `from` below zero, `to` above the length, or
  `from` above `to`. Nothing is cut down to fit, and positions are not
  counted back from the end.
- A call that breaks the `where` of a definition is an error in the
  spec.
- `with` works out the value copied and every new value, whether or not
  the field is ever read.
- An argument that breaks its term is **rejected**: a number of any of
  the four types outside the range, a text of the wrong length or with a character that is not
  allowed, a list with the wrong number of items or with a bad item.
  Implementations must refuse it too.
- Inside a spec, what one requirement or definition hands to another, or
  gives back, is checked against its term in the same way, and breaking
  it is an error in the spec. A list that grows as a definition calls
  itself therefore wants a plain `list of` type, not a term with a
  limit on its items.

When generating text for a term with allowed characters, `shall` leans
toward the first one listed. With `of ".#"` most grids are mostly open
floor; with `of "#."` most would be mostly wall.

For a big without a range, generated inputs lean toward small numbers,
the two ends of an int and the numbers just past them, since that is
where an implementation that stops at an int goes wrong. For an f64 they
are what they are for an f32, and some are the f64 next above or below
one of those, which no f32 is.

## Connecting an implementation

`shall match` starts your command once, writes one JSON case per line to
its standard input, and reads one JSON reply per line from its standard
output.

    {"id": 0, "requirement": "days_in_month", "args": [2024, 2]}

Reply with the same `id` and one of:

    {"id": 0, "ok": 29}
    {"id": 0, "rejected": true}
    {"id": 0, "error": "why this case could not be run"}

Ints, text and bools are plain JSON, and a list is a JSON array. A case
is an object with one key, its name, holding its values as an array:
`Add(1, 2)` is `{"Add": [1, 2]}` and a case with no values is
`{"Unclosed": []}`. Named fields change nothing here: the values still
go by position. An f32
is always `{"f32": "0x........"}`, its raw 32 bits in hex, in both
directions, so no number parser can alter it. An f64 is sent the same
way in sixteen digits: `{"f64": "0x3ff8000000000000"}` is one and a
half. A big is `{"big": "-18446744073709551616"}`: its digits as text,
with a minus sign in front when it is below zero and no zeros in front,
since a JSON number cannot be relied on to hold it. Zero is
`{"big": "0"}`.

The adapters in `examples/rust`, `examples/python` and `examples/go` are
40 to 70 lines each and serve all five specs.

## Shall checks itself

`docs/reqs` holds requirements for Shall's own parts, and the tool is
matched against them like any implementation:

    tests/self_test.sh

| File | What it pins down |
|---|---|
| `tokenizer.req.md` | The tokens a piece of source gives, and the value of each number. |
| `expressions.req.md` | How an expression is written and read back, its type, and its value. This covers the parser's precedence rules, the type checker and the evaluator. |
| `markdown.req.md` | What is read out of a page: spec and Python blocks, sections, examples tables, open questions and mentions. |
| `specs.req.md` | The answer a whole small spec gives to a question, through the real parser, checker and evaluator: when an argument is refused by its term, when the spec itself is refused, cases and `match`, one requirement calling another and itself, the longest chain of calls, and that each call is worked out once. |
| `slices.req.md` | What `slice` gives for a text and for a list, when it is an error, and which uses of it the checker accepts. |
| `patterns.req.md` | What a pattern may be, when a `match` is refused, which branch is taken and what its names mean, and the same for a `let` that takes a case apart. |
| `preconditions.req.md` | When a call of a definition with a `where` is an error, and where the checker accepts a condition. |
| `fields.req.md` | What `.` and `with` give for cases with named fields, how they sit among operators, and which uses the checker accepts. |
| `bits.req.md` | What `f32_from_bits` and `bits_of` give, when making an f32 from bits is an error, and which uses the checker accepts. |
| `whole_numbers.req.md` | What arithmetic, comparison and conversion of bigs give, worked out on paper one digit at a time, and which uses of a big the checker accepts. |
| `doubles.req.md` | What f64 arithmetic, the comparisons, and the conversions to and from an f32 and an int give, bit for bit, worked out in ints, and which uses of an f64 the checker accepts. |

The input generator is random, so it has no one right answer to match.
The same script runs tests of what it promises: a generated value
satisfies its term, and one made to break a term breaks it.

Not yet covered: what the checker's and parser's error messages say,
properties and examples, the JSON an implementation is sent, the
commands and the language server. How `shall hold` treats a `where` is
a matter of the commands, so it is covered by tests in `src` and not by
a requirement.

Source text and Markdown that happen to be valid are too rare to hit by
chance, so those files generate trees and lists of lines, and a
requirement in each says what text a tree or a line stands for.

Some of those requirements are written in Python for now:

```
requirement tokens(source: Source) -> Lexed in python
```

The body is the Python function of that name in a `python` block of the
same file. The terms, examples and properties around it are ordinary
Shall.

| File | In Shall | In Python |
|---|---|---|
| `tokenizer.req.md` | `tokens`, `int_value` | `float_value` |
| `expressions.req.md` | `written`, `parsed`, `type_of` | `value_of` |
| `markdown.req.md` | all of it | |
| `specs.req.md` | all of it | |
| `slices.req.md` | all of it | |
| `patterns.req.md` | all of it | |
| `preconditions.req.md` | all of it | |
| `fields.req.md` | all of it | |
| `bits.req.md` | all of it | |
| `whole_numbers.req.md` | all of it | |
| `doubles.req.md` | all of it | |

A requirement written in Shall can call one written in Python, but not
the other way round. So `value_of` keeps a Python copy of the type rules
that `type_of` states in Shall, until it moves too.

There are two reasons for the Python. The language cannot yet describe all of
itself, and a requirement run by Shall's evaluator could not catch a
mistake that evaluator shares, whereas Python shares nothing with it.

This is not a feature of the language. Only a build made with
`cargo build --features bootstrap` accepts it, released builds do not,
and the plan is for each file to move to Shall as the language becomes
able to say it.

## Editor support

### Language server

`shall lsp` reports everything `shall hold` would, as you type: syntax and
type errors, stale names in prose, examples that disagree with their
requirement, properties with a counterexample, and requirements that have
no answer for some input. Open questions show as information. It also
answers:

- **Hover** on a term, requirement or built-in function, in a spec block
  or in backticks in prose.
- **Go to definition** for terms and requirements.
- **Completion** of terms, requirements, keywords and built-ins inside
  spec blocks, and of names inside backticks in prose.
- **Outline** of terms, requirements and properties.

While typing, each check tries the same inputs every time and gives up
after a tenth of a second, so it is quicker than `shall hold` and can
miss what the full run finds.

### Tree-sitter grammar

`tree-sitter-shall` is a grammar for the contents of a `spec` block, with
highlight queries. Regenerate and test it with:

    cd tree-sitter-shall && tree-sitter generate && tree-sitter test

### Neovim

`editors/nvim` is a plugin for Neovim 0.11 or later that sets up both. It
highlights `spec` blocks inside Markdown and starts the language server
for files named `*.req.md`. Build its parts once:

    editors/nvim/build.sh

Then load the directory. With lazy.nvim:

    { dir = '~/src/shall/editors/nvim' }

Without a plugin manager, in `init.lua`:

    vim.opt.runtimepath:append(vim.fn.expand('~/src/shall/editors/nvim'))

Highlighting needs tree-sitter highlighting to be on for Markdown.

### Tests

    python3 tests/lsp_test.py
    nvim --clean --headless -l tests/nvim_test.lua

## Releasing

Set the version in `Cargo.toml`, commit, then push a matching tag:

    git tag v0.1.1 && git push origin v0.1.1

The release workflow runs the tests, builds `shall` for Linux and macOS
on x86-64 and ARM, and publishes a GitHub release with the archives,
their checksums and `install.sh`.

## Limits

- **Matching is testing, not proof.** It shows agreement on the inputs
  tried. Only when every parameter is a ranged int, a ranged big or a
  bool, and there are at most 200,000 combinations, does `shall` try
  every valid input and say so.
- **Properties are tested the same way.** They are proved only by listing
  every input, under the same limit. Handing them to a solver is not
  built.
- **Fields need a term with one case.** A dot and `with` are refused
  for a term with several cases, even when every case has the field.
- **Patterns are not checked for gaps or overlap.** Only a pattern that
  looks inside nothing covers its case, and only a pattern after such a
  one is reported as unreachable.
- **No functions as values.** There is no map or filter; working through
  a list means recursing on a position.
- **A spec that searches is slow to check.** The shortest-path example
  takes about six seconds to hold, and that is with the time limit.
- **No shrinking.** Failures are shown shortest first, not reduced to a
  minimal case.
- **Editor positions are by line.** The parser records lines, not
  columns, so a diagnostic underlines its whole line.
- **The server re-reads the whole file on every change.** That is fine
  for files of a few hundred lines.

## License

MIT. See [LICENSE](LICENSE).
