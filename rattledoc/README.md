# rattledoc

rattledoc makes static HTML documentation for Rattle crates, as rustdoc does for Rust.
Each public function's contract clauses (`requires`, `ensures`, `total_if`, `panics_only_if` and the rest) are shown verbatim in a **Contract** block. A struct's `ghost` fields are shown in an **Invariants** block.

It reads `.rt` files with the tree-sitter grammar in `../tree-sitter-rattle`. `build.rs` compiles that grammar into the binary, so the binary needs nothing at run time.

## Use

```sh
cargo build --release
target/release/rattledoc -o doc path/to/crate [path/to/other-crate ...]
open doc/index.html
```

A crate directory has `src/lib.rt` or `src/main.rt`. rattledoc follows `mod x;` to `x.rt` or `x/mod.rt`, the same way Rust does. In a file that isn't a root or a `mod.rt`, it looks in the folder named after the file. It also reads inline `mod x { … }` blocks. When you give several crates, they share one search index.

The output:

- `<crate>/<module>/…/index.html` is one page per public module. Each page has the module's `//!` docs, a summary table, and then every public item with its attributes, signature, contract and Markdown docs. Fields, variants, trait members and impl methods are shown under their item.
- `src/<crate>/<file>.html` is the source of each file read, with line anchors. Each item's **source** link marks its lines.
- `search-index.json` holds `{n: name, p: path, k: kind, u: url, d: summary}` for each entry. `search-index.js` holds the same data as a script, because pages opened from `file://` can't `fetch` the JSON. `search.js` is the search box: press `/` to focus it.

The command prints its counts and its audit (below). It exits with status 2 if the audit finds an item that got no outcome.

## What counts as public

- An item is public if its visibility is exactly `pub`. `pub(crate)`, `pub(super)` and `pub(in …)` aren't public.
- A module gets a page if it and all its parents are `pub`.
- A `pub` item in a private module is shown on the page of the nearest public ancestor, with a note naming the module it was written in. A `pub use` elsewhere usually re-exports such items. rattledoc doesn't resolve re-exports. It lists them verbatim under **Re-exports**.
- Impl blocks go on the page where they are written, or the nearest public ancestor's page. A trait impl shows all of its members. An inherent impl shows only its `pub` methods, and is left out if it has none.
- Trait members are all shown. Struct fields are shown if they are `pub`. The others are counted as "N private members not shown".
- A `macro_rules!` with `#[macro_export]` goes on the crate's root page, as in rustdoc.

## The audit

The audit checks that no item is dropped silently. While rattledoc builds the pages, it gives every item node it meets an outcome: rendered, or skipped with a reason. A separate walk then goes over every node of every file read. It counts each item node and checks that each one either has an outcome or sits inside a function body. It also reports four more things:

- `.rt` files under `src/` that no `mod` reaches;
- `mod x;` declarations whose file is missing;
- `///` lines that document nothing;
- that the number of item nodes marked rendered equals the number written to HTML.

### Results

These results are from `anthropics/rattle` at commit `3237c14`, `library/{core,alloc,std}`, on this arm64 Mac:

| crate | files | pages | items rendered | fields and variants | item nodes in trees | with an outcome | unaccounted | `///` lines (in macro bodies) |
|---|---|---|---|---|---|---|---|---|
| core | 394 | 55 | 5933 | 43 | 9474 | 9474 | 0 | 1464 (55) |
| alloc | 40 | 8 | 870 | 0 | 1223 | 1223 | 0 | 131 (1) |
| std | 336 | 78 | 8287 | 117 | 12779 | 12779 | 0 | 1498 (12) |

- **Output.** The run made 141 module pages, 770 source pages and 11943 search entries. 2658 items have a Contract block and 49 have an Invariants block. It took 1.2 s over all three crates in a release build, as the `time_ms` that rattledoc printed.
- **Files.** All 770 `.rt` files under the three `src/` folders were reached, and none had a parse error.
- **Docs.** Every `///` line outside a macro body is attached to an item, a field or a variant.
- **Skipped.** The skipped items are private items, private `use`s, ghost imports, macros without `#[macro_export]`, and item-level macro calls. The run prints one count for each reason.

## Tests

```sh
cargo test
```

`tests/cli.rs` runs the binary over `tests/fixtures/demo`, a small crate that has every kind of item.

- **What it checks.** The exact Contract block, attributes and doc text of `max`, and the three clauses of `div` (`requires* nonzero`, `total_if`, `panics_only_if`). It also checks:
  - that private and `pub(crate)` items stay out;
  - the struct invariant, and trait and impl members;
  - the module paths for `mod x;` from a non-root file and from inside an inline module;
  - the search index;
  - the exact audit line, which includes one item inside a function body and one file that no `mod` names.
- **Upstream check.** A second test runs over `../vendor/rattle/rattle/tests/programs/separate/a` and checks the contracts of `max` and `best`. If that checkout is missing, the test skips itself.

`tests/browser-check.js` is a manual check in a headless browser. It types into the search box, follows a result and a source link, and checks the highlighted lines:

```sh
PW=/path/to/node_modules/playwright CHROME=/path/to/chrome-headless-shell node tests/browser-check.js "$PWD/doc" /tmp
```

On the std docs it found `core::option::Option::is_some` and followed the result to its anchor. The source link marked the item's line, and the page threw no errors.

## Known gaps

- **Macros.** Items that a macro writes have no docs, since macro bodies are opaque to the grammar. That covers 68 `///` lines in core, alloc and std, and the 523 item-level macro calls those crates make.
- **More than the public API.** "Rendered" covers every `pub` item, including those in private modules that nothing re-exports. In core, 4700 of the 5987 rendered item nodes come from private modules. Such items are marked "Written in the private module …", but rattledoc can't tell which of them are reachable.
- **Re-exports.** They are listed but not resolved. An item is documented where it is written, not where it is re-exported. `#[doc(inline)]`, `#[doc(hidden)]` and `#[cfg]` are ignored, so items behind any `cfg` are all shown.
- **Links and highlighting.** There are no intra-doc links (``[`Foo`]``), no cross-links from types in signatures, and no syntax highlighting in signatures, code blocks or source pages.
- **Impls.** Impls aren't gathered onto their type, as rustdoc does it. They stay with the module where they are written, and the `trait` and `type` of an impl aren't linked.
- **Signatures and contracts.** Both are source text: everything from the item's start to its first clause or body, with indentation trimmed. Comments inside a signature stay in it.
