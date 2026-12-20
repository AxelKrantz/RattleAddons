# Rattle libraries

Libraries that other ecosystems take for granted, written for Rattle (github.com/anthropics/rattle) in its Rust dialect
(`.rs` files, which Rattle proves safe with no contracts). Chosen and ordered by `../RESEARCH.md`.

**Behaviour tested with rustc; never compiled or verified by the Rattle compiler.** No Rattle compiler can be built on the
machine they were written on. Each one uses only methods that were found in Rattle's library source with no `requires`,
and avoids what `rattle/tests/dialect/README.md` lists as refused, but only a real build will tell.

| Library | What | Tests (`cargo test`) |
|---|---|---|
| [`base64/`](base64/README.md) | Base64, standard and URL-safe, padded or not, strict decoding; hex as `base64::hex` | 12 |
| [`args/`](args/README.md) | Command-line parser: flags, options with values, clusters, `--`, positionals, help text | 20 |
| [`json/`](json/README.md) | JSON `Value` tree: strict RFC 8259 parser with a depth limit, compact and indented printer | 13 |
| [`hash/`](hash/README.md) | SHA-256, CRC-32 (zlib/PNG) and Adler-32, one-shot or incremental | 8 |
| [`semver/`](semver/README.md) | SemVer 2.0.0 versions: parse, print, precedence; Cargo-style requirements (`=`, `>`, `>=`, `<`, `<=`, `^`, `~`, commas) | 10 |

## Layout

Each library is a Bazel package with `BUILD.bazel` (`rattle_library` plus `rattle_test`, as in
`rattle/tests/runner/stack`), its crate root at `src/lib.rs`, and its tests in `src/tests.rs` behind `#[cfg(test)]`,
which is the form `rattle_test` runs. This folder is a Bazel module (`MODULE.bazel`) that points `@rattle` at
`../vendor/rattle/rattle`, as `rattle/tests/outside` does. Once a Rattle toolchain is built there:

```sh
cd libs && bazel test //base64:base64_test //args:args_test //json:json_test //hash:hash_test //semver:semver_test
```

Each package also has a `Cargo.toml` whose library is the same `src/lib.rs`, only so that rustc can test the behaviour:

```sh
cd libs/base64 && CARGO_TARGET_DIR=/tmp/rattle-libs cargo test
```

Cargo uses edition 2024, which is what a `.rs` file gets in Rattle, and the debug profile, so integer overflow panics as
it does in the dialect.

The Bazel files pass analysis: `bazel build --nobuild //...` (Bazel 9.3.1 through bazelisk) configures all 35 targets against upstream 3237c14. Nothing has been built, because that needs the Rattle compiler.
They copy the shapes of `rattle/tests/runner/stack/BUILD.bazel` and `rattle/tests/outside/MODULE.bazel`.

## Verifying the APIs without a compiler

Each README has a table, made by a script, of every method, path call and macro that its crate uses, with where
Rattle's library (`rattle/library`, including `third_party/rust`) defines a function of that name, whether one of those
definitions has a `requires` (which a `.rs` file can't prove), and how many of the corpus's `.rs` files call it the same
way. Names are matched without types, so each flagged or ambiguous row was checked by hand; the README says which.
Uses that aren't calls were checked against the library too: `String == &str` and `&[T] == [U; N]` have loose impls
(`std/src/lang/rust/mixed.rt`, `core/src/lang/rust/impls.rt`), `Vec` reaches slice methods through `DerefSlice`
(`alloc/src/vec.rt:439`), and `std::env::Args` yields `String` (`std/src/env.rt:175`, aborting on non-UTF-8).
