# Conditions

Some definitions only mean something for some inputs. A `define` may say
so with `where` and a condition, between its result type and its `=`:

```spec
define digit_at(digits: text, place: natural) -> integer
  where 0 <= place and place < len(digits)
  = code(char_at(digits, place)) - code("0")

example digit_at("2024", 3) = 4
```

The condition is a bool. It may use the parameters and call other
requirements and definitions, and there is one of them; join two with
`and`. Every call works the condition out first, with the arguments of
that call. If it is false, or cannot be worked out, the call is an error
in the spec, whatever the body would have given.

So a definition that calls `digit_at` must keep its condition:

```spec
define last_digit(digits: text) -> integer
  where len(digits) >= 1
  = digit_at(digits, len(digits) - 1)

example last_digit("2024") = 4
```

## What `shall hold` does with a condition

`shall hold` tries a definition only on inputs that keep its condition,
and its count is of those:

```text
  ✓ digit_at: gives an answer for 10,000 generated inputs that meet its condition
```

An input for which the condition itself cannot be worked out is
reported. So is a condition that none of the inputs tried could keep,
since then nothing was checked.

## Only a definition may have one

Only a `define` may have a condition. What a requirement refuses is for
its terms to say, because implementations must refuse the same inputs.
