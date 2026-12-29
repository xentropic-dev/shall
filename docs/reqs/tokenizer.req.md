# Tokenizer

The tokenizer is the first thing Shall does with a spec block: it turns
the text into tokens. This file says what tokens a piece of source
gives and which number the digits of one are, and the tokenizer in the
tool is matched against it.

All of it is ordinary Shall. The value of a number is worked out from
its digits by arithmetic on Integers, so nothing here leans on the
tool's own reading of a number.

## What is tokenized

Source is drawn from a small set of characters chosen because they
collide in interesting ways: the digits 0 and 1, a space, a line break,
the letters a and n, an underscore, the punctuation
`. - + = < > ! ( ) ,`, a double quote and a backslash.

```spec
term Source: text, 0..16 chars of "0 \nan_1.-+=<>!(),\"\\"
```

A `Source` holding any other character is outside this spec. The letter
n is there so that the escape for a line break gets tried. The 0 is
listed first, which makes it the commonest character in the source that
is made up, so that numbers and the points in them are met often.

## Tokens

A token is one of five kinds, each carrying its value: a name with its
spelling, an Integer with its value, a Real with its digits as they were
written, a text with its contents after escapes are resolved, and a
symbol with its spelling. Keywords are names, and so are the names of
types; the tokenizer does not tell them apart.

A number written without a point is an Integer, of any length. A number
written with a point is a Real, and its token keeps the digits. The
tokenizer does not round it, because which number the digits become
depends on what they meet later: an f32 and an f64 each take the
nearest number of their own, in one rounding from the digits.

Every token also carries where it is: the number of characters before
its first character, and the number before the character after its
last. Lines and columns can be worked out from these.

```spec
term Token:
  | Name(text, integer, integer)
  | Integer(natural, integer, integer)
  | Real(text, integer, integer)
  | Text(text, integer, integer)
  | Symbol(text, integer, integer)
```

Tokenizing either succeeds with a list of tokens, or fails with the
tokens read before the failure, a `Problem`, and the number of
characters before the place it happened.

```spec
term Problem: Unexpected | Unclosed | Escape | RealTooLarge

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
This holds wherever they appear, so `5--3` is the Integer 5 and nothing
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
example tokens("1--1") = Tokens([Integer(1, 0, 1)])
example tokens("1 - -1") = Tokens([Integer(1, 0, 1), Symbol("-", 2, 3), Symbol("-", 4, 5), Integer(1, 5, 6)])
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

An Integer is one or more digits. Leading zeros are allowed, so `007` is
one Integer, and it is 7. However many digits there are, it is the
Integer they spell: `integer_value`, further down, says which.

A Real is digits, a point, and digits. Both sides are needed. A point
only belongs to a number when a digit follows it, and never starts one.
So `1.` is an Integer and the dot symbol, `.5` is the dot symbol and an
Integer, `1..20` is an Integer, the range symbol and an Integer, and
`1.a` is an Integer, the dot symbol and a name. After a Real a point is
a symbol again: `1.0.1` is a Real, a dot and an Integer.

The token of a Real carries its digits exactly as written, with the
point, every zero in front and every zero at the end: `01.10` stays
`01.10`.

A number may not run straight into a name. `12abc` is a failure at the
letter, not an Integer followed by a name. Every other pair of tokens
may touch.

A Real has to be one a spec can hold. `real_value`, further down, says
which f64 is nearest to the digits. When that would be past the largest
f64 there is, the number is a failure placed at its first digit. Running
into a name is looked for first. A Real is never too small: one nearer
to zero than to any other f64 is zero. An Integer is never too large.

```spec
define digits_end(source: Source, at: Position) -> integer
  = if digit_at(source, at) then digits_end(source, at + 1) else at

define numeral(source: Source, at: Position) -> Step
  where digit_at(source, at)
  = let point = digits_end(source, at) in
    let is_real = point < len(source)
                  and char_at(source, point) == "."
                  and digit_at(source, point + 1) in
    let end = if is_real then digits_end(source, point + 1) else point in
    if name_start_at(source, end) then Stuck(Unexpected, end)
    else if is_real then
      let RealValue(_) = real_value(Spelled(slice(source, at, point), slice(source, point + 1, end)))
        else Stuck(RealTooLarge, at) in
      Took(Real(slice(source, at, end), at, end))
    else Took(Integer(integer_value(slice(source, at, end)), at, end))
