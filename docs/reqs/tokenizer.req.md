# Tokenizer

The tokenizer is the first thing Shall does with a spec block: it turns
the text into tokens. This file says what tokens a piece of source
gives, and the tokenizer in the tool is matched against it.

One of the three requirements here, `float_value`, is written in
Python, not in Shall. Shall cannot yet describe all of itself, and a
requirement run by Shall's own evaluator could not catch a mistake that
evaluator shares. Python shares nothing with it. Only a build of Shall
made for checking itself accepts this; everyone else writes requirements
in Shall. Everything else here is ordinary Shall.

## What is tokenized

Source is drawn from a small set of characters chosen because they
collide in interesting ways: a space, a line break, the letters a and n,
an underscore, the digits 0 and 1, the punctuation `. - + = < > ! ( ) ,`,
a double quote and a backslash.

```spec
term Source: text, 0..16 chars of " \nan_01.-+=<>!(),\"\\"
```

A `Source` holding any other character is outside this spec. The letter
n is there so that the escape for a line break gets tried.

## Tokens

A token is one of five kinds, each carrying its value: a name with its
spelling, an int with its number, a float with its number, a text with
its contents after escapes are resolved, and a symbol with its spelling.
Keywords are names; the tokenizer does not tell them apart.

Every token also carries where it is: the number of characters before
its first character, and the number before the character after its
last. Lines and columns can be worked out from these.

```spec
term Token:
  | Name(text, integer, integer)
  | Int(integer, integer, integer)
  | Float(f32, integer, integer)
  | Text(text, integer, integer)
  | Symbol(text, integer, integer)
```

Tokenizing either succeeds with a list of tokens, or fails with the
tokens read before the failure, a `Problem`, and the number of
characters before the place it happened.

```spec
term Problem: Unexpected | Unclosed | Escape | IntTooLarge | FloatTooLarge

term Lexed: Tokens(list of Token) | Failed(list of Token, Problem, integer)

requirement tokens(source: Source) -> Lexed
  = tokens_from(source, 0)
```

### One step at a time

The source is read from the left, one `Step` at a time. A step from a
place in the source either skipped something that gives no token and
says where it stopped, or took one token, or got stuck on a `Problem`
at some place. A place is a `Position`: the number of characters
before it.

```spec
term Position: integer, 0..64

term Step: Skipped(integer) | Took(Token) | Stuck(Problem, integer)
```

The tokens from a place are the token the next step takes, if it takes
one, and then the tokens from where that step ended. A step that gets
stuck ends the reading, and the tokens before it are kept.

```spec
define tokens_from(source: Source, at: Position) -> Lexed
  = if at >= len(source) then Tokens([])
    else match step(source, at)
      | Skipped(end)          -> tokens_from(source, end)
      | Stuck(problem, place) -> Failed([], problem, place)
      | Took(token) ->
          (match tokens_from(source, token_end(token))
            | Tokens(found)                 -> Tokens([token] ++ found)
            | Failed(found, problem, place) -> Failed([token] ++ found, problem, place))
```

The character a step starts at decides what it reads. The sections
below say how far each kind of thing runs and what it is worth.

```spec
define step(source: Source, at: Position) -> Step
  where at < len(source)
  = if space_at(source, at) then Skipped(at + 1)
    else if comment_at(source, at) then Skipped(comment_end(source, at))
    else if name_start_at(source, at) then name(source, at)
    else if digit_at(source, at) then numeral(source, at)
    else if char_at(source, at) == "\"" then quoted(source, at + 1, at, "")
    else symbol(source, at)
```

### Spaces and comments

Spaces and line breaks separate tokens and produce none. Two minus signs
start a comment that runs to the end of the line and produces no token.
This holds wherever they appear, so `5--3` is the int 5 and nothing
more. Five minus negative three is written `5 - -3`.

`two_at` gives the two characters at a place, or nothing when fewer
than two are left. A comment ends before the line break that follows
it, or where the source ends.

```spec
define space_at(source: Source, at: Position) -> bool
  = at < len(source)
    and (char_at(source, at) == " " or char_at(source, at) == "\n")

define two_at(source: Source, at: Position) -> text
  = if at + 2 <= len(source) then slice(source, at, at + 2) else ""

define comment_at(source: Source, at: Position) -> bool
  = two_at(source, at) == "--"

define comment_end(source: Source, at: Position) -> integer
  = if at >= len(source) or char_at(source, at) == "\n" then at
    else comment_end(source, at + 1)
```

```spec
example tokens("") = Tokens([])
example tokens(" \n ") = Tokens([])
example tokens("1--1") = Tokens([Int(1, 0, 1)])
example tokens("1 - -1") = Tokens([Int(1, 0, 1), Symbol("-", 2, 3), Symbol("-", 4, 5), Int(1, 5, 6)])
example tokens("a -- n\nn") = Tokens([Name("a", 0, 1), Name("n", 7, 8)])
```

