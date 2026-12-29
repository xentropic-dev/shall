# Shall checks itself

[`docs/reqs`](https://github.com/xentropic-dev/shall/tree/main/docs/reqs) holds requirements for Shall's own parts, and the tool is
matched against them like any implementation:

    tests/self_test.sh

| File | What it pins down |
|---|---|
| [`tokenizer.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/tokenizer.req.md) | The tokens a piece of source gives, and the value of each number. |
| [`expressions.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/expressions.req.md) | How an expression is written and read back, its type, and its value. This covers the parser's precedence rules, the type checker and the evaluator. |
| [`markdown.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/markdown.req.md) | What is read out of a page: spec and Python blocks, sections, examples tables, open questions and mentions. |
| [`specs.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/specs.req.md) | The answer a whole small spec gives to a question, through the real parser, checker and evaluator: when an argument is refused by its term, when the spec itself is refused, cases and `match`, one requirement calling another and itself, the longest chain of calls, and that each call is worked out once. |
| [`slices.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/slices.req.md) | What `slice` gives for a text and for a list, when it is an error, and which uses of it the checker accepts. |
| [`patterns.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/patterns.req.md) | What a pattern may be, when a `match` is refused, which branch is taken and what its names mean, and the same for a `let` that takes a case apart. |
| [`preconditions.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/preconditions.req.md) | When a call of a definition with a `where` is an error, and where the checker accepts a condition. |
| [`fields.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/fields.req.md) | What `.` and `with` give for cases with named fields, how they sit among operators, and which uses the checker accepts. |
| [`bits.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/bits.req.md) | What `f32_from_bits` and `bits` give for an f32, what each bit means, when making an f32 from bits is an error, and which uses the checker accepts. |
| [`whole_numbers.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/whole_numbers.req.md) | What arithmetic, comparison and conversion of Integers of any size give, worked out on paper one digit at a time, and which uses the checker accepts. |
| [`doubles.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/doubles.req.md) | What f64 arithmetic, the comparisons, and the conversions to and from an f32 and an Integer give, bit for bit, worked out in Integers, and which uses of an f64 the checker accepts. |
| [`numbers.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/numbers.req.md) | The number model: which type a written number takes on, where two types meet, what arithmetic, the division words, the rounding words and the comparisons give in every type, what moving between types does, and which values a type lets in. |
| [`conversions.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/conversions.req.md) | What `text`, `integer`, `real`, `f32` and `f64` give for a number and for a text, and the bits of an f32 and an f64 both ways. |
| [`tolerance.req.md`](https://github.com/xentropic-dev/shall/blob/main/docs/reqs/tolerance.req.md) | What `within ... of` gives, when an answer matches the right one under each kind of term, and when an example passes. |

The input generator is random, so it has no one right answer to match.
The same script runs tests of what it promises: a generated value
satisfies its term, and one made to break a term breaks it.

## What is not covered

Not yet covered: what the checker's and parser's error messages say,
properties, the JSON an implementation is sent, the commands and the
language server. How `shall hold` treats a `where` is
a matter of the commands, so it is covered by tests in `src` and not by
a requirement.

Source text and Markdown that happen to be valid are too rare to hit by
chance, so those files generate trees and lists of lines, and a
requirement in each says what text a tree or a line stands for.

## The limit of checking itself

Every one of those requirements is written in Shall. That has a limit
worth knowing. A requirement run by Shall's evaluator cannot catch a
mistake that evaluator shares. So the files at the bottom, `doubles.req.md`
and `whole_numbers.req.md`, work arithmetic out digit by digit and bit by
bit from little more than adding and comparing small numbers, and the files
above them say which arithmetic is done and when it is an error.

## Requirements once written in Python

Some of them were first written in Python:

```shall
requirement tokens(source: Source) -> Lexed in python
```

The body was the Python function of that name in a `python` block of the
same file. No file uses this any more. It was never a feature of the
language: only a build made with `cargo build --features bootstrap` accepts
it, and released builds do not.

## This site

Most pages of this site that show the language are specs too: their
examples are in `spec` blocks, and `shall hold` reads the page as it
reads any requirements file.

    tests/book_test.sh

runs `shall hold` on every one of them, and on each example the site
shows. A page whose examples have stopped being true of the tool fails
the checks that every push runs.
