# Editor configs for Rattle

Each of these uses the tree-sitter grammar in `../tree-sitter-rattle` for `.rt` files, and AnTT's grammar for `.antt` files and for the text inside contract clauses. Each also starts `rattle-lsp` over stdio for Rattle files.

| Folder | Editor | Gives you |
|---|---|---|
| [`neovim/`](neovim/README.md) | Neovim 0.12+ with nvim-treesitter `main` | parsers, file types, colors, injections, locals, LSP |
| [`helix/`](helix/README.md) | Helix 25.07+ | `languages.toml` entries, colors, injections, locals, LSP |
| [`zed/`](zed/README.md) | Zed | a dev extension: colors, injections, outline, brackets, indents, LSP |

## Scripts

- `prepare-grammars.sh` generates AnTT's parser into `build/tree-sitter-antt`. Upstream keeps no `parser.c`, and its `grammar.js` reads `../../tools/words/words.json`, so it is generated in a copy laid out like the checkout. With `--zed`, it also makes one-commit git copies of both grammars under `build/git/`, because Zed fetches grammars by revision, and it writes their revisions into `zed/extension.toml`.
- `translate-queries.sh` writes the Helix and Zed query files from `../tree-sitter-rattle/queries`. The originals use Neovim's capture names, so Neovim's queries are symlinks.
- `check.sh` checks the configs without running the editors. See below.

`build/` is ignored by git. Run `./prepare-grammars.sh` (or `./prepare-grammars.sh --zed`) once after a fresh checkout.

## What was tested

Neovim, Helix and Zed aren't installed on the machine where these were written, and downloading them was not allowed. So none of the configs was loaded in a running editor.

`./check.sh` passed on 2026-12-18. It checks four things:

- **Queries compile.** Each of the 14 query files compiles against its grammar and runs with `tree-sitter query` (CLI 0.27.3), on rattledoc's fixture, three files of the Rattle checkout and two AnTT spec files.
- **Predicates.** The Helix copies use only the predicates that Helix's highlighter (tree-house) accepts. It rejects a query with any other predicate, `#offset!` included. Every highlight capture in the Zed copies has a color in Zed's One theme.
- **Generated copies are current.** The Helix and Zed queries are up to date with `translate-queries.sh`.
- **TOML parses.** Each TOML file parses.

Also tested:

- **Zed's fetch.** Zed's grammar fetch (`git init`, `git fetch --depth 1 origin <rev>`, `checkout`) works against the `file://` copies that `prepare-grammars.sh --zed` makes.
- **Zed's extension crate.** `cargo check` passes for it on the host. It wasn't built for `wasm32-wasip2`.
- **AnTT's parser.** The generated parser passes AnTT's own `tree-sitter test` (6/6).

The formats were checked against these sources, read on 2026-12-18:

- **Neovim:** nvim-treesitter's `main` README, "Adding custom languages".
- **Helix:** the Helix docs, `helix-loader/src/grammar.rs` for `source = { path = … }`, and tree-house for predicates and capture precedence. In 25.07 the later pattern wins, as in Neovim.
- **Zed:** the Zed docs, plus `extension_manifest.rs` and `extension_builder.rs` for grammar `rev` and `path`.

`rattle-lsp` is being built separately in `../rattle-lsp/`. None of the LSP snippets has been run against it.
