# Commands

| Command | What it does |
|---|---|
| `shall hold FILE` | Checks the spec itself: types, examples, properties, and that every requirement gives an answer. |
| `shall match FILE -- COMMAND...` | Checks an implementation against the spec. |
| `shall give FILE REQUIREMENT ARG...` | Computes one answer from the spec. |
| `shall decide FILE` | Lists the open questions. |
| `shall lsp` | Runs as a language server on standard input and output. |

`shall --version` prints the version and `shall --help` lists the
commands.

## Options

`hold` and `match` take `--cases N` (generated inputs per requirement)
and `--seed N` (repeat an earlier run exactly). `match` also takes
`--only NAME`, to match a single requirement.

By default each check tries up to 10,000 generated inputs and stops early
after a few seconds if the spec is slow to run; with `--cases N` it runs
exactly N however long that takes.

Without `--seed` every run uses fresh inputs, so an implementation cannot
pass by special-casing what it saw last time. A run of `match` prints its
seed, and a run that fails says how to repeat it.

## What each one is for

- `hold` is for the author of a spec. It needs no implementation. See
  [A first spec](first-spec.md).
- `match` is for the author of an implementation. What the command is
  sent and what it must answer is on
  [Connecting an implementation](connecting.md). It refuses to run while
  the spec has an open question.
- `give` works out one answer, or says that the input is rejected and
  why.
- `decide` lists the open questions, which are the unchecked task items
  described on [What Markdown means](markdown.md).
- `lsp` is for an editor. See [Editor support](editors.md).
