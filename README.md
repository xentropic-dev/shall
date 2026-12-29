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
term Index: natural, 0..90

requirement fibonacci(n: Index) -> natural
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
term NAME: number | integer | natural | real | text | bool
term NAME: i8 | i16 | i32 | i64 | u8 | u16 | u32 | u64 | f32 | f64
term NAME: NUMBER TYPE, LO..HI
term NAME: real, within AMOUNT
term NAME: real, LO..HI, within PERCENT%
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
list. The base types are `text`, `bool` and the types for a number,
which have a section below.

A term can be one of several cases, each carrying its own values. A case
name starts with a capital letter and is unique in the file. A term may
contain itself:

```
term Expr: Number(integer) | Add(Expr, Expr) | Negate(Expr)

requirement value(e: Expr) -> integer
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
- an Integer, a text, `true` or `false`, which fits the value equal to
  it. An Integer may have a minus sign, and must be one the type of the
  value can hold. A number with a point or a list may not be written;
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
term Reader: Reading(words: list of text, line: natural, done: bool)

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
define digit_at(digits: text, place: natural) -> integer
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

### Numbers

A spec says as much about a number as the requirement needs, and no
more. `number` says only that it is a number. `u8` says it fits eight
bits.

```
number                              any number
├── integer                         no fractional part, any size
│   ├── natural                     zero or more, any size
│   │   └── u64 ⊃ u32 ⊃ u16 ⊃ u8    zero or more, limited size
│   └── i64 ⊃ i32 ⊃ i16 ⊃ i8        negatives too, limited size
└── real                            may have a fractional part, precision not stated
    ├── f64                         about 16 significant figures
    └── f32                         about 7 significant figures