```

```spec
example tokens("001") = Tokens([Integer(1, 0, 3)])
example tokens("1111111111111111") = Tokens([Integer(1111111111111111, 0, 16)])
example tokens("1.10") = Tokens([Real("1.10", 0, 4)])
example tokens("01.10") = Tokens([Real("01.10", 0, 5)])
example tokens("0.0000000000001") = Tokens([Real("0.0000000000001", 0, 15)])
example tokens("1..10") = Tokens([Integer(1, 0, 1), Symbol("..", 1, 3), Integer(10, 3, 5)])
example tokens("1.") = Tokens([Integer(1, 0, 1), Symbol(".", 1, 2)])
example tokens(".1") = Tokens([Symbol(".", 0, 1), Integer(1, 1, 2)])
example tokens("1.a") = Tokens([Integer(1, 0, 1), Symbol(".", 1, 2), Name("a", 2, 3)])
example tokens("1.0.1") = Tokens([Real("1.0", 0, 3), Symbol(".", 3, 4), Integer(1, 4, 5)])
example tokens("10a") = Failed([], Unexpected, 2)
example tokens("1.0_") = Failed([], Unexpected, 3)
example tokens("a(1)n") = Tokens([Name("a", 0, 1), Symbol("(", 1, 2), Integer(1, 2, 3), Symbol(")", 3, 4), Name("n", 4, 5)])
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
example tokens("1 \"a") = Failed([Integer(1, 0, 1)], Unclosed, 2)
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
      | Integer(value, start, stop) -> start
      | Real(digits, start, stop)   -> start
      | Text(value, start, stop)    -> start
      | Symbol(spelling, start, stop) -> start

define token_end(token: Token) -> integer
  = match token
      | Name(spelling, start, stop) -> stop
      | Integer(value, start, stop) -> stop
      | Real(digits, start, stop)   -> stop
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

Sixteen characters of 0 and 1 make few numbers, so the value of a number
is specified on its own, over longer runs of every digit.

### An Integer

The digits of an Integer are read in base ten. One digit is worth
itself. A longer run is cut in two: it is worth its left part times ten
for every digit of its right part, plus its right part. An Integer is of
any size, so no run of digits is too long, and zeros in front change
nothing.

`Digits` is what a number is written with. A `Run` is any run of digits,
as long as anything below needs. `raised` is a number to a power, worked
out by squaring the number to half the power.

```spec
term Digits: text, 1..320 chars of "0123456789"
term Run:    text, 0..1400 chars of "0123456789"
term Digit:  text, 1..1 chars of "0123456789"

term Base:  integer, 2..10
term Power: integer, 0..2200

define raised(base: Base, power: Power) -> natural
  = if power == 0 then 1
    else let half = raised(base, power div 2) in
      if power mod 2 == 0 then half * half else half * half * base

define digit_value(digit: Digit) -> natural
  = code(digit) - code("0")

define digits_value(digits: Run) -> natural
  = if len(digits) == 0 then 0
    else if len(digits) == 1 then digit_value(digits)
    else let cut = len(digits) div 2 in
      digits_value(slice(digits, 0, cut)) * raised(10, len(digits) - cut)
      + digits_value(slice(digits, cut, len(digits)))

requirement integer_value(digits: Digits) -> natural
  = digits_value(digits)
```

```spec
example integer_value("0") = 0
example integer_value("007") = 7
example integer_value("9223372036854775807") = 9223372036854775807
example integer_value("9223372036854775808") = 9223372036854775808
example integer_value("0000009223372036854775808") = 9223372036854775808
example integer_value("18446744073709551616") = 18446744073709551616
example integer_value("340282366920938463463374607431768211456") = 340282366920938463463374607431768211456
example integer_value("100000000000000000000000000000000000000000000000000") = 100000000000000000000000000000000000000000000000000
```

A zero in front changes nothing, and the language's own reading of a
text gives the same Integer.

```spec
property for all digits: Digits:
  len(digits) < 320 implies integer_value("0" ++ digits) == integer_value(digits)

property for all digits: Digits:
  integer_value(digits) == integer(digits)
```

### A Real, as written

