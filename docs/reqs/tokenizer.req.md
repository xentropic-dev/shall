# Tokenizer

The tokenizer is the first thing Shall does with a spec block: it turns
the text into tokens. This file says what tokens a piece of source
gives, and the tokenizer in the tool is matched against it.

The three requirements here are written in Python, not in Shall. Shall
cannot yet describe all of itself, and a requirement run by Shall's own
evaluator could not catch a mistake that evaluator shares. Python shares
nothing with it. Only a build of Shall made for checking itself accepts
this; everyone else writes requirements in Shall. The terms, examples
and properties are ordinary Shall.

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
  | Name(text, int, int)
  | Int(int, int, int)
  | Float(f32, int, int)
  | Text(text, int, int)
  | Symbol(text, int, int)
```

Tokenizing either succeeds with a list of tokens, or fails with the
tokens read before the failure, a `Problem`, and the number of
characters before the place it happened.

```spec
term Problem: Unexpected | Unclosed | Escape | IntTooLarge | FloatTooLarge

term Lexed: Tokens(list of Token) | Failed(list of Token, Problem, int)

requirement tokens(source: Source) -> Lexed in python
```

```python
SYMBOLS = ["->", "==", "!=", "<=", ">=", "++", "..",
           "(", ")", "[", "]", ",", ":", "=", "<", ">", "+", "-", "*", "/", "%", "|"]


def starts_name(c):
    return c == "_" or "a" <= c <= "z" or "A" <= c <= "Z"


def is_digit(c):
    return "0" <= c <= "9"


def failed(found, problem, at):
    return {"Failed": [found, {problem: []}, at]}


def tokens(source):
    found, i, end = [], 0, len(source)
    while i < end:
        c = source[i]
        start = i
        if c in " \n":
            i += 1
        elif source.startswith("--", i):
            while i < end and source[i] != "\n":
                i += 1
        elif starts_name(c):
            while i < end and (starts_name(source[i]) or is_digit(source[i])):
                i += 1
            found.append({"Name": [source[start:i], start, i]})
        elif is_digit(c):
            while i < end and is_digit(source[i]):
                i += 1
            dot = i
            is_float = i + 1 < end and source[i] == "." and is_digit(source[i + 1])
            if is_float:
                i += 1
                while i < end and is_digit(source[i]):
                    i += 1
            if i < end and starts_name(source[i]):
                return failed(found, "Unexpected", i)
            if is_float:
                value = float_value(source[start:dot], source[dot + 1:i])
                if "FloatOverflow" in value:
                    return failed(found, "FloatTooLarge", start)
                found.append({"Float": [value["FloatValue"][0], start, i]})
            else:
                value = int_value(source[start:i])
                if "IntOverflow" in value:
                    return failed(found, "IntTooLarge", start)
                found.append({"Int": [value["IntValue"][0], start, i]})
        elif c == '"':
            text, i = "", i + 1
            while True:
                if i >= end or source[i] == "\n":
                    return failed(found, "Unclosed", start)
                if source[i] == '"':
                    break
                if source[i] == "\\":
                    escapes = {"n": "\n", "t": "\t", '"': '"', "\\": "\\"}
                    if source[i + 1:i + 2] not in escapes:
                        return failed(found, "Escape", i)
                    text, i = text + escapes[source[i + 1]], i + 2
                else:
                    text, i = text + source[i], i + 1
            i += 1
            found.append({"Text": [text, start, i]})
        else:
            symbol = next((s for s in SYMBOLS if source.startswith(s, i)), None)
            if symbol is None:
                return failed(found, "Unexpected", i)
            i += len(symbol)
            found.append({"Symbol": [symbol, start, i]})
    return {"Tokens": [found]}
