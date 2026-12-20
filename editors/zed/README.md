# Rattle in Zed

This is a Zed dev extension. It has languages `Rattle` (`.rt`) and `AnTT` (`.antt`), and the `rattle-lsp` language server.

The files:

- `extension.toml` is the manifest, with `schema_version = 1`, two `[grammars.*]` entries and `[language_servers.rattle-lsp]`.
- `languages/rattle/` has `config.toml` plus `highlights`, `injections`, `brackets`, `indents` and `outline` queries. `highlights.scm` and `injections.scm` are made by `../translate-queries.sh`. The other three are written by hand.
- `languages/antt/` has `config.toml` and `highlights.scm`, which is also made by that script.
- `Cargo.toml` and `src/lib.rs` make the small Rust part that Zed needs to start a language server. `language_server_command` looks up `rattle-lsp` on the worktree's `$PATH` and runs it over stdio, with no arguments.

## Grammars

Zed fetches a grammar with `git fetch --depth 1 origin <rev>`, so it needs a git repository and a commit. RattleAddons has no commits, and AnTT's upstream folder has no generated parser.

`../prepare-grammars.sh --zed` handles both. It makes one-commit copies at `../build/git/tree-sitter-rattle` and `../build/git/tree-sitter-antt`, then writes their `file://` URLs and revisions into `extension.toml`. Run it again whenever a grammar changes. Each run makes a new commit, so the revisions change.

When the grammars are in a published repository, point `repository` at it and set `rev`. Zed's manifest also takes `path = "subdir"` for a grammar in a subfolder.

## Install

1. Install Rust with rustup. Zed builds the extension for `wasm32-wasip2` and adds that target itself.
2. Prepare the grammars:

   ```sh
   cd editors && ./prepare-grammars.sh --zed && ./translate-queries.sh
   ```

3. In Zed, open the Extensions page, choose **Install Dev Extension**, and pick this `zed/` folder.
4. Put `rattle-lsp` on `$PATH`.

If something fails, the log is at `zed: open log`.

## Tested

See [../README.md](../README.md#what-was-tested).

- **Format.** The format follows Zed's docs and its manifest source as of 2026-12-18: `[grammars.X]` with `repository`, `rev` and an optional `path`, and `[language_servers.X]` with `languages`.
- **Queries and captures.** All seven query files compile and run against the grammars with `tree-sitter query`. Every highlight capture has a color in Zed's One theme.
- **TOML.** The TOML files parse.
- **Fetch.** Zed's exact git fetch sequence works against the `file://` copies.
- **Rust crate.** `cargo check` passes for the crate against `zed_extension_api` 0.7.0, on the host only. It wasn't built for wasm.
- **Never run in Zed.** Zed isn't installed here, so the extension was never loaded.