```

Read `⊃` as "contains": every `u8` is a `u16`. Every `f32` is also an
`f64`, since 64 bits hold any 32-bit value exactly.

The four words from mathematics are the plain types. They say what kind
of number a value is and nothing about how a machine holds it.

| Plain type | Means |
|---|---|
| `number` | Any number: an Integer or a Real. |
| `integer` | No fractional part, any size, negative or not. Always exact. |
| `natural` | An Integer that is zero or more, any size. |
| `real` | May have a fractional part. Held approximately, and worked out in 64 bits. |

The rest are the sized types. Each states a size or a precision, and is
a narrower kind of one plain type.

| Sized type | Means |
|---|---|
| `i8`, `i16`, `i32`, `i64` | An Integer that fits in that many bits, with a sign. |
| `u8`, `u16`, `u32`, `u64` | A Natural that fits in that many bits. |
| `f32` | A Real kept in 32 bits, IEEE 754 single precision. |
| `f64` | A Real kept in 64 bits, IEEE 754 double precision. |

A plain type never fails for size or for sign, except that a Natural is
never below zero. A sized type is for a requirement that is about the
limit: a counter that must not pass 255, or an answer that must be the
same 32 bits in every implementation.

An Integer is exact and a Real is not, so the two are kept apart. A Real
is never an Integer, even with nothing after the point: `1.5 * 2` is the Real 3.0,
not the Integer 3.

```
term Count:  natural
term Dozen:  integer, 0..12
term Level:  u8, 1..100
term Force:  f32, 0.0..100.0
term Pixels: real, -4096..4096
term Yards:  real, 0..200, within 0.01
```

The two ends of a range belong to the term. On a term for a Real they
may be written with or without a point.

#### Writing a number

How a number is written says which kind it is. `7` is an Integer, of any
length. `7.0` and `1.5` are Reals.

A written number takes on a sized type when it meets one. With
`distance` an `f32`, `distance <= 4` compares two f32s, and in
`distance + 0.1` the 0.1 is the f32 nearest to a tenth, rounded once
from the digits as written. A minus sign in front of a written number is
part of it. A written number that the sized type cannot take, such as
300 beside a `u8`, stays the Integer or the Real it is, and the two meet
as any two types do.

#### Arithmetic

- **Integer with Integer is exact.** `+`, `-` and `*` give an Integer,
  and can never be too large.
- **Natural minus Natural is an Integer.** `3 - 5` is -2.
- **Integer with Real gives a Real.** The Integer becomes the Real equal
  to it. If there is none, because it is too long, that is an error in
  the spec: nothing loses precision without it being written.
- **In a sized type the answer must still fit.** In a `u8`, `3 - 5` is an
  error in the spec, and so is `200 + 100`.
- **In `f32` and `f64` each operation is rounded on its own** to that
  precision, to nearest, ties to even. An answer too large to hold is an
  error in the spec.

When two different types meet, both move up the tree until they meet,
and the arithmetic is done there.

| Meeting | Done as |
|---|---|
| `i32 + i64` | `i64`, the wider of two sized types when one is inside the other |
| `f32 * f64` | `f64` |
| `i64 + u64`, `u8 + i8` | plain Integers |
| `u16 + natural` | Naturals |
| `f32 * count`, with `count` an Integer | a Real, in 64 bits |
| `f32 + x`, with `x` a `real` | a Real, in 64 bits |
| a `number` and anything | a Number: as Integers when both values are Integers, as Reals otherwise |

To have the answer in a narrower type again, write it:
`f32(speed * count)`.

A minus sign in front of anything but a written number is zero minus it,
in its own type. So for a Natural it gives an Integer, and for a `u8` it
is an error in the spec unless the number is zero. For a Real it changes
the sign and nothing else.

`abs` gives the type it was given. `min` and `max` give the type where
their two arguments meet. `sqrt` takes a Real and gives the same
precision; an Integer handed to it becomes the equal Real first.

#### Division

`/` gives the true quotient.

- An Integer divided by an Integer is an Integer when it divides exactly
  and a Real when it does not. `6 / 2` is 3 and `7 / 2` is 3.5. Its type
  is `number`, whatever Integer types the two sides had.
- A quotient that is not exact is the Real nearest to the true quotient,
  in one rounding.
- With a Real on either side the answer is a Real: `6.0 / 2` is 3.0.
- Division that rounds is written out: `floor(a / b)`.
- `div` and `mod` are the short words for it. They round down, so
  `-7 div 2` is -4 and `-7 mod 2` is 1. What is left has the sign of the
  right side.
- `quot` and `rem` round toward zero, so `-7 quot 2` is -3 and
  `-7 rem 2` is -1. What is left has the sign of the left side. They are
  for a requirement that follows code written in C, Rust or Go.
- The four words take Integers only, bind like `*`, and give the type
  where their two sides meet.
- Dividing by zero is an error in the spec, whichever way it is written.
- There is no `%` operator. `%` is only the per cent sign of a tolerance.

This is how published pseudocode is written. A midpoint is
`floor((low + high) / 2)`, with the floor shown. A size known to divide
exactly is written bare, as `n / 2`. If `n` turns out odd where an
Integer is needed, that is an error in the spec, and `shall hold` finds
it.

#### Rounding

`floor`, `ceil`, `trunc` and `round` take any number and give an
Integer, of whatever size it takes. Of an Integer each gives that
Integer.

| Word | Gives | 2.5 | -2.5 |
|---|---|---|---|
| `floor` | the Integer at or below | 2 | -3 |
| `ceil` | the Integer at or above | 3 | -2 |
| `trunc` | the Integer toward zero | 2 | -2 |
| `round` | the nearest Integer, a half going away from zero | 3 | -3 |

#### Moving between types

- **Up the tree happens by itself.** A `u8` may be used as a `natural`,
  an `integer` or a `number`. An `f32` may be used as an `f64` or a
  `real`.
- **Down among the plain types is checked by the value.** A `number` may
  be used where an Integer is needed, and an `integer` where a Natural
  is. If the value turns out to be a Real, even 3.0, or
  to be below zero, that is an error in the spec.
- **An Integer may be used where a Real is needed**, as in `sqrt(2)`. It
  becomes the equal Real, or is an error in the spec when there is none.
- **A Real is never used as an Integer by itself.** A rounding word says
  which Integer is meant.
- **To a sized type is written**, with the type's name: `i64(n)`,
  `u8(n)`, `f32(x)`, `f64(x)`.

| | |
|---|---|
| `i8(n)` to `u64(n)` | The Integer `n` as that type. An error in the spec when it does not fit. The checker refuses a Real here: round it first. |
| `f32(x)`, `f64(x)` | The number of that precision nearest to an Integer or a Real, in one rounding, ties to even. An error in the spec only when the nearest would be too large to hold. From an f32 to an f64 nothing is lost. |

A written number handed straight to the name of a type is read at that
precision from its digits: `f32(0.1)` is the f32 nearest to a tenth.

A parameter that is a `number` is tried with Integers and with Reals.
The kind of the answer follows the values: for `x * 2`, 3 gives the
Integer 6 and 1.5 gives the Real 3.0.

#### Numbers, text and bits

| | |
|---|---|
| `text(n)` | A number as text. An Integer is its digits, with a minus sign in front when it is below zero. A Real is the fewest digits that read back as the same Real at its own precision, with no exponent and a digit on each side of the point: five is `"5.0"`. |
| `integer(t)` | The Integer written in a text: one or more digits, with at most a minus sign in front. Anything else is an error in the spec. |
| `real(t)` | The Real nearest to what a text says: digits, or digits, a point and digits, with at most a minus sign in front. |
| `f32(t)`, `f64(t)` | The same at a stated precision, in one step from the digits. `f32(real(t))` is two steps, and can differ. |
| `bits(x)` | The 32 bits of an f32 or the 64 bits of an f64, as one Integer, sign bit highest. A plain Real has no bits to give. |
| `f32_from_bits(n)`, `f64_from_bits(n)` | The number whose bits are the Integer `n`. An error in the spec when `n` is below zero or too long, and for bits that are an infinity or not a number. |

```
define next_above(x: f32) -> f32
  = f32_from_bits(bits(x) + 1)
