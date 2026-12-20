# Rattle for VS Code

Editing support for [Rattle](https://github.com/anthropics/rattle), a Rust-like language whose
contracts and proofs are written in AnTT.

- **Highlighting for `.rt` files.** Keywords, strings (raw, byte and C strings), characters,
  lifetimes, numbers with suffixes, nested block comments, doc comments, attributes such as
  `#[total]` and `#![dialect(Rust)]`, macros and `macro_rules!` variables.
- **AnTT inside contracts.** The text in the braces of `requires`, `ensures`, `always`,
  `canceled`, `panics_only_if`, `spec`, `total_if`, `ghost`, `prove!` and an `asm fn`'s
  `for "target"` is highlighted as AnTT. VS Code treats it as an embedded language, so toggling a
  comment on a line of a long clause writes `--`.
- **Highlighting for `.antt` files**, with the grammar that the Rattle repository ships.
- **Language settings** for both: comments, bracket matching, auto-closing pairs (including
  `«»` and `⦃⦄`), indentation, and `///` continuation.
- **Snippets** for Rattle:

| Prefix | Inserts |
|---|---|
| `fnc` | a function with `requires` and `ensures` |
| `tfn`, `npfn` | a `#[total]` or `#[never_panics]` function |
| `req`, `ens`, `ensmut` | a clause; `ensmut` speaks of `.old` and `.new` |
| `totalif`, `panicsif`, `io` | `total_if`, `panics_only_if`, and the `io` clauses |
| `struct`, `structinv`, `enum` | a `#[derive(Drop)]` type; `structinv` has a ghost invariant |
| `impl`, `impltrait`, `model`, `trait` | impls, `impl Model`, a trait with a ghost member |
| `test`, `testc` | a `#[test]`, and one that proves its status |
| `main`, `mainio` | a proved `main`, and an `#[unconfined]` one that may print |
| `ghostuse`, `ghostparam`, `prove` | `ghost { from .. use .. };`, a ghost parameter, `prove! { .. };` |
| `closurec`, `for`, `while` | a closure with clauses, and loops |
| `dialect`, `targets` | `#![dialect(Rust)]`, `#![targets("x86_64-linux")]` |

- **Language server**, if `rattle-lsp` (from `../rattle-lsp`) is on `PATH` or the
  `rattle.server.path` setting names it. It gives syntax errors, an outline, workspace symbols,
  name-based go-to-definition, hover with an item's contract clauses and docs, folding and
  selection ranges. It reads syntax only, so it shows no type errors or proof goals. Without the
  binary the extension starts no server and works as before. It warns only when the setting names
  a file that isn't there.

## Install

```sh
npm install
npm run package                # vsce package, with vscode-languageclient inside
code --install-extension rattle-lang-0.2.0.vsix
(cd ../rattle-lsp && cargo build --release)   # then put target/release/rattle-lsp on PATH
```

It is not on the Marketplace.

## Test

```sh
npm test                                   # scope cases, sample files, and extension.js
node scripts/test-grammar.mjs --corpus     # also every .rt file of ../vendor/rattle (about 45 s)
node scripts/test-grammar.mjs --corpus DIR --verbose
```

The test runs the grammar with `vscode-textmate` and `vscode-oniguruma`, the tokenizer that
VS Code uses. Each case asserts a scope at a place in a line. The sample files, and the corpus run,
check that a file ends with only `source.rattle` open, and that no line that starts an item at
column 0 (`fn`, `pub`, `impl`, `#[`, ..) lies inside a string, a comment or AnTT. The corpus run
also counts lines that start with a clause and open no contract.

## Known gaps

- A clause's `{` has to be on the same line as its word, as it is throughout the corpus.
- `spec`, `always`, `canceled`, `panics_only_if` and `total_if` are names elsewhere, so they are
  clause words only before a `{` and not after words like `if`, `match` or `let`. A few rare
  places, such as `impl<T> always {}`, are still read as clauses.
- Rattle code inside string literals is a string, as it should be. Of the 8,002 corpus files,
  13 keep code in strings, and the item check flags them. The one file that ends inside AnTT,
  `rattle/tests/errors/tests/unread_text.rt`, is malformed on purpose: its `prove! { -- }}` never
  closes for the compiler either.
- `.rt` has no `lemma` keyword, so the ghost snippets are `prove!`, `ghost { from .. use .. };`,
  ghost parameters, fields and members. Lemmas live in `.antt` files, which have no snippets.
- Format strings' `{}` placeholders aren't highlighted.
- The test runs VS Code's tokenizer, but the extension hasn't been loaded in VS Code itself.
  `scripts/test-extension.js` loads `extension.js` with a stub `vscode` module. It checks that
  the extension finds the binary, that a missing one starts nothing, and that an error from the
  client is caught. With that stub, the client throws before it is built. So `LanguageClient` has
  never been constructed, and has never connected to `rattle-lsp`, inside VS Code.

## License

Apache-2.0. The AnTT grammar is upstream's; see NOTICE.
