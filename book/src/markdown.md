# What Markdown means

A requirements file is ordinary Markdown, and most of it is prose that
only people read. Shall reads four things in it. This page is itself
such a file: it has a spec, a mention and a table of examples, and it
holds.

## Spec blocks

**`spec` blocks** are the program. Other code blocks are ignored.

```spec
term Force: integer, 0..100
term Mass:  integer, 1..50

requirement slam_distance(force: Force, mass: Mass) -> integer
  = force div mass
```

All the `spec` blocks of a file make one spec, and the order of what they
hold does not matter: a block may use a term that a later block states.
So each block can sit beside the prose it belongs to.

## Names in prose

**A name in backticks in prose**, such as `Force`, must be defined in
the spec. Rename a term and the prose fails until it is updated:

```text
slam.req.md:3 (Slam): the text mentions `Forse`, but the spec defines nothing by that name
```

Only a single name alone in backticks is looked up. A term, a case, a
field, a requirement, a definition, a parameter and a name given by
`let` or by a pattern may all be mentioned, and so may the words of the
language, its types and its built-in functions. Anything longer, such as
`force div mass` or `shall hold`, is not looked up.

## Tables of examples

**A table under a heading `Examples: name`** gives examples for that
requirement: one column per parameter plus `result`. A result of
`rejected` means the input must be refused. The columns are found by
their names, so they may come in any order.

### Examples: slam_distance

| force | mass | result   |
|------:|-----:|:---------|
| 100   | 5    | 20       |
| 7     | 2    | 3        |
| 0     | 50   | 0        |
| 100   | 0    | rejected |

A row the requirement disagrees with is a problem in the spec, and
`shall hold` says so:

```text
  ✗ line 25: slam_distance(force=2, mass=1): the example says 3, the requirement gives 2
```

`shall match` asks the implementation every row as well.

## Open questions

**An unchecked task item** is an open question:

```markdown
- [ ] Should a mass of zero be allowed?
```

`shall decide` lists them, and `shall hold` shows them without counting
them as problems. `shall match` refuses to run while any remain:

```text
slam.req.md: decide these open questions before matching an implementation:
  ? line 10: Should a mass of zero be allowed?
```

Decide the question, write the answer into the spec, and tick the item
or take it out.

## Where an error is

Errors name the section they are in, by its headings, for example

```text
leap_year.req.md:38 (Leap years › Days in a month): ...
```