```

The bits are for a spec that must say exactly which number is meant,
without trusting anything that reads digits.

An f32 is a sign, eight bits of exponent and 23 of fraction, so its
Integer is `sign * 2147483648 + exponent * 8388608 + fraction`:

- Exponent 1 to 254: the size is `8388608 + fraction`, times two to the
  power of the exponent less 150. So 1065353216, which is exponent 127
  and fraction 0, is 8388608 times 2^-23, or 1.0.
- Exponent 0: the size is the fraction times 2^-149. These are zero and
  the numbers too small for the rule above.
- Exponent 255: an infinity, or not a number at all. No number in a spec
  is either.

A sign of 1 puts the number below zero. On its own it is the zero below
zero, which is equal to 0.0 and has different bits. An f64 is the same
with eleven bits of exponent and 52 of fraction.

#### How close is close enough

A sized type is compared exactly: an `f32` answer must be the same 32
bits. An Integer must be the same Integer.

A plain `real` leaves its precision unstated, so it cannot be held to
exact bits. It is compared to a tolerance, and the spec must state one.
Until it does, a Real answer cannot be matched, and `shall match` says
so. There is no tolerance by default.

A tolerance belongs to a term, since it is a fact about the quantity:

```
term Pixels: real, -4096..4096
term Yards:  real, 0..200, within 0.01
term Share:  real, within 0.1%

requirement yards_between(dx: Pixels, dy: Pixels) -> Yards
  = sqrt(dx * dx + dy * dy) / 32

example yards_between(96.0, 128.0) = 5.0
```

It is an amount, `within 0.01`, or a share of the right answer,
`within 0.1%`. A term states one or the other, last, after the range
when there is one. The amount is one number written out, above zero.
Only a term for a `real` or a `number` may state one.

- An implementation's answer matches when it is no further from the
  right answer than the tolerance. An answer exactly that far away
  matches.
- An example passes the same way, and nothing more is written.
- A plain type is compared as a number, however the answer arrives: 3.0
  matches the Integer 3.
- A tolerance on a `number` term applies when the answer is a Real.
- A share of the answer matches only exactly zero when the right answer
  is zero. A quantity that can be zero wants an amount.
- Each Real inside a list or a case is compared by the tolerance of its
  own term.

Two numbers are compared for closeness with the same word:

```
property for all dx: Pixels, dy: Pixels:
  yards_between(dx, dy) within 0.01 of yards_between(-dx, -dy)
