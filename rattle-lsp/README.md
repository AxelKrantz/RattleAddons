# rattle-lsp

A language server for Rattle (`.rt` files), built on the tree-sitter grammar in
`../tree-sitter-rattle`.

**It only reads syntax.** There is no Rattle compiler here, so the server never resolves names,
infers types or runs the verifier. It works like early rust-analyzer or a ctags-based server: it
parses each file, lists its items, and matches names. It shows no type errors and no proof goals.
Its results are guesses wherever two items share a name.

## Features

- **Syntax errors.** Each `ERROR` or `MISSING` node in the tree becomes a diagnostic whose message
  starts with `syntax error`. An error is clamped to its first line. The list is cleared once the
  file parses clean.
- **Outline** (`textDocument/documentSymbol`). This is hierarchical. It lists mods, structs and
  their fields (including `ghost` invariants), enums and their variants, traits, impls and their
  methods, functions, consts, statics, type aliases, `macro_rules!` and `ghost` items. Items inside
  `extern` blocks are listed too.
- **Workspace symbols** (`workspace/symbol`). These come from an index of every `.rt` file under the
  workspace folders, built at start-up on all cores. An open file is re-indexed on each change.
  Matches are ranked as exact, then prefix, then substring, then subsequence, case-insensitively.
  At most 256 are returned.
- **Go to definition.** This matches by name. On an item's own name, it is that item. Elsewhere
  the server takes the identifier under the cursor and finds the items with that name. For `Tally::new` or `a::max`, it prefers items whose container is
  `Tally`, or that sit in a directory called `a`. Otherwise it prefers the same file. With
  `mod foo;`, it opens `foo.rt` or `foo/mod.rt`. Those are looked for beside `lib.rt`, `main.rt` or
  `mod.rt`, and in a directory named after any other file.
- **Hover.** It shows the item's attributes, its signature and its contract clauses (`requires`,
  `ensures`, `total_if`, `panics_only_if`, ...) in a code block. Its `///` doc comments follow.
  Structs and enums are shown whole, up to 30 lines. For example, hovering `a::max` shows:

  ```rattle
  #[inline]
  #[total]
  pub fn max(x: u8, y: u8) -> u8
      ensures { result ≡ specs.larger x y }
  ```
- **Folding ranges.** It folds braces, multi-line AnTT blocks, block comments, and runs of line
  comments or `use` declarations.
- **Selection ranges.** These step outward through the syntax tree.

Positions are in UTF-16 code units, as LSP requires, so ranges stay right on lines with `≡`, `ℕ`
or `→`. Text sync is full-document.

## Build

Building needs a C compiler. `build.rs` compiles `../tree-sitter-rattle/src/parser.c` and
`scanner.c` at `-O2`, even in debug builds.

```sh
cargo build --release          # target/release/rattle-lsp
```

`rattle-lsp` with no arguments, or with `--stdio`, speaks LSP on stdio. `rattle-lsp index DIR...` indexes directories
once and prints the files, symbols, files with syntax errors and the time taken.

To use it from VS Code, put `rattle-lsp` on `PATH`, or set `rattle.server.path`, in the extension
in `../vscode-rattle`. Any editor with an LSP client can run it too.

## Test

```sh
cargo test                                          # stdio integration tests on tests/fixtures
cargo test --release -- --ignored --nocapture       # smoke test over ../vendor/rattle, about 3 min
```

The integration tests spawn the binary and talk LSP to it. The fixtures are files copied from
upstream Rattle (Apache-2.0, with their headers):

- `separate/a` and `separate/b`, from `rattle/tests/programs/separate`;
- `tracer/src`, from `rattle/tools/tracer/src`, for `mod foo;`;
- `errors/syntax.rt`, from `rattle/tests/errors`.

They cover:

- the outline of `separate/a/src/lib.rt`, with a UTF-16 range;
- hover on `a::max` showing its `ensures`, and docs on `baseline`;
- definition across crates and through `mod`;
- diagnostics appearing and then clearing;
- workspace symbols, including one re-indexed after an edit;
- folding and selection ranges.

The smoke test starts the server on the whole Rattle checkout. Then it opens every `.rt` file and
sends each request on each top-level item.

## Known gaps

- **Names, not meaning.** Definition and hover match names. They do this without scopes, imports,
  types or traits. So a method call `x.score()` finds every `score`, a common name like `new`
  finds many items (at most 50 are returned), and `use` renames are not followed. Local
  variables and parameters are never found. One with an item's name, such as a `count`
  parameter, jumps to and hovers that item instead.
- **Inside contracts.** AnTT text is one opaque node, so names inside `requires { … }` don't resolve,
  and `.antt` files aren't indexed.
- **Macros.** Items that macros generate have no symbols.
- **Other requests.** There are no references, rename, completion, formatting, semantic tokens or
  signature help. Upstream ships a formatter in `rattle/tools/format`.
- **Watched files.** Edits made outside the editor to files that aren't open are not picked up
  until the server restarts.
- **Start-up.** Indexing runs before the first request is answered. That takes about 2.5 s for the
  7,643 files of the Rattle checkout on this machine.
- **Paths.** `#[path = "…"]` on a `mod` is ignored.
