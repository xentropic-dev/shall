# Shall

Executable requirements in Markdown. You write what the software shall do
once, as a document people can read, and `shall` checks any implementation
against it, in any language.

This is a prototype.

## Install

On Linux or macOS:

    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh

This downloads the latest release for your machine, checks its checksum
and puts `shall` in `~/.local/bin`. Check it worked:

    shall --version

Other ways to run the installer:

    # a specific release
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | SHALL_VERSION=v0.1.1 sh

    # a different directory
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | SHALL_INSTALL_DIR=~/bin sh

    # for every user on the machine
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sudo SHALL_INSTALL_DIR=/usr/local/bin sh

    # with wget instead of curl
    wget -qO- https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh

To read the script before running it:

    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh -o install.sh
    less install.sh
    sh install.sh

To update, run the installer again. To uninstall, delete the binary:

    rm ~/.local/bin/shall

Prebuilt binaries exist for Linux and macOS on x86-64 and ARM. Anywhere
else, or to build from source, with Rust installed:

    cargo install --git https://github.com/xentropic-dev/shall shall

## The idea

A requirements file is ordinary Markdown. Fenced blocks tagged `spec` hold
the requirements as small pure functions; everything else is prose.

````markdown
# Fibonacci

The Fibonacci sequence starts 0, 1, and every later number is the sum of
the two before it.

```spec
term Index: int, 0..90

requirement fibonacci(n: Index) -> int
  = if n < 2 then n
    else fibonacci(n - 1) + fibonacci(n - 2)
```
````

Because a requirement can be run, `shall` computes the right answer for
any input itself. To check an implementation it invents inputs, computes
each expected answer from the spec, asks the implementation the same
question and compares. Nobody writes expected values by hand.

The spec is written to be obviously right, not fast. The implementation
can be as clever as it likes, in any language, as long as the answers
agree.

## Examples

Five specs in `examples`, each implemented in Rust, Python and Go:

| Spec | What it shows |
|---|---|
| `fizzbuzz.req.md` | The smallest useful spec. All 100 valid inputs are tried, so a pass is a proof. |
| `leap_year.req.md` | One requirement built on another, and properties proved over every year and month. |
| `fibonacci.req.md` | A recursive spec matched by iterative implementations. |
| `roman.req.md` | A helper written with `define`, which implementations do not have to provide. |
| `shortest_path.req.md` | Lists and a grid. The spec tries every route; the implementations use A*. |

Run them all:

    examples/run.sh

This needs Rust, Go and Python 3. It checks each spec, then matches the
three implementations against it. Last, it runs a Fibonacci written with
Binet's closed-form formula in floating point, which looks right and
fails from the 71st number on:

    ✗ fibonacci  82 of 103 match (every valid input)
        fibonacci(n=71)
          expected  308061521170129
          got       308061521170130

## Commands

| Command | What it does |
|---|---|
| `shall hold FILE` | Checks the spec itself: types, examples, properties, and that every requirement gives an answer. |
| `shall match FILE -- COMMAND...` | Checks an implementation against the spec. |
| `shall give FILE REQUIREMENT ARG...` | Computes one answer from the spec. |
| `shall decide FILE` | Lists the open questions. |
| `shall lsp` | Runs as a language server on standard input and output. |

`hold` and `match` take `--cases N` (generated inputs per requirement)
and `--seed N` (repeat an earlier run exactly). `match` also takes
`--only NAME`. By default each check tries up to 10,000 generated inputs
and stops early after a few seconds if the spec is slow to run; with
`--cases N` it runs exactly N however long that takes. Without `--seed` every run uses fresh inputs,
so an implementation cannot pass by special-casing what it saw last time.

## What Markdown means

- **`spec` blocks** are the program. Other code blocks are ignored.
- **A name in backticks in prose**, such as `` `Force` ``, must be defined
  in the spec. Rename a term and the prose fails until it is updated.
- **A table under a heading `Examples: name`** gives examples for that
  requirement: one column per parameter plus `result`. A result of
  `rejected` means the input must be refused.
- **An unchecked task item**, `- [ ]`, is an open question. `shall match`
  refuses to run while any remain.

Errors name the section they are in, for example
`leap_year.req.md:38 (Leap years › Days in a month): ...`.

## The language