```

`a within 0.01 of b` holds when the two are no further apart than the
amount, and `a within 5% of b` when they are no further apart than that
share of the size of `b`. Nothing is rounded in working it out. It binds
as the other comparisons do.

`==` and `!=` are refused whenever either side is a plain `real`,
whether the other is a Real or an Integer: `sqrt(x) * sqrt(x) == x` is
false for most `x`. Write `within ... of`, or use a sized type. `<`,
`<=`, `>` and `>=` are allowed between any two numbers and are exact.
`==` is allowed on Integers and on sized types. On a `number` it is
allowed, and is an error in the spec when a side turns out to be a Real.

A tolerance only helps an answer that is a number. A requirement that
answers true or false from a comparison, such as `distance <= 4`, still
turns exactly at the boundary.

### Expressions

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

`--` starts a comment. A number may not run straight into a name:
`10px` is an error, not ten followed by a name. `where`, `with`,
`within`, `div`, `mod`, `quot` and `rem` are reserved words, like `if`
and `match`, and cannot be names. Nor can the names of the fourteen
types for a number. The name of a built-in function cannot be given to a
requirement or a definition.

`len` and `code` give Integers. A position handed to `at`, `char_at` or
`slice` is an Integer of any type, checked by its value.

`slice(x, from, to)` gives the characters of a text, or the items of a
list, from position `from` up to but not including `to`. Positions count
from zero, so `slice("hello", 1, 3)` is `"el"`, `slice(x, 0, len(x))` is
all of `x`, and a slice where `from` equals `to` is empty. A slice of a
text is a text and a slice of a list is a list of the same items.

`code` gives the Unicode number of a one-character text and `char` goes
back.

There are no loops. A requirement or definition may call itself, and
that is how repetition is written. Each distinct call is computed once
per question, so the plain recursive definition of Fibonacci runs in
linear time. A recursion that goes more than 10,000 calls deep, or a
question that takes more than 5,000,000 calls, is reported as an error
in the spec.

Exact meanings, which implementations must share:

- An Integer is exact at any size. In a sized type for an Integer an
  answer that does not fit is an error in the spec; nothing wraps round.
- `/` between Integers is exact or is the nearest Real to the true
  quotient, rounded once. `div` and `mod` round down, `quot` and `rem`
  toward zero, so `(a div b) * b + a mod b` and
  `(a quot b) * b + a rem b` are both always `a`. Dividing by zero is an
  error in the spec, and so is what is left of it.
- `f32` is IEEE 754 single precision and `f64` double. A plain `real`
  is worked out as an `f64`. Each operation is rounded on its own, to
  nearest, ties to even, and a product and a sum are never fused into
  one operation. A result that is infinite or not a number is an error
  in the spec: one too large after rounding, a division by zero, the
  square root of a number below zero. A result too small to hold is
  rounded like any other, to zero if need be, and is not an error.
- A Real has two zeros. They are equal in every comparison. A minus
  sign in front changes the sign and nothing else, and `abs` clears it.
  `min` and `max` give their second argument only when it is strictly
  smaller, or strictly larger, so of two zeros they give the first.
- `floor`, `ceil`, `trunc` and `round` give the exact Integer, however
  large.
- A written number that meets a sized type is rounded once, from its
  digits. `f32(x)` and `f64(x)` round once from the number they are
  handed, so `f32(f64(n))` is rounded twice, and for a long Integer it
  can differ from `f32(n)`.
- Comparing an Integer with a Real is exact: neither is rounded first.
- `f32_from_bits` is an error in the spec for a number below 0 or above
  4294967295, and for bits that are an infinity or not a number.
  `f64_from_bits` is the same for 64 bits.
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
- An argument that breaks its term is **rejected**: a number outside
  the range of its term or outside its type, such as 256 for a `u8` or
  -1 for a `natural`, a text of the wrong length or with a character
  that is not allowed, a list with the wrong number of items or with a
  bad item. Implementations must refuse it too.
- Inside a spec, what one requirement or definition hands to another, or
  gives back, is checked against its term in the same way, and breaking
  it is an error in the spec. A list that grows as a definition calls
  itself therefore wants a plain `list of` type, not a term with a
  limit on its items.

When generating text for a term with allowed characters, `shall` leans
toward the first one listed. With `of ".#"` most grids are mostly open
floor; with `of "#."` most would be mostly wall.

Generated numbers lean toward where implementations go wrong:

- An Integer or a Natural without a range: mostly small numbers, with
  zero, one and minus one often among them; some at the two ends of each
  sized type and a step past them; some around 2^53, the last Integer
  that 64 bits of precision count without a gap; and a few of many
  digits. A Natural is never below zero.
- With a range: its two ends and the numbers next to them often, zero
  when it is inside, and the rest spread over the range.
- A sized type for an Integer: its two ends and the numbers next to
  them, zero, one and minus one, and the rest spread over the type.
- A Real: Reals with nothing after the point, those and a half, the two ends of the range when
  there is one, numbers spread between, and some the next Real above or
  below one of those. Without a range, a few very large and very small
  ones. Never an infinity and never not a number.
- An `f32` or an `f64`: the same at its own precision, with the largest
  and the smallest it holds among them, and both zeros.
- A `number`: an Integer about half the time and a Real the other half.

`shall match` also sends values that break a term, to see that they are
refused: a number just outside its range, or outside its sized type.

## Connecting an implementation

`shall match` starts your command once, writes one JSON case per line to
its standard input, and reads one JSON reply per line from its standard
output.

    {"id": 0, "requirement": "days_in_month", "args": [2024, 2]}

Reply with the same `id` and one of:

    {"id": 0, "ok": 29}
    {"id": 0, "rejected": true}
    {"id": 0, "error": "why this case could not be run"}

Text and bools are plain JSON, and a list is a JSON array. A case
is an object with one key, its name, holding its values as an array:
`Add(1, 2)` is `{"Add": [1, 2]}` and a case with no values is
`{"Unclosed": []}`. Named fields change nothing here: the values still
go by position.

Numbers of a plain type look plain:

| Type | Sent as |
|---|---|
| An Integer of any type for one, up to 2^53 either side of zero | a JSON number, `42` |
| A larger Integer | its digits in a text, `"-18446744073709551616"` |
| A plain Real | a JSON number with the fewest digits that read back the same, `5.0` |
| `f32` | `{"f32": "0x3fc00000"}`, its raw 32 bits in hex |
| `f64` | `{"f64": "0x3ff8000000000000"}`, its raw 64 bits in hex |

Every JSON reader holds an Integer up to 2^53 exactly, and past that a
JSON number cannot be relied on. An `f32` and an `f64` go as bits in
both directions, so no number parser can alter them. A plain Real is
matched by its tolerance, so it needs no exact bits, and an adapter for
a requirement written in plain types needs no special handling.

In a reply, a number of a plain type may be a JSON number or digits in a
text, whichever suits the implementation, and any JSON number is read:
`3`, `3.0` and `"3"` are all the Integer three where an Integer is
expected.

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
| `bits.req.md` | What `f32_from_bits` and `bits` give for an f32, what each bit means, when making an f32 from bits is an error, and which uses the checker accepts. |
| `whole_numbers.req.md` | What arithmetic, comparison and conversion of Integers of any size give, worked out on paper one digit at a time, and which uses the checker accepts. |
| `doubles.req.md` | What f64 arithmetic, the comparisons, and the conversions to and from an f32 and an Integer give, bit for bit, worked out in Integers, and which uses of an f64 the checker accepts. |
| `numbers.req.md` | The number model: which type a written number takes on, where two types meet, what arithmetic, the division words, the rounding words and the comparisons give in every type, what moving between types does, and which values a type lets in. |
| `conversions.req.md` | What `text`, `integer`, `real`, `f32` and `f64` give for a number and for a text, and the bits of an f32 and an f64 both ways. |
| `tolerance.req.md` | What `within ... of` gives, when an answer matches the right one under each kind of term, and when an example passes. |

The input generator is random, so it has no one right answer to match.
The same script runs tests of what it promises: a generated value
satisfies its term, and one made to break a term breaks it.

Not yet covered: what the checker's and parser's error messages say,
properties, the JSON an implementation is sent, the commands and the
language server. How `shall hold` treats a `where` is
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
| `numbers.req.md` | all of it | |
| `conversions.req.md` | all of it | |
| `tolerance.req.md` | all of it | |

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
  tried. Only when every parameter is an Integer with a range, a sized
  type for an Integer or a bool, and there are at most 200,000
  combinations, does `shall` try every valid input and say so.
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