A number with a point can be many digits long on either side, and the
ones that matter most are rare: a number exactly halfway between two
neighbours, the largest there is, the smallest. So a number to read is
given as a `Written`, and `spelling` says which digits it stands for.

`Spelled` is a number given by its digits, before the point and after.

`Beside64` is a count times two to the power of a scale, written out in
full, however many digits that takes, or a hair to one side of it. With
a count of 54 bits that is odd, it is exactly halfway between two
neighbouring f64s. With a scale of -1075 it is among the smallest
numbers an f64 can be, or halfway between two of them, and with a count
of 1, halfway between the smallest and zero. With every bit of the
count set and a scale of 970, it is halfway between the largest f64 and
the power of two past it. `Beside32` is the same for an f32, whose
counts are of 25 bits.

```spec
term Count:      integer, 0..18014398509481983
term Scale:      integer, -1075..970
term ShortCount: integer, 0..33554431
term ShortScale: integer, -150..103

term Side: Under | Exactly | Over

term Written:
  | Spelled(whole: Digits, fraction: Digits)
  | Beside64(count: Count, scale: Scale, side: Side)
  | Beside32(count: ShortCount, scale: ShortScale, side: Side)
```

A count times a power of two is always a number that ends after some
digits. Below one, a half is five tenths, so a count halved k times is
the count times five to the power k, with the point k digits from the
right. One more digit is then written after it: a 0 for `Exactly`. For
`Over` that last digit is 1, and for `Under` the whole run of digits is
one less, which makes its last digit 9. Nothing is under zero.

```spec
define zeros(count: Power) -> text
  = if count == 0 then ""
    else let half = zeros(count div 2) in
      if count mod 2 == 0 then half ++ half else half ++ half ++ "0"

term Parts: Split(whole: text, fraction: text)

-- The digits of n, with the point so many places from their right end,
-- and zeros in front so that a digit comes before the point.
define placed(n: natural, places: Power) -> Parts
  = let digits = zeros(max(places + 1 - len(text(n)), 0)) ++ text(n) in
    let point = len(digits) - places in
    Split(slice(digits, 0, point), slice(digits, point, len(digits)))

define nudge(side: Side) -> integer
  = match side
      | Under   -> -1
      | Exactly -> 0
      | Over    -> 1

define beside(count: Count, scale: Scale, side: Side) -> Parts
  = let places = max(-scale, 0) in
    let exact = if scale >= 0 then count * raised(2, scale) else count * raised(5, places) in
    placed(max(exact * 10 + nudge(side), 0), places + 1)

define parts(written: Written) -> Parts
  = match written
      | Spelled(whole, fraction)      -> Split(whole, fraction)
      | Beside64(count, scale, side)  -> beside(count, scale, side)
      | Beside32(count, scale, side)  -> beside(count, scale, side)

requirement spelling(written: Written) -> text
  = parts(written).whole ++ "." ++ parts(written).fraction
```

```spec
example spelling(Spelled("01", "50")) = "01.50"
example spelling(Beside64(3, -1, Exactly)) = "1.50"
example spelling(Beside64(3, -1, Over)) = "1.51"
example spelling(Beside64(3, -1, Under)) = "1.49"
example spelling(Beside64(5, 2, Exactly)) = "20.0"
example spelling(Beside64(5, 2, Under)) = "19.9"
example spelling(Beside64(1, -4, Exactly)) = "0.06250"
example spelling(Beside64(0, -4, Under)) = "0.00000"
example spelling(Beside64(0, -4, Over)) = "0.00001"
example spelling(Beside64(9007199254740993, 0, Exactly)) = "9007199254740993.0"
example spelling(Beside32(16777217, -24, Over)) = "1.0000000596046447753906251"
example spelling(Beside32(33554431, 103, Exactly)) = "340282356779733661637539395458142568448.0"
```

### The nearest number

A written Real is the f64 nearest to its digits. Nothing comes between:
the digits are rounded once, and when two f64s are equally near, the one
whose last bit is zero is taken. The same digits meeting an f32 are the
f32 nearest to them, again in one rounding from the digits, which is not
always the f32 nearest to that f64.