### Names

A name starts with an ASCII letter or an underscore and continues with
ASCII letters, digits and underscores. Its spelling is every character
from its first to where that stops.

```spec
term Character: text, 1..1 chars

define is_digit(c: Character) -> bool
  = code("0") <= code(c) and code(c) <= code("9")

define starts_name(c: Character) -> bool
  = c == "_"
    or (code("a") <= code(c) and code(c) <= code("z"))
    or (code("A") <= code(c) and code(c) <= code("Z"))

define digit_at(source: Source, at: Position) -> bool
  = at < len(source) and is_digit(char_at(source, at))

define name_start_at(source: Source, at: Position) -> bool
  = at < len(source) and starts_name(char_at(source, at))

define name_end(source: Source, at: Position) -> integer
  = if name_start_at(source, at) or digit_at(source, at)
    then name_end(source, at + 1)
    else at

define name(source: Source, at: Position) -> Step
  where name_start_at(source, at)
  = let end = name_end(source, at) in
    Took(Name(slice(source, at, end), at, end))
```

```spec
example tokens("an_1 _0") = Tokens([Name("an_1", 0, 4), Name("_0", 5, 7)])
```

### Numbers

An int is one or more digits. Leading zeros are allowed, so `007` is one
int worth 7.

A float is digits, a dot, and digits. Both sides are needed. A dot only
belongs to a number when a digit follows it, and never starts one. So
`1.` is an int and the dot symbol, `.5` is the dot symbol and an int,
`1..20` is an int, the range symbol and an int, and `1.a` is an int, the
dot symbol and a name. After a float a dot is a symbol again: `1.0.1` is
a float, a dot and an int.

A number may not run straight into a name. `12abc` is a failure at the
letter, not an int followed by a name. Every other pair of tokens may
touch.

The value of a number is said further down, by `int_value` and
`float_value`. One too large to hold is a failure placed at its first
digit. Running into a name is looked for first.

```spec
define digits_end(source: Source, at: Position) -> integer
  = if digit_at(source, at) then digits_end(source, at + 1) else at

define numeral(source: Source, at: Position) -> Step
  where digit_at(source, at)
  = let dot = digits_end(source, at) in
    let is_float = dot < len(source)
                   and char_at(source, dot) == "."
                   and digit_at(source, dot + 1) in
    let end = if is_float then digits_end(source, dot + 1) else dot in
    if name_start_at(source, end) then Stuck(Unexpected, end)
    else if is_float then
      let FloatValue(value) = float_value(slice(source, at, dot), slice(source, dot + 1, end))
        else Stuck(FloatTooLarge, at) in
      Took(Float(value, at, end))
    else
      let IntValue(value) = int_value(slice(source, at, end))
        else Stuck(IntTooLarge, at) in
      Took(Int(value, at, end))
```

```spec
example tokens("001") = Tokens([Int(1, 0, 3)])
example tokens("1.10") = Tokens([Float(1.1, 0, 4)])
example tokens("1..10") = Tokens([Int(1, 0, 1), Symbol("..", 1, 3), Int(10, 3, 5)])
example tokens("1.") = Tokens([Int(1, 0, 1), Symbol(".", 1, 2)])
example tokens(".1") = Tokens([Symbol(".", 0, 1), Int(1, 1, 2)])
example tokens("1.a") = Tokens([Int(1, 0, 1), Symbol(".", 1, 2), Name("a", 2, 3)])
example tokens("1.0.1") = Tokens([Float(1.0, 0, 3), Symbol(".", 3, 4), Int(1, 4, 5)])
example tokens("10a") = Failed([], Unexpected, 2)
example tokens("1.0_") = Failed([], Unexpected, 3)
example tokens("a(1)n") = Tokens([Name("a", 0, 1), Symbol("(", 1, 2), Int(1, 2, 3), Symbol(")", 3, 4), Name("n", 4, 5)])
```

### Text

A text starts and ends with a double quote. It cannot contain a line
break. Inside it a backslash must be followed by a double quote, a
backslash, the letter n (a line break) or the letter t (a tab); any
other pair is a failure, placed at the backslash. A text that is not
closed is a failure placed at its opening quote.

A text is read one character at a time from just after its opening
quote, keeping the contents so far. `escaped` says what the character
after a backslash stands for.

