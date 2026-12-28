-- Shall support for Neovim 0.11 or later.
--
-- Add this directory to 'runtimepath' (see ../../README.md). It provides:
--   * highlighting for ```spec blocks in Markdown, through the tree-sitter
--     parser in parser/shall.so and the queries in queries/shall
--   * the `shall lsp` language server for files named *.req.md

local here = vim.uv.fs_realpath(debug.getinfo(1, 'S').source:sub(2))
local repo = vim.fs.dirname(vim.fs.dirname(vim.fs.dirname(vim.fs.dirname(here))))

-- A Markdown block opened with ```spec is parsed as Shall.
vim.treesitter.language.register('shall', 'spec')

-- Prefer a `shall` on PATH, otherwise the one built in this repository.
local binary = vim.fn.executable('shall') == 1 and 'shall' or (repo .. '/target/release/shall')

vim.lsp.config('shall', {
  cmd = { binary, 'lsp' },
  filetypes = { 'markdown' },
  -- Only requirement files get the server; other Markdown is left alone.
  root_dir = function(bufnr, on_dir)
    local name = vim.api.nvim_buf_get_name(bufnr)
    if name:match('%.req%.md$') then
      on_dir(vim.fs.dirname(name))
    end
  end,
})
vim.lsp.enable('shall')
