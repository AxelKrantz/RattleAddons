# Changelog

## 0.2.0

- A language client for `rattle-lsp` (`extension.js`, `vscode-languageclient` 9). It looks for
  the binary in `rattle.server.path`, then on `PATH`. Without it, the extension only highlights,
  as before.
- `engines.vscode` is now `^1.82.0`, which `vscode-languageclient` 9 needs.
- The package now ships its runtime dependencies: no `--no-dependencies`.

## 0.1.0

- First version: the Rattle language (`.rt`) and AnTT (`.antt`).
- TextMate grammar for Rattle, from its lexer. The AnTT text of `requires`, `ensures`, `always`,
  `canceled`, `panics_only_if`, `spec`, `total_if`, `ghost`, `prove!` and an `asm fn`'s
  `for "target"` is highlighted as AnTT, as an embedded language.
- Upstream's AnTT grammar, unmodified, for `.antt` files.
- Language configurations for both: comments, brackets, auto-closing, indentation, words.
- Snippets for contracts, `#[total]` functions, types, impls, traits, tests, `main` and ghost code.