An f64 that is not below zero is a whole number of steps. Its bits are
an exponent from 0 to 2046 and, under it, 52 bits of fraction. At an
exponent of 1 or more a step is two to the power of the exponent less
1075, and the number is 2^52 steps and its fraction more. At exponent 0
a step is what it is at exponent 1, and the number is its fraction in
steps: these are zero and the numbers too small for exponent 1. An
exponent of 2047 is no number. An f32 is the same with 23 bits of
fraction, 150 for 1075 and 255 for 2047.

```spec
term Sized: F32 | F64

define fraction_bits(sized: Sized) -> integer
  = match sized
      | F32 -> 23
      | F64 -> 52

define step_power(sized: Sized) -> integer
  = match sized
      | F32 -> 150
      | F64 -> 1075

define no_number(sized: Sized) -> integer
  = match sized
      | F32 -> 255
      | F64 -> 2047
```

The digits are an Integer n over ten to the power of the places after
the point. How many steps that is at some exponent is another Integer
over another, and is kept as the two, so that nothing is rounded before
its time.

```spec
term Exponent: integer, 1..2046

term Ratio: Divided(top: natural, bottom: natural)

define steps(sized: Sized, n: natural, places: Power, exponent: Exponent) -> Ratio
  = let up = step_power(sized) - exponent in
    if up >= 0 then Divided(n * raised(2, up), raised(10, places))
    else Divided(n, raised(10, places) * raised(2, -up))
```

The exponent of the nearest number is the highest at which the digits
are at least 2^52 steps, or 1 when they are that many at none. A higher
exponent has longer steps, so fewer of them, and the highest is found by
halving the exponents it could be.

```spec
define reaches(sized: Sized, n: natural, places: Power, exponent: Exponent) -> bool
  = let count = steps(sized, n, places, exponent) in
    count.top >= count.bottom * raised(2, fraction_bits(sized))

define highest(sized: Sized, n: natural, places: Power, low: Exponent, high: Exponent) -> Exponent
  = if low >= high then low
    else let middle = (low + high + 1) div 2 in
      if reaches(sized, n, places, middle) then highest(sized, n, places, middle, high)
      else highest(sized, n, places, low, middle - 1)
```

The steps at that exponent are rounded to the nearest whole count. A
count exactly halfway goes to the even one, which is the number whose
last bit is zero.

```spec
define nearest_count(count: Ratio) -> natural
  where count.bottom > 0
  = let below = count.top div count.bottom in
    let twice = 2 * (count.top mod count.bottom) in
    if twice > count.bottom or (twice == count.bottom and below mod 2 == 1) then below + 1
    else below
```

The bits are the exponent less one, times 2^52, plus the count. A count
of 2^52 or more carries the missing one into the exponent. A smaller
count is only found at exponent 1 and leaves exponent 0, as it should.
A count rounded up to 2^53 is the first number of the next exponent, and
the same sum gives its bits. Bits that reach the exponent that is no
number mean the nearest would be past the largest there is.

`nearest` takes the digits of both sides as one run, and the number of
them that come after the point.

```spec
term Nearest: Pattern(natural) | Beyond

define nearest(sized: Sized, digits: Run, places: Power) -> Nearest
  = let n = digits_value(digits) in
    let exponent = highest(sized, n, places, 1, no_number(sized) - 1) in
    let unit = raised(2, fraction_bits(sized)) in
    let pattern = (exponent - 1) * unit + nearest_count(steps(sized, n, places, exponent)) in
    if pattern >= no_number(sized) * unit then Beyond else Pattern(pattern)
```

`real_value` is the Real a written number is, and `NoReal` is the
failure of the tokenizer. `f32_value` is what the same digits are when
they meet an f32. Each answer is made from its bits, so no reading of
digits but the one above has a part in it.

```spec
term RealResult: RealValue(f64) | NoReal
term F32Result:  F32Value(f32) | NoF32

requirement real_value(written: Written) -> RealResult
  = let split = parts(written) in
    match nearest(F64, split.whole ++ split.fraction, len(split.fraction))
      | Pattern(pattern) -> RealValue(f64_from_bits(pattern))
      | Beyond           -> NoReal

requirement f32_value(written: Written) -> F32Result
  = let split = parts(written) in
    match nearest(F32, split.whole ++ split.fraction, len(split.fraction))
      | Pattern(pattern) -> F32Value(f32_from_bits(pattern))
      | Beyond           -> NoF32
```

Numbers an f64 holds exactly are themselves, and zeros at either end
change nothing.

