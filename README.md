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
    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | SHALL_VERSION=v0.1.0 sh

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
## Distance

The target is thrown a whole number of tiles, rounded down.

```spec
term Force: f32, 0.0..100.0
term Mass:  f32, 0.5..50.0

requirement slam_distance(force: Force, mass: Mass) -> int
  = floor(force / mass)
```
````

Because a requirement can be run, `shall` computes the right answer for
any input itself. To check an implementation it invents inputs, computes
each expected answer from the spec, asks the implementation the same
question and compares. Nobody writes expected values by hand.

## Try it

    examples/slam/run.sh

This needs Rust, Go and Python 3. It checks the example spec, then matches
a Rust, a Python and a Go implementation against it. Last, it runs a
second Python version that uses ordinary 64-bit floats, which fails:

    ✗ slam_distance    9,968 of 10,005 match
        slam_distance(force=48.729107, mass=8.121518)
          expected  6
          got       5

## Commands

| Command | What it does |
|---|---|
| `shall hold FILE` | Checks the spec itself: types, examples, properties, and that every requirement gives an answer. |
| `shall match FILE -- COMMAND...` | Checks an implementation against the spec. |
| `shall give FILE REQUIREMENT ARG...` | Computes one answer from the spec. |
| `shall decide FILE` | Lists the open questions. |
| `shall lsp` | Runs as a language server on standard input and output. |

`hold` and `match` take `--cases N` (generated inputs per requirement,
default 10,000) and `--seed N` (repeat an earlier run exactly). `match`
also takes `--only NAME`. Without `--seed` every run uses fresh inputs,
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
`slam.req.md:73 (Slam › Impact): ...`.

## The language

```
term NAME: int | f32 | text | bool
term NAME: int, LO..HI
term NAME: f32, LO..HI
term NAME: text, LO..HI chars

requirement NAME(PARAM: TYPE, ...) -> TYPE = EXPRESSION

property for all NAME: TYPE, ...: EXPRESSION

example NAME(ARG, ...) = EXPRESSION
example NAME(ARG, ...) is rejected
```

Expressions:

| | |
|---|---|
| Arithmetic | `+ - * /` on two ints or two f32s; never mixed |
| Text | `++` joins two texts |
| Comparison | `== != < <= > >=` |
| Logic | `and`, `or`, `not`, `implies` |
| Choice | `if C then A else B` |
| Naming | `let X = A in B` |
| Functions | `floor ceil trunc to_f32 to_text min max abs sqrt len starts_with ends_with contains` |

`--` starts a comment.

There are no loops, and requirements may not call themselves, so every
requirement finishes on every input.

Exact meanings, which implementations must share:

- `int` is a 64-bit signed integer. Overflow is an error in the spec.
  Integer `/` rounds toward zero.
- `f32` is IEEE 754 single precision. Each operation is rounded on its
  own, to nearest, ties to even. A result that is infinite or not a
  number is an error in the spec.
- `floor`, `ceil` and `trunc` turn an f32 into an int. `to_f32` rounds an
  int to the nearest f32.
- Text length counts characters (Unicode scalar values), not bytes.
- An argument outside its term's range is **rejected**. Implementations
  must refuse it too.

## Connecting an implementation

`shall match` starts your command once, writes one JSON case per line to
its standard input, and reads one JSON reply per line from its standard
output.

    {"id": 0, "requirement": "slam_distance", "args": [{"f32": "0x41200000"}, {"f32": "0x40400000"}]}

Reply with the same `id` and one of:

    {"id": 0, "ok": 3}
    {"id": 0, "rejected": true}
    {"id": 0, "error": "why this case could not be run"}

Ints, text and bools are plain JSON. An f32 is always
`{"f32": "0x........"}`, its raw 32 bits in hex, in both directions, so no
number parser can alter it.

The adapters in `examples/slam` are 30 to 80 lines each.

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

While typing it tries 2,000 inputs per property and requirement, always
the same ones, so it is quicker than `shall hold` and can miss what the
full run finds.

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

    git tag v0.1.0 && git push origin v0.1.0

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
- **No records or lists.** Values are ints, f32s, text and bools, so
  rules over structured state cannot be written yet.
- **No shrinking.** Failures are shown shortest first, not reduced to a
  minimal case.
- **Editor positions are by line.** The parser records lines, not
  columns, so a diagnostic underlines its whole line.
- **The server re-reads the whole file on every change.** That is fine
  for files of a few hundred lines.

## License

MIT. See [LICENSE](LICENSE).
