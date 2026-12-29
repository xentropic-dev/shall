# Reader

A fixture for the tests: named fields, conditions, patterns and slices.

## Lines

A `Reader` works through a list of words, keeping its place in `line`.
`advance` moves it on by one line, and is only asked while there is a
line left.

```spec
term Word:  text, 0..4 chars of "ab"
term Words: list of Word, 0..3 items
term Place: integer, 0..3

term Reader: Reading(words: Words, line: Place, done: bool)

define advance(r: Reader) -> Reader
  where r.line < 3
  = r with line = r.line + 1

requirement finish(r: Reader) -> Reader
  = r with done = true, line = len(r.words)

example finish(Reading(["a", "b"], 0, false)) = Reading(["a", "b"], 2, true)
example advance(Reading([], 1, false)) = Reading([], 2, false)

property for all r: Reader:
  r.line < 3 implies advance(r).line == r.line + 1
```

## Steps

A `Step` says what to do with a reader. `Skip` of nothing and `Stay` do
nothing at all. `_` stands for a value that is not looked at.

```spec
term Count: integer, -1..2
term Step: Stay | Skip(Count) | Both(Step, Step)

requirement idle(step: Step) -> bool
  = match step
      | Stay | Skip(0)      -> true
      | Skip(-1)            -> false
      | Both(Stay, inner)   -> idle(inner)
      | Both(Skip(_), Stay) -> false
      | else                -> false

requirement skipped(step: Step) -> integer
  = let Skip(n) = step else 0 in n

example idle(Both(Stay, Skip(0))) = true
example skipped(Skip(2)) = 2
example skipped(Stay) = 0
```

## Initials

`initial` is the first letter of a word, or nothing for an empty word.

```spec
requirement initial(word: Word) -> text
  = slice(word, 0, min(1, len(word)))

example initial("ba") = "b"
example initial("") = ""

property for all word: Word:
  initial(word) ++ slice(word, len(initial(word)), len(word)) == word
```