```spec
term Meaning: Means(text) | MeansNothing

define escaped(source: Source, at: Position) -> Meaning
  = if at >= len(source) then MeansNothing
    else let c = char_at(source, at) in
      if c == "\"" or c == "\\" then Means(c)
      else if c == "n" then Means("\n")
      else if c == "t" then Means("\t")
      else MeansNothing

define quoted(source: Source, at: Position, opened: Position, so_far: text) -> Step
  = if at >= len(source) or char_at(source, at) == "\n" then Stuck(Unclosed, opened)
    else let c = char_at(source, at) in
      if c == "\"" then Took(Text(so_far, opened, at + 1))
      else if c != "\\" then quoted(source, at + 1, opened, so_far ++ c)
      else
        let Means(meant) = escaped(source, at + 1) else Stuck(Escape, at) in
        quoted(source, at + 2, opened, so_far ++ meant)
```

```spec
example tokens("\"a n\"") = Tokens([Text("a n", 0, 5)])
example tokens("\"\\n\\\"\\\\\"") = Tokens([Text("\n\"\\", 0, 8)])
example tokens("a\"n\"a") = Tokens([Name("a", 0, 1), Text("n", 1, 4), Name("a", 4, 5)])
example tokens("1 \"a") = Failed([Int(1, 0, 1)], Unclosed, 2)
example tokens("\"a\nn\"") = Failed([], Unclosed, 0)
example tokens("\"a\\a\"") = Failed([], Escape, 2)
example tokens("\"\\") = Failed([], Escape, 1)
```

### Symbols

The symbols are `->`, `==`, `!=`, `<=`, `>=`, `++`, `..`, `.`, `(`, `)`,
`[`, `]`, `,`, `:`, `=`, `<`, `>`, `+`, `-`, `*`, `/`, `%` and `|`. The
longest one that fits is taken, so `+++` is `++` then `+`, `<==` is
`<=` then `=`, and three dots are `..` then `.`. An exclamation mark on
its own is a failure.

```spec
define is_symbol(spelling: text) -> bool
  = spelling == "->" or spelling == "==" or spelling == "!="
    or spelling == "<=" or spelling == ">=" or spelling == "++"
    or spelling == ".." or spelling == "." or spelling == "("
    or spelling == ")" or spelling == "[" or spelling == "]"
    or spelling == "," or spelling == ":" or spelling == "="
    or spelling == "<" or spelling == ">" or spelling == "+"
    or spelling == "-" or spelling == "*" or spelling == "/"
    or spelling == "%" or spelling == "|"

define symbol(source: Source, at: Position) -> Step
  where at < len(source)
  = if is_symbol(two_at(source, at))
    then Took(Symbol(two_at(source, at), at, at + 2))
    else if is_symbol(char_at(source, at))
    then Took(Symbol(char_at(source, at), at, at + 1))
    else Stuck(Unexpected, at)
```

```spec
example tokens("+++") = Tokens([Symbol("++", 0, 2), Symbol("+", 2, 3)])
example tokens("<==") = Tokens([Symbol("<=", 0, 2), Symbol("=", 2, 3)])
example tokens("->>") = Tokens([Symbol("->", 0, 2), Symbol(">", 2, 3)])
example tokens("a.n") = Tokens([Name("a", 0, 1), Symbol(".", 1, 2), Name("n", 2, 3)])
example tokens("a..n") = Tokens([Name("a", 0, 1), Symbol("..", 1, 3), Name("n", 3, 4)])
example tokens("a...n") = Tokens([Name("a", 0, 1), Symbol("..", 1, 3), Symbol(".", 3, 4), Name("n", 4, 5)])
example tokens("a ! n") = Failed([Name("a", 0, 1)], Unexpected, 2)
```

### Tokens come in order

Whatever the source, each token starts at or after the end of the one
before it, and is at least one character long.

```spec
define token_start(token: Token) -> integer
  = match token
      | Name(spelling, start, stop) -> start
      | Int(value, start, stop)     -> start
      | Float(value, start, stop)   -> start
      | Text(value, start, stop)    -> start
      | Symbol(spelling, start, stop) -> start

define token_end(token: Token) -> integer
  = match token
      | Name(spelling, start, stop) -> stop
      | Int(value, start, stop)     -> stop
      | Float(value, start, stop)   -> stop
      | Text(value, start, stop)    -> stop
      | Symbol(spelling, start, stop) -> stop

define read(lexed: Lexed) -> list of Token
  = match lexed
      | Tokens(found) -> found
      | Failed(found, problem, place) -> found

define in_order(found: list of Token, from: Position, after: integer) -> bool
  = from >= len(found)
    or (token_start(at(found, from)) >= after
        and token_end(at(found, from)) > token_start(at(found, from))
        and in_order(found, from + 1, token_end(at(found, from))))

property for all source: Source: in_order(read(tokens(source)), 0, 0)
```

## The value of a number

Sixteen characters of 0 and 1 can never be a number too large to hold,
so the value of a number is specified on its own, over longer runs of
every digit. `Digits` is what an int is made of, and each side of a
float is a `FloatDigits`.

```spec
term Digits:      text, 1..25 chars of "1234567890"
term FloatDigits: text, 1..45 chars of "1234567890"

term IntResult:   IntValue(integer) | IntOverflow
term FloatResult: FloatValue(f32) | FloatOverflow
```

