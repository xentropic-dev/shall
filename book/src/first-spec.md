# A first spec

This page writes a small spec, checks it, asks it a question and matches
an implementation against it.

## Write it

A cinema sells tickets by age. Save this as `ticket.req.md`:

````requirements
{{#include first-spec/ticket.req.md}}
````

It has four parts, and each is described in full later.

- The prose says what is wanted, for a person.
- The first `spec` block gives the input a name and a range with `term`,
  and says what the answer is with `requirement`. `Age` is an Integer
  from 0 to 120, both ends included.
- The second block states two properties: things that must be true of
  every input.
- The table under the heading `Examples: ticket_price` gives worked
  examples. `rejected` means the input must be refused, because 121 is
  not an `Age`.

The parts of the language used here are on
[Terms and types](language/terms.md) and
[Requirements, definitions, properties and examples](language/requirements.md).
What the table and the prose mean to `shall` is on
[What Markdown means](markdown.md).

## Check the spec

    $ shall hold ticket.req.md
    ticket.req.md: 1 term, 1 requirement, 0 definitions, 2 properties, 5 examples

    Examples
      ✓ 5 of 5 hold

    Properties
      ✓ Ticket prices (line 21): proved by checking all 121 possible inputs
      ✓ Ticket prices (line 24): proved by checking all 121 possible inputs

    Requirements and definitions
      ✓ ticket_price: gives an answer for all 121 possible inputs

    The spec holds.

There are only 121 ages, so `shall` tried every one and the properties
are proved. With more inputs than it can list it tries generated ones,
and says how many.

A spec that disagrees with itself does not hold. Change the 8 in the
table to 12 and the same command says:

    Examples
      ✗ line 35: ticket_price(age=65): the example says 12, the requirement gives 8
      ✓ 4 of 5 hold

## Ask it a question

The spec can be run, so it can answer:

    $ shall give ticket.req.md ticket_price 70
    8
    $ shall give ticket.req.md ticket_price 130
    rejected: age = 130 is outside Age (integer, 0..120)

## Match an implementation

An implementation is any command that reads one question per line and
writes one answer per line, as JSON. This one is Python, saved as
`ticket.py`:

```python
{{#include first-spec/ticket.py}}
```

`shall` starts the command, asks it every question and compares each
answer with the one the spec gives:

    $ shall match ticket.req.md -- python3 ticket.py
    ticket.req.md against `python3 ticket.py` (seed 446797)

      ✓ ticket_price  130 of 130 match (every valid input)

    The implementation matches the spec on every input tried.

The 130 are the 121 ages, the rows of the table, and a few numbers that
are not an `Age`, which the implementation must refuse.

Now break the implementation. Change `age < 16` to `age < 15` in
`ticket.py` and run it again:

    $ shall match ticket.req.md -- python3 ticket.py
    ticket.req.md against `python3 ticket.py` (seed 494772)

      ✗ ticket_price  129 of 130 match (every valid input)
          ticket_price(age=15)
            expected  6
            got       12

    The implementation does not match the spec. Repeat this run with --seed 494772.

Nobody wrote down that a fifteen-year-old pays 6. The table has no row
for it. `shall` worked the answer out from the requirement.

The seed is different on every run. The lines that pass between `shall`
and the command are described on
[Connecting an implementation](connecting.md).