```
term NAME: int | f32 | text | bool
term NAME: int, LO..HI
term NAME: f32, LO..HI
term NAME: text, LO..HI chars
term NAME: text, LO..HI chars of "ALLOWED CHARACTERS"
term NAME: list of TYPE, LO..HI items
term NAME: CASE(TYPE, ...) | CASE | ...

requirement NAME(PARAM: TYPE, ...) -> TYPE = EXPRESSION
define      NAME(PARAM: TYPE, ...) -> TYPE = EXPRESSION

property for all NAME: TYPE, ...: EXPRESSION

example NAME(ARG, ...) = EXPRESSION
example NAME(ARG, ...) is rejected
```

A `requirement` is something implementations must do. A `define` is a
helper the spec uses to state its requirements; `shall hold` checks it,
but implementations are never asked for it.

A type is a base type, a term, or `list of` any type, including another
list.

A term can be one of several cases, each carrying its own values. A case
name starts with a capital letter and is unique in the file. A term may
contain itself:

```
term Expr: Number(int) | Add(Expr, Expr) | Negate(Expr)

requirement value(e: Expr) -> int
  = match e
      | Number(n)     -> n
      | Add(a, b)     -> value(a) + value(b)
      | Negate(inner) -> 0 - value(inner)
```

`match` takes such a value apart. Each branch names one case and gives a
name to each of its values. Every case needs a branch, unless the last
one is `| else -> ...`. A `match` inside a branch needs parentheses
around it. A case with one branch and several values does the job of a
record.

Expressions:

| | |
|---|---|
| Arithmetic | `+ - * /` on two ints or two f32s, never mixed; `%` on two ints |
| Text and lists | `++` joins two texts or two lists; `[a, b, c]` writes a list, `[]` an empty one |
| Cases | `Add(a, b)` builds one; `match` takes one apart |
| Comparison | `==` and `!=` on anything; `< <= > >=` on numbers |
| Logic | `and`, `or`, `not`, `implies` |
| Choice | `if C then A else B` |
| Naming | `let X = A in B` |
| Numbers | `floor ceil trunc to_f32 min max abs sqrt f32_of fits_f32` |
| Text | `to_text len char_at starts_with ends_with contains code char` |
| Lists | `len at` |

`--` starts a comment. A number may not run straight into a name:
`10px` is an error, not ten followed by a name.

`code` gives the Unicode number of a one-character text and `char` goes
back. `f32_of` gives the f32 nearest to a decimal written out in a text,
and `fits_f32` says whether there is one.

There are no loops. A requirement or definition may call itself, and
that is how repetition is written. Each distinct call is computed once
per question, so the plain recursive definition of Fibonacci runs in
linear time. A recursion that goes more than 10,000 calls deep, or a
question that takes more than 5,000,000 calls, is reported as an error
in the spec.

Exact meanings, which implementations must share:

- `int` is a 64-bit signed integer. Overflow is an error in the spec.
  Integer `/` rounds toward zero, and `%` takes the sign of its left
  side, as in C, Go and Rust but not Python.
- `f32` is IEEE 754 single precision. Each operation is rounded on its
  own, to nearest, ties to even. A result that is infinite or not a
  number is an error in the spec.
- `floor`, `ceil` and `trunc` turn an f32 into an int. `to_f32` rounds an
  int to the nearest f32.
- Text length counts characters (Unicode scalar values), not bytes.
  `char_at` and `at` count from zero; asking for a position that is not
  there is an error in the spec.
- An argument that breaks its term is **rejected**: a number outside the
  range, a text of the wrong length or with a character that is not
  allowed, a list with the wrong number of items or with a bad item.
  Implementations must refuse it too.

When generating text for a term with allowed characters, `shall` leans
toward the first one listed. With `of ".#"` most grids are mostly open
floor; with `of "#."` most would be mostly wall.

## Connecting an implementation

`shall match` starts your command once, writes one JSON case per line to
its standard input, and reads one JSON reply per line from its standard
output.

    {"id": 0, "requirement": "days_in_month", "args": [2024, 2]}

Reply with the same `id` and one of:

    {"id": 0, "ok": 29}
    {"id": 0, "rejected": true}
    {"id": 0, "error": "why this case could not be run"}

Ints, text and bools are plain JSON, and a list is a JSON array. A case
is an object with one key, its name, holding its values as an array:
`Add(1, 2)` is `{"Add": [1, 2]}` and a case with no values is
`{"Unclosed": []}`. An f32
is always `{"f32": "0x........"}`, its raw 32 bits in hex, in both
directions, so no number parser can alter it.

The adapters in `examples/rust`, `examples/python` and `examples/go` are
40 to 70 lines each and serve all five specs.

## Shall checks itself

`docs/reqs` holds requirements for Shall's own parts, and the tool is
matched against them like any implementation:

    tests/self_test.sh

