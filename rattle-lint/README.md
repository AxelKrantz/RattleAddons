# rattle-lint

A syntax-level linter for Rattle (`.rt` files), built on the tree-sitter grammar in `../tree-sitter-rattle`.

Rattle itself has no lints: its dialect README says that `allow`, `deny` and the like are erased. This tool adds a few. It reads only syntax and never resolves names or types, so each lint is defined by what it can see in the text. Each definition below is the exact rule, and each corpus number was measured against that rule.

## Use

```sh
CARGO_TARGET_DIR=... cargo build --release
rattle-lint [--lint NAME=allow|warn]... [--json] [--list] PATHS...
```

- **Paths.** A directory is searched for `.rt` files. A file given by name is linted whatever its extension, and a `.rs` file counts as the Rust dialect. A file reached twice through a symlink is linted once.
- **Output.** Each warning prints as `file:line:col: warning[name]: message`. The levels are named `warn` and `allow`, but a warning prints as `warning`, as rustc prints it. Lines and columns are 1-based, and columns count characters. `--json` prints an array of `{file, line, column, end_line, end_column, level, lint, message}` instead.
- **Levels.** `--lint NAME=warn` turns a lint on and `--lint NAME=allow` turns it off. `--lint all=warn` sets every lint. `--list` shows each lint and its default.
- **Exit codes.** It exits 1 if anything warned and 0 if not. A usage error exits 2.
- **Suppression.** A `// rattle-lint: allow(name, other)` comment silences those lints on the next line. For an item, the comment can also stand right above the item's first attribute or doc comment.
- **Syntax errors.** A file with a syntax error is still linted, and the summary on stderr counts such files.

## Lints