```spec
example real_value(Spelled("1", "5")) = RealValue(1.5)
example real_value(Spelled("0", "0")) = RealValue(f64_from_bits(0))
example real_value(Spelled("001", "500")) = RealValue(1.5)
example real_value(Spelled("1", "5")) = RealValue(f64_from_bits(4609434218613702656))
example real_value(Spelled("0", "1")) = RealValue(f64_from_bits(4591870180066957722))
example real_value(Spelled("0", "3")) = RealValue(f64_from_bits(4599075939470750515))
example real_value(Spelled("123456789012345678901234567890", "5")) = RealValue(f64_from_bits(5042042089369253694))
example real_value(Spelled("0", "000000000000000000000000000000000000000000001")) = RealValue(f64_from_bits(3933566627244108473))
```

9007199254740993 is halfway between two f64s, and so is
9007199254740995. Each goes to the neighbour whose last bit is zero: the
first down and the second up. Any digit after the point that is not zero
puts the first above halfway.

```spec
example real_value(Spelled("9007199254740993", "0")) = RealValue(f64_from_bits(4845873199050653696))
example real_value(Spelled("9007199254740995", "0")) = RealValue(f64_from_bits(4845873199050653698))
example real_value(Spelled("9007199254740993", "00000001")) = RealValue(f64_from_bits(4845873199050653697))
example real_value(Beside64(9007199254740993, 0, Under)) = RealValue(f64_from_bits(4845873199050653696))
example real_value(Beside64(9007199254740993, 0, Exactly)) = RealValue(f64_from_bits(4845873199050653696))
example real_value(Beside64(9007199254740993, 0, Over)) = RealValue(f64_from_bits(4845873199050653697))
```

The largest f64 has the bits 9218868437227405311. Halfway from it to the
power of two past it, the neighbour whose last bit is zero is that power
of two, which is no f64: the number is too large. A hair under halfway
it is still the largest.

```spec
example real_value(Beside64(18014398509481982, 970, Exactly)) = RealValue(f64_from_bits(9218868437227405311))
example real_value(Beside64(18014398509481982, 970, Over)) = RealValue(f64_from_bits(9218868437227405311))
example real_value(Beside64(18014398509481983, 970, Under)) = RealValue(f64_from_bits(9218868437227405311))
example real_value(Beside64(18014398509481983, 970, Exactly)) = NoReal
example real_value(Beside64(18014398509481983, 970, Over)) = NoReal
example real_value(Beside64(18014398509481981, 970, Exactly)) = RealValue(f64_from_bits(9218868437227405310))
example real_value(Beside64(18014398509481981, 970, Over)) = RealValue(f64_from_bits(9218868437227405311))
```

The smallest f64 above zero has the bits 1. Halfway from zero to it is
zero, and a hair over is the smallest. No number is too small.

```spec
example real_value(Beside64(1, -1074, Exactly)) = RealValue(f64_from_bits(1))
example real_value(Beside64(1, -1075, Under)) = RealValue(f64_from_bits(0))
example real_value(Beside64(1, -1075, Exactly)) = RealValue(f64_from_bits(0))
example real_value(Beside64(1, -1075, Over)) = RealValue(f64_from_bits(1))
example real_value(Beside64(3, -1075, Under)) = RealValue(f64_from_bits(1))
example real_value(Beside64(3, -1075, Exactly)) = RealValue(f64_from_bits(2))
```

The same for an f32. 16777217 is halfway between two f32s. The largest
f32 has the bits 2139095039. The number halfway past it is too large
for an f32, and is an ordinary f64.

```spec
example f32_value(Spelled("1", "5")) = F32Value(1.5)
example f32_value(Spelled("0", "1")) = F32Value(f32_from_bits(1036831949))
example f32_value(Spelled("16777217", "0")) = F32Value(f32_from_bits(1266679808))
example f32_value(Spelled("16777219", "0")) = F32Value(f32_from_bits(1266679810))
example f32_value(Beside32(33554431, 103, Under)) = F32Value(f32_from_bits(2139095039))
example f32_value(Beside32(33554431, 103, Exactly)) = NoF32
example f32_value(Spelled("340282356779733661637539395458142568448", "0")) = NoF32
example real_value(Spelled("340282356779733661637539395458142568448", "0")) = RealValue(f64_from_bits(5183643170835005440))
example f32_value(Beside32(33554430, 103, Over)) = F32Value(f32_from_bits(2139095039))
example f32_value(Beside32(1, -149, Exactly)) = F32Value(f32_from_bits(1))
example f32_value(Beside32(1, -150, Exactly)) = F32Value(f32_from_bits(0))
example f32_value(Beside32(1, -150, Over)) = F32Value(f32_from_bits(1))
example f32_value(Beside32(3, -150, Exactly)) = F32Value(f32_from_bits(2))
example f32_value(Beside64(18014398509481983, 970, Under)) = NoF32
```

