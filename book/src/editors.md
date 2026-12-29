# Editor support

## Language server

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

## Tree-sitter grammar

[`tree-sitter-shall`](https://github.com/xentropic-dev/shall/tree/main/tree-sitter-shall) is a grammar for the contents of a `spec` block, with
highlight queries. Regenerate and test it with:

    cd tree-sitter-shall && tree-sitter generate && tree-sitter test

## Neovim

[`editors/nvim`](https://github.com/xentropic-dev/shall/tree/main/editors/nvim) is a plugin for Neovim 0.11 or later that sets up both. It
highlights `spec` blocks inside Markdown and starts the language server
for files named `*.req.md`. Build its parts once:

    editors/nvim/build.sh

Then load the directory. With lazy.nvim:

    { dir = '~/src/shall/editors/nvim' }

Without a plugin manager, in `init.lua`:

    vim.opt.runtimepath:append(vim.fn.expand('~/src/shall/editors/nvim'))

Highlighting needs tree-sitter highlighting to be on for Markdown.

## Tests

    python3 tests/lsp_test.py
    nvim --clean --headless -l tests/nvim_test.lua
