-- Rattle in Neovim 0.12+: tree-sitter parsers through nvim-treesitter (`main` branch), colors,
-- and the rattle-lsp language server. Put this folder on 'runtimepath' (see README.md); the
-- queries in queries/ and the file types in ftdetect/ then load by themselves.

-- editors/neovim/plugin/rattle.lua -> the RattleAddons checkout.
local here = vim.fs.dirname(debug.getinfo(1, 'S').source:sub(2))
local repo = vim.fs.normalize(here .. '/../../..')

-- `:TSInstall rattle antt` builds the parsers from these folders. Their queries come from this
-- plugin's queries/ folder, so install_info has no `queries`.
vim.api.nvim_create_autocmd('User', {
  pattern = 'TSUpdate',
  callback = function()
    local parsers = require('nvim-treesitter.parsers')
    parsers.rattle = {
      install_info = { path = repo .. '/tree-sitter-rattle' },
    }
    -- Made by editors/prepare-grammars.sh: AnTT's upstream folder has no generated parser.
    parsers.antt = {
      install_info = { path = repo .. '/editors/build/tree-sitter-antt' },
    }
  end,
})

vim.api.nvim_create_autocmd('FileType', {
  pattern = { 'rattle', 'antt' },
  callback = function(ev)
    pcall(vim.treesitter.start, ev.buf)
    vim.bo[ev.buf].commentstring = ev.match == 'antt' and '-- %s' or '// %s'
  end,
})

-- rattle-lsp speaks LSP over stdio. It has to be on $PATH, or set `cmd` to its full path.
vim.lsp.config('rattle_lsp', {
  cmd = { 'rattle-lsp' },
  filetypes = { 'rattle' },
  root_markers = { 'MODULE.bazel', 'WORKSPACE', 'BUILD.bazel', '.git' },
})
if vim.fn.executable('rattle-lsp') == 1 then
  vim.lsp.enable('rattle_lsp')
end