1.0000000596046447753906251 is a hair above halfway between 1 and the
next f32. As an f32 it is that next one. The f64 nearest to it is
exactly the halfway point, and the f32 nearest to that is 1: rounding
twice gives a different answer, and is not what a written number does.

```spec
example f32_value(Beside32(16777217, -24, Over)) = F32Value(f32_from_bits(1065353217))
example f32_value(Beside32(16777217, -24, Exactly)) = F32Value(f32_from_bits(1065353216))
example real_value(Beside32(16777217, -24, Over)) = RealValue(f64_from_bits(4607182419068452864))
```

### What always holds

A larger number is never read as a smaller one. `rank` puts the answers
in order: the bits of a number, and past them all, the failure.

```spec
define rank(result: RealResult) -> natural
  = match result
      | RealValue(x) -> bits(x)
      | NoReal       -> 9218868437227405312

define short_rank(result: F32Result) -> natural
  = match result
      | F32Value(x) -> bits(x)
      | NoF32       -> 2139095040

property for all count: Count, scale: Scale:
  rank(real_value(Beside64(count, scale, Under))) <= rank(real_value(Beside64(count, scale, Exactly)))
  and rank(real_value(Beside64(count, scale, Exactly))) <= rank(real_value(Beside64(count, scale, Over)))

property for all count: ShortCount, scale: ShortScale:
  short_rank(f32_value(Beside32(count, scale, Under))) <= short_rank(f32_value(Beside32(count, scale, Exactly)))
  and short_rank(f32_value(Beside32(count, scale, Exactly))) <= short_rank(f32_value(Beside32(count, scale, Over)))
```

A zero in front of the digits or after them changes nothing.

```spec
property for all whole: Digits, fraction: Digits:
  len(whole) < 320 and len(fraction) < 320
  implies real_value(Spelled("0" ++ whole, fraction ++ "0")) == real_value(Spelled(whole, fraction))
```

The language reads a number out of a text with `f64(t)` and `f32(t)`,
and it is an error in a spec when there is none to give. Where there is
one, it is the same number.

```spec
property for all written: Written:
  real_value(written) == NoReal
  or bits(f64(spelling(written))) == rank(real_value(written))

property for all written: Written:
  f32_value(written) == NoF32
  or bits(f32(spelling(written))) == short_rank(f32_value(written))
```

## Not checked

- The escape for a tab, since t is not in the set.
- Source containing characters outside the set above, including tabs,
  the symbols `*`, `/`, `%`, `[`, `]`, `:` and `|`, and letters outside
  ASCII.
- A number of more than 320 digits on one side of its point, unless it
  is one that `Beside64` or `Beside32` spells.
- A number below zero. A minus sign is a symbol, and what it does to the
  number after it is the parser's business.
- What a written number becomes beside a value of each type. That is in
  the numbers file.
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
- [x] Can an Integer be too large? No. It is the Integer its digits spell, of any length.
- [x] What does the token of a Real carry? Its digits as written. It is not rounded until it meets a type.
- [x] Which Real is a written number? The f64 nearest to its digits, in one rounding, a tie going to the one whose last bit is zero.
- [x] Is a Real too large an error? Yes, when the f64 nearest to it would be past the largest. It is never too small.
- [x] Is the f32 a written number becomes said here? Yes, by `f32_value`: the f32 nearest to the digits, not to the f64.
- [x] Can numbers too large, too small and exactly halfway be tried? Yes: `Written` spells them out, and number values are their own requirements.
- [x] If a number is both too large and runs into a name, which failure is it? The name: that check comes first.
- [x] What are the requirements written in? Shall, all of them.
- [x] How is the real tokenizer matched? Through a hidden command, run in the tests and the release.
