# Rattle in Helix

The files:

- `languages.toml` has `[[language]]` and `[[grammar]]` entries for `rattle` and `antt`, and `[language-server.rattle-lsp]`, which runs `rattle-lsp` over stdio.
- `runtime/queries/rattle/{highlights,injections,locals}.scm` are made by `../translate-queries.sh`. Don't edit them.
- `runtime/queries/antt/highlights.scm` is also made by that script.

The queries are rewritten from Neovim's capture names into Helix's:

- **Renamed captures.** For example `@module` becomes `@namespace`, `@property` becomes `@variable.other.member`, and `@number` becomes `@constant.numeric`.
- **Local definitions.** Each one gets a highlight, such as `@local.definition.variable.parameter`, since Helix colors a reference by its definition.
- **Injections.** These are written out, because Helix rejects a query that uses `#offset!`. Contract text goes to `antt`, and comments go to `comment`. `///` docs aren't injected as Markdown.

## Install

You need Helix 25.07 or later, since the parsers are ABI 15. You also need a C compiler, and a Rattle checkout in `../vendor/rattle` for AnTT.

1. Prepare AnTT's grammar and the queries:

   ```sh
   cd editors && ./prepare-grammars.sh && ./translate-queries.sh
   ```

2. Merge `languages.toml` into `~/.config/helix/languages.toml`. Replace `/path/to/RattleAddons` in the two `source = { path = … }` entries with the absolute path of your checkout.

3. Link the queries into Helix's runtime:

   ```sh
   mkdir -p ~/.config/helix/runtime/queries
   ln -s "$PWD/helix/runtime/queries/rattle" ~/.config/helix/runtime/queries/rattle
   ln -s "$PWD/helix/runtime/queries/antt" ~/.config/helix/runtime/queries/antt
   ```

4. Build the grammars, then check them:

   ```sh
   hx --grammar build
   hx --health rattle
   ```

`rattle-lsp` has to be on `$PATH`, or you set `command` to its full path.

## Tested

See [../README.md](../README.md#what-was-tested).

- **Queries.** All four compile and run against the grammars with `tree-sitter query`.
- **Predicates.** They use only predicates that Helix's tree-house accepts.
- **TOML.** `languages.toml` parses.
- **Never run in Helix.** Helix isn't installed here, so `hx --grammar build` and `hx --health` were never run.
- **Never run against the server.** The `rattle-lsp` entry has never been run against the server.
