# RattleAddons

> Unofficial community project, not affiliated with or endorsed by Anthropic.

Addons for [Anthropic's Rattle](https://github.com/anthropics/rattle): the editor tooling and libraries that traditional languages take for granted. `RESEARCH.md` explains how they were chosen; `STATE.md` has each addon's status and how it was tested.

Run `./fetch-rattle.sh` first. It clones upstream at the pinned commit into `vendor/`, which the tests use as their corpus.

| Addon | What it is |
|---|---|
| `tree-sitter-rattle/` | tree-sitter grammar for `.rt`, with AnTT injected into contracts. It parses all 7670 valid corpus files. |
| `vscode-rattle/` | VS Code extension: TextMate highlighting, snippets, and an LSP client (`rattle-lang-0.2.0.vsix`) |
| `rattle-lsp/` | Language server: outline, workspace symbols, go-to-definition, hover that shows contracts, syntax diagnostics |
| `rattledoc/` | Doc generator that renders `///` docs and each function's contract |
| `editors/` | Neovim, Helix and Zed configurations |
| `rattle-lint/` | Syntax-level linter: 7 lints, with no false positives in the hits checked by hand on the corpus |
| `rattle-new/` | Project scaffolder (`cargo new` for Rattle) |
| `libs/` | **Experimental, never compiled by Rattle:** base64/hex, args, json, hash (SHA-256/CRC-32/Adler-32) and semver, in the Rust dialect |

**Limits:** no Rattle compiler could be built on this machine, an arm64 Mac (it needs x86-64 Linux and a bootstrap of several hours). So nothing here has been compiled or verified by Rattle. The libraries are tested with rustc, and the Bazel files pass analysis only. The tooling is tested against the upstream corpus.

## License

[Apache-2.0](LICENSE). Some files come from Rattle; [`NOTICE`](NOTICE) lists them.
