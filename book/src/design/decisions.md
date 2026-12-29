# Decisions

The larger choices in the design of the language, each with what else
was considered and what follows from it. They are kept in
[`docs/adr`](https://github.com/xentropic-dev/shall/tree/main/docs/adr)
and shown here as they are.

| Decision | In short |
|---|---|
| [Plain types from mathematics, sized types when precision matters](adr-0001.md) | The everyday types are `number`, `integer`, `natural` and `real`. Size and precision are stated only where a requirement needs them. |
| [A plain real matches within a stated tolerance, a sized type exactly](adr-0002.md) | A tolerance is stated on the term, and there is no default. |
| [Division gives the true quotient, and an exact one is an integer](adr-0003.md) | `6 / 2` is 3 and `7 / 2` is 3.5. Division that rounds is written out. |