```

### Spaces and comments

Spaces and line breaks separate tokens and produce none. Two minus signs
start a comment that runs to the end of the line and produces no token.
This holds wherever they appear, so `5--3` is the int 5 and nothing
more. Five minus negative three is written `5 - -3`.

```spec
example tokens("") = Tokens([])
example tokens(" \n ") = Tokens([])
example tokens("1--1") = Tokens([Int(1, 0, 1)])
example tokens("1 - -1") = Tokens([Int(1, 0, 1), Symbol("-", 2, 3), Symbol("-", 4, 5), Int(1, 5, 6)])
example tokens("a -- n\nn") = Tokens([Name("a", 0, 1), Name("n", 7, 8)])
```

### Names

A name starts with an ASCII letter or an underscore and continues with
ASCII letters, digits and underscores.

```spec
example tokens("an_1 _0") = Tokens([Name("an_1", 0, 4), Name("_0", 5, 7)])
```

### Numbers

An int is one or more digits. Leading zeros are allowed, so `007` is one
int worth 7.

A float is digits, a dot, and digits. Both sides are needed: `1.` and
`.5` are failures. A dot only belongs to a number when a digit follows
it, so `1..20` is an int, the range symbol and an int.

A number may not run straight into a name. `12abc` is a failure at the
letter, not an int followed by a name. Every other pair of tokens may
touch.

```spec
example tokens("001") = Tokens([Int(1, 0, 3)])
example tokens("1.10") = Tokens([Float(1.1, 0, 4)])
example tokens("1..10") = Tokens([Int(1, 0, 1), Symbol("..", 1, 3), Int(10, 3, 5)])
example tokens("1.") = Failed([Int(1, 0, 1)], Unexpected, 1)
example tokens(".1") = Failed([], Unexpected, 0)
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

The symbols are `->`, `==`, `!=`, `<=`, `>=`, `++`, `..`, `(`, `)`, `[`,
`]`, `,`, `:`, `=`, `<`, `>`, `+`, `-`, `*`, `/`, `%` and `|`. The
longest one that fits is taken, so `+++` is `++` then `+`, and `<==` is
`<=` then `=`. An exclamation mark or a dot on its own is a failure.

```spec
example tokens("+++") = Tokens([Symbol("++", 0, 2), Symbol("+", 2, 3)])
example tokens("<==") = Tokens([Symbol("<=", 0, 2), Symbol("=", 2, 3)])
example tokens("->>") = Tokens([Symbol("->", 0, 2), Symbol(">", 2, 3)])
example tokens("a ! n") = Failed([Name("a", 0, 1)], Unexpected, 2)
```

### Tokens come in order

Whatever the source, each token starts at or after the end of the one
before it, and is at least one character long.

```spec
term Position: int, 0..64

define token_start(token: Token) -> int
  = match token
      | Name(spelling, start, stop) -> start
      | Int(value, start, stop)     -> start
      | Float(value, start, stop)   -> start
      | Text(value, start, stop)    -> start
      | Symbol(spelling, start, stop) -> start

define token_end(token: Token) -> int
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

define in_order(found: list of Token, from: Position, after: int) -> bool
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

term IntResult:   IntValue(int) | IntOverflow
term FloatResult: FloatValue(f32) | FloatOverflow

requirement int_value(digits: Digits) -> IntResult in python
requirement float_value(whole: FloatDigits, fraction: FloatDigits) -> FloatResult in python
```

An int's value is its digits read in base ten. A literal worth more than
9223372036854775807 does not fit and is a failure.

A float's value is the f32 nearest to the number written, and when two
are equally near, the one whose last bit is zero. A literal that rounds
to something beyond the largest f32 is a failure. The Python below works
this out in exact fractions, so it does not lean on any library's
reading of decimal numbers.

```python
import struct
from fractions import Fraction


def int_value(digits):
    value = int(digits)
    return {"IntOverflow": []} if value > 9223372036854775807 else {"IntValue": [value]}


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
- [x] What are the requirements written in? Python, until Shall can describe itself. The terms, examples and properties are Shall.
- [x] How is the real tokenizer matched? Through a hidden command, run in the tests and the release.