| Lint | Default | Definition |
|---|---|---|
| `leftover_macro` | warn | A call of `todo!`, `unimplemented!` or `dbg!`, by its last path segment, outside `macro_rules!`. It includes calls written inside another macro's arguments, such as `println!("{:?}", dbg!(x))`. |
| `empty_clause` | warn | A contract clause (`requires`, `ensures`, `panics_only_if`, ...) with nothing between its braces, on a fn, a closure or an `async` block. `{ ⊤ }` is not flagged, since `panics_only_if { ⊤ }` and `always io { ⊤ }` mean something. |
| `empty_test` | warn | A `#[test]` fn with no return type, no clause and no `#[should_panic]`, whose body holds no call, macro call or `prove!`. A test that calls a helper counts as checking something, because a helper such as `check(..)` usually asserts, and a test with a result fails on an `Err`. |
| `print_in_library` | allow | A call of `print!`, `println!`, `eprint!` or `eprintln!` in a library crate, outside test code. |
| `missing_docs` | allow | An item written with a bare `pub` in a library crate with no outer doc comment (`///`, `/** */` or `#[doc ..]`). The items checked are fns (with and without a body), structs, enums, traits, type aliases, consts, statics and inline modules. An inline module may document itself with `//!`. The lint skips `pub use`, `mod x;` (whose docs are in its own file), trait impls, items inside a private inline module, and test code. |
| `uncontracted_pub_fn` | allow | A `pub fn` with a body in plain Rattle that has no clause and no `#[total]`, `#[never_panics]` or `#[unconfined]`. It also needs no crate default: either the crate root has no `#![total]` or `#![never_panics]`, or the fn has `#[partial]`. The lint skips `main`, test code, trait impls (which can't add clauses), and the Rust dialect. Such a fn is proved only safe. |
| `todo_comment` | allow | A comment, including a doc comment, holding `TODO`, `FIXME` or `XXX` as a whole word. A letter, a digit or `_` next to it makes it part of a longer word, so `__builtin_XXX_inline` is not flagged. |

These terms come from the file's place in its crate:

- **Library crate.** The nearest folder named `src` above the file holds `lib.rt` or `lib.rs`. A `src/main.*` root makes a binary. For a file outside any `src/` folder, the crate is never taken as a library. The file is taken as its own root, unless a file beside it declares `mod <its name>;`. That is how a root that Bazel names reaches its modules. Then each such file passes on its dialect, its `#![total]` or `#![never_panics]`, and its `#[cfg(test)]`. If they differ, the Rust dialect wins, which keeps the plain-Rattle lint quiet.
- **Rust dialect.** The dialect is read from the crate root and each module file between the root and this file (`a.rt` or `a/mod.rt`, then `a/b.rt`, ...), and then the file's own inner attributes and those of its inline modules. A `#![dialect(Rust)]` or `#![dialect(Rattle)]` holds until a module below changes it. A `.rs` file is in the dialect itself, but its `.rt` submodules are plain Rattle, as the dialect README says.
- **Test code.** It is a `#[test]` fn, an item under `#[cfg(test)]`, or a module file that its parent declares as `#[cfg(test)] mod name;`.

A candidate lint was dropped: "Rust-dialect idioms in a plain file". Submodules inherit the dialect, so the lint can't tell such a file apart from a dialect file without the crate's module tree. That is more than syntax can give reliably.

`test_without_assert`, the first version of `empty_test`, was rewritten. It took any test with no `assert*!`, `panic!`, `unreachable!` or `prove!` as checking nothing. It hit 296 tests in the corpus. In a random sample of 6, every hit was a false positive, each a test that calls a helper that asserts (`gives(..)`, `check(..)`, `faults(..)`) or uses `.expect(..)`. A scan by brace matching found only 4 of the 296 bodies with no call at all. So nearly every hit called something that may check.

## Testing

`cargo test` runs 10 unit tests and 4 command-line tests, and all of them pass. `cargo clippy --all-targets` gives no warnings.

- **The unit tests.** Each lint has positive and negative fixtures. They cover macros inside macro arguments, `$crate::dbg!` in `macro_rules!`, `a != b` and `x!y`, and closures' clauses. They also cover inline modules that change the dialect, crate defaults with `#[partial]`, `#![total(derives)]`, doc comments with attributes and comments between them, suppression in both places, and character columns after non-ASCII text. Broken input runs without a panic.
- **The command-line tests.** These build small crates in a scratch folder. They check dialect inheritance across files (`a.rt`, `a/inner.rt` and `b/mod.rt`, which switches back to Rattle), a `#[cfg(test)] mod t;` file, a `#![total]` binary root, and a file outside `src/`. They check a `#[cfg(test)] mod a;` with a nested `a/inner.rt` under a plain-Rattle library root, and a root beside its module outside `src/` (`runs.rt` with `mod outer;`). They also check the output format, `--json`, `--lint`, `all=` and exit codes 0, 1 and 2.

### The corpus

The corpus is upstream `anthropics/rattle` at `3237c14`, in `vendor/rattle`. It has 8002 `.rt` paths. 359 of them are symlinks, so there are 7643 distinct files, and that count includes the 326 `errors/` test cases. All lints were enabled with `--lint all=warn`. On 2026-12-18, on an 8-core arm64 Mac, a run took 3.3–4.4 s wall time over several runs. There were no panics, and the 2 files with syntax errors are the 2 deliberate ones that the grammar's README names.

At the default levels, the corpus gives 5 warnings: 4 `empty_test` and 1 `leftover_macro`.

**Method.** For each lint, the hits were sampled at random with a fixed seed: 30 hits for lints with more than 30, and every hit otherwise. Each sampled hit was read in its source and classified against the definition above. For the lints that depend on crate facts, the check went further:
- The nearest `BUILD.bazel` was read.
- The crate root and each module file between it and the hit were checked for `#![dialect]`, `#![total]` and `#![never_panics]`.
- The two files with no `src/` root were traced to the scripts that compile them: `refused_names.rt` is compiled as plain Rattle, and `reference/tests/helpers/base.rt` sits under programs that are none of them in the dialect.

| Lint | Default | Corpus hits | Checked | False positives | FP rate |
|---|---|---|---|---|---|
| `leftover_macro` | warn | 1 | 1 (all) | 0 | 0/1 |
| `empty_clause` | warn | 0 | — | — | no corpus evidence, unit tests only |
| `empty_test` | warn | 4 | 4 (all) | 0 | 0/4 |
| `print_in_library` | allow | 12 | 12 (all) | 0 | 0/12 |
| `missing_docs` | allow | 14,447 | 30 sampled, plus a line scan of all | 0 | 0/30 |
| `uncontracted_pub_fn` | allow | 2,704 | 30 sampled, plus every hit outside `src/` | 0 | 0/30 |
| `todo_comment` | allow | 18 | 18 (all) | 0 | 0/18 |

- **Two kinds of correct.** A true positive matches the definition. It isn't always worth fixing. All 4 `empty_test` hits are deliberate fixtures: two compile-error cases under `tests/errors/`, a runner test that must pass, and a runner test that must time out (`loop {}`). The 1 `leftover_macro` hit tests `dbg!` itself.
- **The corpus is clean code.** There is no `todo!` or `unimplemented!` and no empty clause in the corpus. So those parts of `leftover_macro`, and all of `empty_clause`, are tested only by the unit tests.
- **The full scan for `missing_docs`.** A separate line scan checked all 14,447 hits. From each hit it walked up over attributes, comments and blank lines, and it found no `///`, `/**` or `#[doc` above any of them.
- **The crates behind `missing_docs`.** For 14,280 of the hits, the nearest `BUILD.bazel` has a `rattle_library`. The other 167 are in `samples/*/src/lib.rt` and `statements/tests/cases/**/src/lib.rt`. These are crates that test programs build from their `lib.rt` root.
- **Two fixes before the final numbers.** The table counts the run after both.
  - **Test-only module files.** The first full run counted files declared by `#[cfg(test)] mod name;` as library code. That gave 93 more `missing_docs` hits and 1 more `print_in_library` hit, all false positives under the definition. The context now follows those declarations. A cross-check resolved all 151 such declarations in the corpus to their files and subfolders, and found no `missing_docs`, `print_in_library` or `uncontracted_pub_fn` hit left inside them. `uncontracted_pub_fn` didn't change with this fix, because all 11 of the affected files are in crates whose root says `#![dialect(Rust)]`.
  - **Roots beside their modules.** Every `uncontracted_pub_fn` hit in a file with no `src/` root was checked: 143 hits in 32 files. The check looked for a file in the same or the parent folder that declares it with `mod`. Three hits were false positives. They were in `bazel/harness/protocol.rt`, `collisions/programs/outer.rt` and `std/tests/system/dns/replies.rt`, each a module of a `#![dialect(Rust)]` file beside it, and none was in the sample. After the fix the count is 2,704, and none of the remaining 140 such hits has a `#![dialect]`, `#![total]` or `#![never_panics]` in its file or in the files that declare it.
- **The samples.** The `missing_docs` sample was drawn from the final list, as was the `uncontracted_pub_fn` sample, which was drawn again after the second fix. Each of the 30 was checked against its root and parent modules. One root has `#![total(derives)]`, which by the reference covers no hand-written body, and the hits under `#[partial]` are true positives as defined. The per-hit `BUILD.bazel` reads were done on the first `missing_docs` sample, so the final `missing_docs` figures rest mainly on the two full scans.

## Gaps

- **Crate roots are guessed.** Bazel's `root =` can name any file. A crate whose root isn't `src/lib.*` or `src/main.*` is seen as having none. Then the library lints don't fire, and a dialect or `#![total]` set in that root is missed. Likewise for `#[path = ".."]` modules.
- **Symlinks.** Each of the 359 linked files is linted once, under whichever path sorts first, so its crate context comes from that path.
- **`missing_docs` doesn't check reachability.** A `pub` item in a private out-of-line module (`mod a;` with `pub fn` inside `a.rt`) is still flagged. Fields and enum variants aren't checked.
- **`#[partial]` is taken to cancel `#![never_panics]` as well as `#![total]`.** The reference only says that it cancels `#![total]`.
- **Items written by macros are invisible,** since macro bodies are token trees to the grammar.
- **`empty_test` is narrow on purpose.** It can't tell whether a helper asserts, so any call counts as a check.

## Later: in rattle-lsp

The lints are one function, `lint::lint(text, tree, Context) -> Vec<Diagnostic>`, over the same tree-sitter tree that `rattle-lsp` already parses. So `rattle-lsp` could publish them as warnings beside its syntax errors. It would need only `Crates::context` from `main.rs`, which reads the crate root and the parent module files. That is not done here.
