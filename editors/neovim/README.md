# Rattle in Neovim

This folder works as a plugin.

- `ftdetect/rattle.lua` maps `.rt` to `rattle` and `.antt` to `antt`.
- `plugin/rattle.lua` registers both parsers with nvim-treesitter and starts tree-sitter for both file types. It also sets `commentstring` and configures the `rattle_lsp` server.
- `queries/rattle/{highlights,injections,locals}.scm` are symlinks to `../tree-sitter-rattle/queries`, which use Neovim's capture names. The injections send contract text to `antt`, `///` docs to `markdown_inline` and other comments to `comment`.
- `queries/antt/highlights.scm` is a symlink to AnTT's upstream query, in the copy that `../prepare-grammars.sh` makes.

## Install

You need Neovim 0.12 or later, since the parsers are ABI 15. You also need nvim-treesitter on its `main` branch, which needs the `tree-sitter` CLI and a C compiler, and a Rattle checkout in `../vendor/rattle` for AnTT.

1. Prepare AnTT's grammar:

   ```sh
   cd editors && ./prepare-grammars.sh
   ```

2. Add this folder to your config, for example in `init.lua`. It has to come before nvim-treesitter runs `TSUpdate`.

   ```lua
   vim.opt.runtimepath:append('/path/to/RattleAddons/editors/neovim')
   ```

   With lazy.nvim: `{ dir = '/path/to/RattleAddons/editors/neovim' }`.

3. Build the parsers in Neovim with `:TSInstall rattle antt`.

`plugin/rattle.lua` finds the checkout from its own path. The parsers are registered with `install_info = { path = … }`, which is what nvim-treesitter's `main` branch uses for a local folder, not `url`. Here is the snippet, if you'd rather copy it into your own config:

```lua
vim.api.nvim_create_autocmd('User', { pattern = 'TSUpdate', callback = function()
  require('nvim-treesitter.parsers').rattle = { install_info = { path = '/path/to/RattleAddons/tree-sitter-rattle' } }
  require('nvim-treesitter.parsers').antt = { install_info = { path = '/path/to/RattleAddons/editors/build/tree-sitter-antt' } }
end })
```

## LSP

`rattle-lsp` speaks LSP over stdio. The plugin configures it like this:

```lua
vim.lsp.config('rattle_lsp', {
  cmd = { 'rattle-lsp' },
  filetypes = { 'rattle' },
  root_markers = { 'MODULE.bazel', 'WORKSPACE', 'BUILD.bazel', '.git' },
})
vim.lsp.enable('rattle_lsp')   -- the plugin does this only if rattle-lsp is on $PATH
```

To use a binary that isn't on `$PATH`, call `vim.lsp.config('rattle_lsp', { cmd = { '/full/path/rattle-lsp' } })` and `vim.lsp.enable('rattle_lsp')` yourself.

## Tested

See [../README.md](../README.md#what-was-tested).

- **Queries.** All four compile and run against the grammars with `tree-sitter query`.
- **Never run in Neovim.** Neovim isn't installed here, so the Lua files were never run. Nothing checked their syntax either, since no Lua interpreter is installed.
- **Never run against the server.** The LSP config has never been run against `rattle-lsp`.
