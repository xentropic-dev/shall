# Shall

Executable requirements in Markdown. You write what the software shall do
once, as a document people can read, and `shall` checks any implementation
against it, in any language.

This is a prototype.

The documentation is at <https://xentropic-dev.github.io/shall/>.

## Install

On Linux or macOS:

    curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh

This downloads the latest release for your machine, checks its checksum
and puts `shall` in `~/.local/bin`. Check it worked:

    shall --version

To update, run the installer again. With Rust installed, it can be built
from source:

    cargo install --git https://github.com/xentropic-dev/shall shall

[Install](https://xentropic-dev.github.io/shall/install.html) has the other ways to run the installer and
how to uninstall.

## The idea

A requirements file is ordinary Markdown. Fenced blocks tagged `spec` hold
the requirements as small pure functions; everything else is prose.

````markdown
# Fibonacci

The Fibonacci sequence starts 0, 1, and every later number is the sum of
the two before it.

```spec
term Index: natural, 0..90

requirement fibonacci(n: Index) -> natural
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

## Commands

| Command | What it does |
|---|---|
| `shall hold FILE` | Checks the spec itself: types, examples, properties, and that every requirement gives an answer. |
| `shall match FILE -- COMMAND...` | Checks an implementation against the spec. |
| `shall give FILE REQUIREMENT ARG...` | Computes one answer from the spec. |
| `shall decide FILE` | Lists the open questions. |
| `shall lsp` | Runs as a language server on standard input and output. |

[Commands](https://xentropic-dev.github.io/shall/commands.html) has the options.

## Documentation

Everything else is on the [documentation site](https://xentropic-dev.github.io/shall/):

- [A first spec](https://xentropic-dev.github.io/shall/first-spec.html) writes a spec, checks it and
  matches an implementation against it.
- [What Markdown means](https://xentropic-dev.github.io/shall/markdown.html) says what `shall` reads in a
  file besides the `spec` blocks.
- [The language](https://xentropic-dev.github.io/shall/language/index.html) is the reference: terms,
  requirements, expressions, patterns, fields, conditions and
  [numbers](https://xentropic-dev.github.io/shall/language/numbers/index.html).
- [Connecting an implementation](https://xentropic-dev.github.io/shall/connecting.html) is the JSON a
  command is sent and must answer.
- [Editor support](https://xentropic-dev.github.io/shall/editors.html) covers the language server, the
  tree-sitter grammar and the Neovim plugin.
- [Limits](https://xentropic-dev.github.io/shall/limits.html) says what the tool does not do.
- [Design](https://xentropic-dev.github.io/shall/design/numbers.html) has the reasons, the
  [glossary](GLOSSARY.md) and the [decision records](docs/adr).

The site is built from [`book`](book) with
[mdBook](https://rust-lang.github.io/mdBook/), at the version that
`book/install-mdbook.sh` pins and installs:

    book/install-mdbook.sh ~/.local/bin
    mdbook serve book

## Examples

Five specs in [`examples`](examples), each implemented in Rust, Python
and Go: FizzBuzz, leap years, Fibonacci, Roman numerals and the shortest
path on a grid. Run them all:

    examples/run.sh

This needs Rust, Go and Python 3. It checks each spec, then matches the
three implementations against it. [Examples](https://xentropic-dev.github.io/shall/examples/index.html)
says what each one shows.

## Tests

    cargo test                  # unit tests
    tests/self_test.sh          # Shall against its own requirements in docs/reqs
    examples/run.sh             # the examples against their specs
    python3 tests/lsp_test.py   # the language server
    nvim --clean --headless -l tests/nvim_test.lua   # the Neovim plugin
    tests/book_test.sh          # the specs in the documentation
    tests/book_links.py         # the links in the built documentation

Every push runs all but the Neovim test. The `main` branch takes a
commit only once they have passed on it, so a change is pushed to a
branch first.

## Releasing

Set the version in `Cargo.toml` on a branch, and run `cargo build` so
that `Cargo.lock` follows. Commit and push the branch:

    git switch -c release-0.1.2
    git commit -am "Release 0.1.2"
    git push origin release-0.1.2

When the checks have passed on the branch, `main` accepts the commit.
Move `main` to it, then push a matching tag:

    git push origin release-0.1.2:main
    git tag v0.1.2 && git push origin v0.1.2

The release workflow runs the tests, builds `shall` for Linux and macOS
on x86-64 and ARM, and publishes a GitHub release with the archives,
their checksums and `install.sh`.

## License

MIT. See [LICENSE](LICENSE).
