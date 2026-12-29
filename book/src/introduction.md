# Shall

Executable requirements in Markdown. You write what the software shall do
once, as a document people can read, and `shall` checks any implementation
against it, in any language.

This is a prototype.

## The idea

A requirements file is ordinary Markdown. Fenced blocks tagged `spec` hold
the requirements as small pure functions; everything else is prose. This is
a whole file, `examples/fibonacci.req.md`:

````requirements
{{#include ../../examples/fibonacci.req.md}}
````

Because a requirement can be run, `shall` computes the right answer for
any input itself. To check an implementation it invents inputs, computes
each expected answer from the spec, asks the implementation the same
question and compares. Nobody writes expected values by hand. The table at
the end of the file is there for the reader, and `shall` checks that the
spec agrees with it.

The spec is written to be obviously right, not fast. The implementation
can be as clever as it likes, in any language, as long as the answers
agree.

## Where to go next

- [Install](install.md) the tool.
- Write [a first spec](first-spec.md) and match an implementation against
  it.
- Read [the language](language/index.md), or start from one of the
  [examples](examples/index.md).

Every spec on this site is checked by `shall hold` whenever the site
changes, so the examples here hold. [Shall checks itself](self-check.md)
says how.