An int's value is its digits read in base ten. A literal worth more than
9223372036854775807 does not fit and is a failure.

The digits are read from the left. Each step multiplies the value so far
by ten and adds the next digit. Shall's own ints stop at the same
number, so each step first asks whether its answer would fit, and does
the sum only if it would.

```spec
term Digit: text, 1..1 chars of "0123456789"
term SoFar: integer, 0..9223372036854775807

define digit_value(digit: Digit) -> integer
  = code(digit) - code("0")

-- The value so far times ten plus the next digit is more than the
-- largest integer exactly when the value so far is more than the largest
-- integer less the digit, divided by ten and rounded down.
define read_from(digits: Digits, place: Position, so_far: SoFar) -> IntResult
  = if place >= len(digits) then IntValue(so_far)
    else let next = digit_value(char_at(digits, place)) in
      if so_far > (9223372036854775807 - next) quot 10 then IntOverflow
      else read_from(digits, place + 1, so_far * 10 + next)

requirement int_value(digits: Digits) -> IntResult
  = read_from(digits, 0, 0)

requirement float_value(whole: FloatDigits, fraction: FloatDigits) -> FloatResult in python
```

A float's value is the f32 nearest to the number written, and when two
are equally near, the one whose last bit is zero. A literal that rounds
to something beyond the largest f32 is a failure. The Python below works
this out in exact fractions, so it does not lean on any library's
reading of decimal numbers.

```python
import struct
from fractions import Fraction


def nearest_f32(x):
    """The f32 nearest to a fraction that is not negative, or None if it is too large."""
    if x == 0:
        return 0.0
    exponent = x.numerator.bit_length() - x.denominator.bit_length()
    if Fraction(2) ** exponent > x:
        exponent -= 1
    # An f32 keeps 24 bits; below 2 ** -126 the spacing stops shrinking.
    spacing = Fraction(2) ** (max(exponent, -126) - 23)
    nearest = round(x / spacing) * spacing  # round() on a Fraction takes ties to even
    return None if nearest >= Fraction(2) ** 128 else float(nearest)


def float_value(whole, fraction):
    value = nearest_f32(Fraction(whole + "." + fraction))
    if value is None:
        return {"FloatOverflow": []}
    return {"FloatValue": [{"f32": "0x" + struct.pack(">f", value).hex()}]}
```

```spec
example int_value("0") = IntValue(0)
example int_value("007") = IntValue(7)
example int_value("9223372036854775807") = IntValue(9223372036854775807)
example int_value("9223372036854775808") = IntOverflow
example int_value("0000009223372036854775807") = IntValue(9223372036854775807)
example int_value("9223372036854775810") = IntOverflow
example int_value("0000009223372036854775808") = IntOverflow
example int_value("9999999999999999999999999") = IntOverflow

example float_value("1", "5") = FloatValue(1.5)
example float_value("0", "1") = FloatValue(0.1)
example float_value("16777217", "0") = FloatValue(16777216.0)
example float_value("340282356779733661637539395458142568448", "0") = FloatOverflow

property for all digits: Digits:
  len(digits) <= 18 implies int_value(digits) != IntOverflow

property for all whole: FloatDigits, fraction: FloatDigits:
  len(whole) <= 38 implies float_value(whole, fraction) != FloatOverflow
```

## Not checked

- The escape for a tab, since t is not in the set.
- Source containing characters outside the set above, including tabs,
  the symbols `*`, `/`, `%`, `[`, `]`, `:` and `|`, and letters outside
  ASCII.
- The parser and the evaluator. Those are later files.

## Open questions

- [x] Does the spec cover token values as well as boundaries? Yes.
- [x] How is a token written? As a term with one case per kind, each carrying its value and where it is.
- [x] How does a failure appear? As its own case of the answer, carrying the tokens read so far, the problem and the place.
- [x] What source is tried? 0 to 16 characters from the set above.
- [x] Is a number running into a name two tokens? No: a failure at the letter.
- [x] May other tokens touch? Yes.
- [x] Do two minus signs always start a comment? Yes.
- [x] Are the existing number, text, symbol and name rules intended? Yes, as written above.
- [x] Can the escape for a line break be tried? Yes: n is in the set.
- [x] Can numbers too large be tried? Yes: number values are their own requirements over longer runs of digits.
- [x] Is a float too large for f32 an error? Yes. It used to become infinity silently.
- [x] If a number is both too large and runs into a name, which failure is it? The name: that check comes first.
- [x] What are the requirements written in? `float_value` in Python, until Shall can describe itself. `tokens`, `int_value`, the terms, examples and properties are Shall.
- [x] How is the real tokenizer matched? Through a hidden command, run in the tests and the release.
