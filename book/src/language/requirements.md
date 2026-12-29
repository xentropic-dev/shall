# Requirements, definitions, properties and examples

## Requirements and definitions

A `requirement` is something implementations must do. A `define` is a
helper the spec uses to state its requirements; `shall hold` checks it,
but implementations are never asked for it.

Both are pure functions: parameters, each with a type, the type of the
answer, and one expression that gives it.

```spec
term Rows: natural, 0..1000

define sum_to(n: Rows) -> natural
  = if n == 0 then 0
    else n + sum_to(n - 1)

requirement triangle(rows: Rows) -> natural
  = sum_to(rows)
```

`triangle` is what an implementation must provide. How it gets there is
its own business: `sum_to` is only how the spec says what the answer is.

`shall hold` checks that every requirement and every definition gives an
answer for the inputs it tries. An input for which the spec has no
answer, such as one that divides by zero, is an error in the spec.

## Repetition

There are no loops. A requirement or definition may call itself, and
that is how repetition is written. Each distinct call is computed once
per question, so the plain recursive definition of Fibonacci runs in
linear time. A recursion that goes more than 10,000 calls deep, or a
question that takes more than 5,000,000 calls, is reported as an error
in the spec.

## Properties

A property is something that must be true of every input. It names its
inputs and their types after `for all`, and then gives a bool:

```spec
property for all rows: Rows:
  triangle(rows) * 2 == rows * (rows + 1)

term Later: natural, 1..1000

property for all rows: Later:
  triangle(rows) > triangle(rows - 1)
```

`shall hold` tries each property on generated inputs. When the inputs
are few enough to list, it tries them all, and says that the property is
proved. A property that fails is shown with the input that broke it:

```text
  ✗ Properties (line 26): fails for rows=1
```

`implies` is often what a property needs: `a implies b` is true unless
the first is true and the second is false.

## Examples

An example says what a requirement or a definition gives for one input,
or that it refuses the input:

```spec
example triangle(4) = 10
example sum_to(0) = 0
example triangle(1001) is rejected
```

`shall hold` checks each example against the spec, so an example that
is wrong is found before any implementation is written. Examples may
also be written as a table in the Markdown, which is described on
[What Markdown means](../markdown.md).

An example whose answer is a Real passes when the answer is within the
tolerance of its term. See [Tolerance](numbers/tolerance.md).