| File | What it pins down |
|---|---|
| `tokenizer.req.md` | The tokens a piece of source gives, and the value of each number. |
| `expressions.req.md` | How an expression is written and read back, its type, and its value. This covers the parser's precedence rules, the type checker and the evaluator. |
| `markdown.req.md` | What is read out of a page: spec and Python blocks, sections, examples tables, open questions and mentions. |
| `specs.req.md` | The answer a whole small spec gives to a question, through the real parser, checker and evaluator: when an argument is refused by its term, when the spec itself is refused, cases and `match`, one requirement calling another and itself, the longest chain of calls, and that each call is worked out once. |

The input generator is random, so it has no one right answer to match.
The same script runs tests of what it promises: a generated value
satisfies its term, and one made to break a term breaks it.

Not yet covered: what the checker's and parser's error messages say,
properties and examples, the JSON an implementation is sent, the
commands and the language server.

Source text and Markdown that happen to be valid are too rare to hit by
chance, so those files generate trees and lists of lines, and a
requirement in each says what text a tree or a line stands for.

Those requirements are written in Python for now:

```
requirement tokens(source: Source) -> Lexed in python
```

The body is the Python function of that name in a `python` block of the
same file. The terms, examples and properties around it are ordinary
Shall. There are two reasons. The language cannot yet describe all of
itself, and a requirement run by Shall's evaluator could not catch a
mistake that evaluator shares, whereas Python shares nothing with it.

This is not a feature of the language. Only a build made with
`cargo build --features bootstrap` accepts it, released builds do not,
and the plan is for each file to move to Shall as the language becomes
able to say it.

## Editor support

### Language server

`shall lsp` reports everything `shall hold` would, as you type: syntax and
type errors, stale names in prose, examples that disagree with their
requirement, properties with a counterexample, and requirements that have
no answer for some input. Open questions show as information. It also
answers:

- **Hover** on a term, requirement or built-in function, in a spec block
  or in backticks in prose.
- **Go to definition** for terms and requirements.
- **Completion** of terms, requirements, keywords and built-ins inside
  spec blocks, and of names inside backticks in prose.
- **Outline** of terms, requirements and properties.

While typing, each check tries the same inputs every time and gives up
after a tenth of a second, so it is quicker than `shall hold` and can
miss what the full run finds.

### Tree-sitter grammar

`tree-sitter-shall` is a grammar for the contents of a `spec` block, with
highlight queries. Regenerate and test it with:

    cd tree-sitter-shall && tree-sitter generate && tree-sitter test

### Neovim

`editors/nvim` is a plugin for Neovim 0.11 or later that sets up both. It
highlights `spec` blocks inside Markdown and starts the language server
for files named `*.req.md`. Build its parts once:

    editors/nvim/build.sh

Then load the directory. With lazy.nvim:

    { dir = '~/src/shall/editors/nvim' }

Without a plugin manager, in `init.lua`:

    vim.opt.runtimepath:append(vim.fn.expand('~/src/shall/editors/nvim'))

Highlighting needs tree-sitter highlighting to be on for Markdown.

### Tests

    python3 tests/lsp_test.py
    nvim --clean --headless -l tests/nvim_test.lua

## Releasing

Set the version in `Cargo.toml`, commit, then push a matching tag:

    git tag v0.1.1 && git push origin v0.1.1

The release workflow runs the tests, builds `shall` for Linux and macOS
on x86-64 and ARM, and publishes a GitHub release with the archives,
their checksums and `install.sh`.

## Limits

- **Matching is testing, not proof.** It shows agreement on the inputs
  tried. Only when every parameter is a ranged int or a bool, and there
  are at most 200,000 combinations, does `shall` try every valid input
  and say so.
- **Properties are tested the same way.** They are proved only by listing
  every input, under the same limit. Handing them to a solver is not
  built.
- **No named fields.** The values a case carries are told apart by
  position.
- **Match is one level deep.** A branch names one case and its values;
  it cannot look inside those values or compare them with literals.
- **No functions as values.** There is no map or filter; working through
  a list means recursing on a position.
- **A spec that searches is slow to check.** The shortest-path example
  takes about six seconds to hold, and that is with the time limit.
- **No shrinking.** Failures are shown shortest first, not reduced to a
  minimal case.
- **Editor positions are by line.** The parser records lines, not
  columns, so a diagnostic underlines its whole line.
- **The server re-reads the whole file on every change.** That is fine
  for files of a few hundred lines.

## License

MIT. See [LICENSE](LICENSE).
