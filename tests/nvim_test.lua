-- Checks the Neovim plugin end to end: highlighting of spec blocks and the
-- language server.
--
--     nvim --clean --headless -l tests/nvim_test.lua

local repo = vim.fs.dirname(vim.fs.dirname(vim.uv.fs_realpath(debug.getinfo(1, 'S').source:sub(2))))
vim.opt.runtimepath:append(repo .. '/editors/nvim')
vim.cmd('source ' .. repo .. '/editors/nvim/plugin/shall.lua')

local failures = 0
local function check(name, ok, detail)
  if not ok then
    failures = failures + 1
  end
  print((ok and '  ok    ' or '  FAIL  ') .. name .. ((not ok and detail) and ('  ' .. vim.inspect(detail)) or ''))
end

vim.cmd('edit ' .. repo .. '/tests/fixtures/slam.req.md')
vim.treesitter.start(0, 'markdown')
local parser = vim.treesitter.get_parser(0, 'markdown')
parser:parse(true)

local blocks, broken = 0, 0
parser:for_each_tree(function(tree, ltree)
  if ltree:lang() == 'shall' then
    blocks = blocks + 1
    if tree:root():has_error() then
      broken = broken + 1
    end
  end
end)
check('every spec block is parsed as Shall', blocks == 8, blocks)
check('no spec block has a syntax error', broken == 0, broken)

-- The captures on a word, found by searching the buffer for `needle`.
local function captures(needle, offset)
  local row = vim.fn.search(needle, 'cw') - 1
  local col = vim.fn.col('.') - 1 + (offset or 0)
  local names = {}
  for _, c in ipairs(vim.treesitter.get_captures_at_pos(0, row, col)) do
    if c.lang == 'shall' then
      names[#names + 1] = c.capture
    end
  end
  return names
end

check('`requirement` is a keyword', vim.deep_equal(captures([[^requirement slam_distance]]), { 'keyword' }))
check('a requirement name is a function', vim.deep_equal(captures([[slam_distance(force: Force]]), { 'function' }))
check('a parameter is a parameter', vim.deep_equal(captures([[force: Force, mass: Mass) -> Tiles]]), { 'variable.parameter' }))
check('a term in a signature is a type', vim.deep_equal(captures([[Force, mass: Mass) -> Tiles]]), { 'type' }))
check('`f32` is a built-in type', vim.deep_equal(captures([[f32, 0\.0\.\.100\.0]]), { 'type.builtin' }))
check('`floor` is a built-in function', vim.deep_equal(captures([[floor(force / mass)$]]), { 'function.builtin' }))
check('a call to a requirement is a call', vim.deep_equal(captures([[slam_distance(force, mass), gap)]]), { 'function.call' }))
check('text is a string', vim.deep_equal(captures([[" slams the target back "]]), { 'string' }))

-- The language server.
local attached = vim.wait(5000, function()
  return #vim.lsp.get_clients({ bufnr = 0, name = 'shall' }) > 0
end)
check('the language server attaches to a .req.md file', attached)

local function wait_for_diagnostics(count)
  vim.wait(5000, function()
    return #vim.diagnostic.get(0) == count
  end)
  return vim.diagnostic.get(0)
end

check('the example spec has no diagnostics', #wait_for_diagnostics(0) == 0)

local row = vim.fn.search([[/ 4\.0)]], 'cw')
local line = vim.fn.getline(row)
vim.fn.setline(row, (line:gsub('/ 4%.0%)', 'rem 4)')))
local found = wait_for_diagnostics(1)
check('breaking a type shows a diagnostic on that line',
  #found == 1 and found[1].lnum == row - 1 and found[1].message:find('`rem` takes Integers only', 1, true) ~= nil, found)

vim.fn.setline(row, line)
check('fixing it clears the diagnostic', #wait_for_diagnostics(0) == 0)

vim.cmd('enew!')
vim.cmd('edit ' .. repo .. '/README.md')
vim.wait(500)
check('ordinary Markdown does not get the server', #vim.lsp.get_clients({ bufnr = 0, name = 'shall' }) == 0)

print(failures == 0 and '\nall passed' or ('\n' .. failures .. ' failed'))
vim.cmd(failures == 0 and 'qall!' or 'cquit!')
