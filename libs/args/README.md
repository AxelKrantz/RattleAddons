# args

A command-line argument parser for Rattle, written in the Rust dialect: flags, options with values, positional arguments,
a trailing list, and generated help. It is a builder like clap's, but without derive (Rattle has no proc macros) and
without closures or traits of its own.

**Behaviour tested with rustc; never compiled or verified by the Rattle compiler.** No Rattle compiler can be built on the
machine this was written on, so whether Rattle accepts and proves it is unknown until someone builds it.

## API

```rust
let parser = args::Parser::new("copy")
    .about("Copies a file.")
    .flag("verbose", Some('v'), "Print each step")        // --verbose, -v, repeatable (-vvv)
    .option("mode", Some('m'), "MODE", "Permissions")     // --mode X, --mode=X, -m X, -mX, repeatable
    .positional("from", "File to copy")                    // required, filled in order
    .rest("more", "Other files");                          // optional: zero or more after the positionals

match parser.parse_env() {            // or parser.parse(&[String]) without the program's path
    Ok(found) => {
        found.flag("verbose");        // bool
        found.count("verbose");       // usize
        found.value("mode");          // Option<&str>, the last one
        found.values("mode");         // &[String], each one
        found.positional("from");     // &str
        found.rest();                 // &[String]
    }
    Err(args::ArgError::Help) => print!("{}", parser.help()),
    Err(error) => eprintln!("{}", error),
}
```

Rules (getopt's and clap's): `--` ends options; a lone `-` is positional; short flags cluster (`-vf`); an option in a
cluster takes the rest of it (`-vm755`) or the next argument; an option's next argument is its value even if it starts
with `-`; `--flag=x` is an error; `-m=7` gives `=7`, as getopt does. Unless the program declares `help` (or `-h`), `--help`
and `-h` return `Err(ArgError::Help)`. Asking `Matches` for a name that wasn't declared, or declaring a name twice, panics,
as clap does in debug builds. Errors: `UnknownOption`, `MissingValue`, `UnexpectedValue`, `MissingArgument`,
`UnexpectedArgument`, each with the text as written, and a `Display`.

Not supported: subcommands, default values (use `value(..).unwrap_or(..)`), typed values (parse the `&str`), environment
variable fallbacks, abbreviations of long names, and non-UTF-8 arguments (`parse_env` uses `std::env::args`, whose `Iterator` impl at `std/src/env.rt:175` yields `String` and aborts on a non-UTF-8 argument). `parse_env` itself has no test: it only collects `args()` minus the first and calls `parse`.

## Tests

`cargo test`. 20 tests: each value form, clusters, counts, repeats, `--`, `-`, the trailing list, every error, help
requests and their override, non-ASCII short options, empty and space-holding arguments, the exact help text, the three panics (`#[should_panic]`), and 3,000
random argument lists built from known pieces, checked against what the pieces say.

## Rattle APIs relied on

Found and checked as in [`../base64/README.md`](../base64/README.md#rattle-apis-relied-on). Checked by hand: `str::contains`
and `str::strip_prefix`/`split_once`/`starts_with` take a `Pattern`, and Rattle has `impl Pattern for char` and `for &str`
(`core/src/str/pattern.rt`); `str::split_at` (`core/src/str.rt:146`) has only `ensures` and `panics_only_if`;
`Iterator::count` (`core/src/iter/iterator.rt:609`), `<[T]>::last` (`core/src/slice/ends.rt:27`) and `str`/`String`
`is_empty` have no `requires`. Rows marked "(also ours)" are this crate's inherent methods on its own types.

<!-- api:start -->
| kind | name | defined in (first 3) | requires? | corpus .rs files |
|---|---|---|---|---|
| macro | `assert` | core/src/macros.rt, std/src/macros.rt, third_party/rust/core/src/macros.rt (4) | no | 99 |
| macro | `assert_eq` | core/src/macros.rt, std/src/macros.rt, third_party/rust/core/src/macros.rt (4) | no | 38 |
| macro | `format` | std/src/macros.rt, third_party/rust/std/src/macros.rt (2) | no | 57 |
| macro | `panic` | core/src/macros.rt, std/src/macros.rt, third_party/rust/core/src/macros.rt (4) | no | 5 |
| macro | `write` | std/src/macros.rt, third_party/rust/std/src/macros.rt (2) | no | 9 |
| method | `as_slice` | alloc/src/vec.rt, alloc/src/vec/block.rt, alloc/src/vec/drain.rt (16) | no | 10 |
| method | `as_str` | core/src/str/chars.rt, std/src/fmt/pieces.rt, std/src/net/show.rt (8) | no | 13 |
| method | `char_indices` | core/src/str/chars.rt, third_party/rust/core/src/str/chars.rt (2) | no | 1 |
| method | `chars` | core/src/str/chars.rt, third_party/rust/core/src/str/chars.rt (2) | no | 8 |
| method | `clone` | alloc/src/boxed.rt, alloc/src/boxed/slice.rt, alloc/src/boxed/text.rt (70) | no | 62 |
| method | `contains` | core/src/cmp/blocks.rt, core/src/lang/rust/blocks.rt, core/src/lang/rust/bounds.rt (22) | in core/src/cmp/blocks.rt, core/src/lang/rust/blocks.rt | 40 |
| method | `count` (also ours) | alloc/src/vec/drain.rt, alloc/src/vec/into_iter.rt, core/src/array/iter.rt (40) | in core/tests/operators/src/operating.rt, heap/src/lent.rt | 29 |
| method | `flag` (also ours) | std/src/net/socket/options.rt, third_party/rust/std/src/net/socket/options.rt (2) | no | 0 |
| method | `index_of` (also ours) | std/src/collections/btree_map/position.rt (1) | in std/src/collections/btree_map/position.rt | 0 |
| method | `is_empty` | alloc/src/vec.rt, alloc/src/vec/gap.rt, core/src/lang/rust/ranges.rt (39) | in heap/src/slots.rt | 36 |
| method | `is_none` | core/src/option.rt, std/src/collections/hash_table/block.rt, std/src/collections/hash_table/headed.rt (4) | no | 22 |
| method | `is_ok` | core/src/result.rt (1) | no | 22 |
| method | `is_some` | core/src/option.rt, third_party/rust/core/src/option.rt (2) | no | 20 |
| method | `iter` | core/src/option/iter.rt, core/src/slice/iter.rt, std/src/collections/binary_heap.rt (30) | no | 77 |
| method | `last` | core/src/iter/ending.rt, core/src/iter/iterator.rt, core/src/iter/sources.rt (24) | in std/src/collections/btree_map/position.rt | 8 |
| method | `len` | alloc/src/boxed.rt, alloc/src/object/iterators.rt, alloc/src/vec.rt (90) | no | 117 |
| method | `len_utf8` | core/src/char.rt, third_party/rust/core/src/char.rt (2) | no | 0 |
| method | `option` (also ours) | std/tests/collections/hash/src/main.rt (1) | no | 0 |
| method | `parse` (also ours) | core/src/str/parse.rt, std/src/net/dns/settings.rt (2) | no | 5 |
| method | `push` | alloc/src/vec.rt, alloc/src/vec/gap.rt, core/tests/threads/ring/src/lib.rt (24) | in alloc/src/vec/gap.rt, heap/src/abandoned/visits.rt, heap/src/vacant.rt | 78 |
| method | `push_str` | std/src/fmt/builders.rt, std/src/fmt/formatter.rt, std/src/string.rt (4) | no | 3 |
| method | `rest` (also ours) | core/src/str/split.rt, core/tests/operators/src/called.rt, core/tests/sequences/fitting/src/lib.rt (5) | no | 0 |
| method | `split_at` | core/src/slice.rt, core/src/str.rt (2) | in core/src/slice.rt | 4 |
| method | `split_once` | core/src/str/search.rt (1) | no | 5 |
| method | `split_whitespace` | core/src/str/split.rt, third_party/rust/core/src/str/split.rt (2) | no | 2 |
| method | `starts_with` | core/src/lang/rust/slices.rt, core/src/slice/search.rt, core/src/str/search.rt (5) | no | 12 |
| method | `strip_prefix` | core/src/lang/rust/slices.rt, core/src/slice/parts.rt, core/src/str/search.rt (6) | no | 7 |
| method | `to_string` | std/src/fmt/pieces.rt, std/src/fs/system.rt, std/src/string.rt (3) | no | 44 |
| method | `unwrap` | core/src/num/nonzero.rt, core/src/option.rt, core/src/option/expect.rt (6) | no | 66 |
| method | `value` (also ours) | std/src/fmt/builders.rt (1) | no | 1 |
| method | `values` (also ours) | core/src/slice/slots.rt, std/src/collections/btree_map.rt, std/src/collections/btree_map/iter.rt (11) | in core/src/slice/slots.rt | 10 |
| method | `wrapping_add` | core/src/intrinsics.rt, core/src/num/signed/arithmetic.rt, core/src/num/unsigned/arithmetic.rt (6) | no | 10 |
| method | `wrapping_mul` | core/src/intrinsics.rt, core/src/num/signed/arithmetic.rt, core/src/num/unsigned/arithmetic.rt (5) | no | 6 |
| path | `String::new` (also ours) | std/src/string.rt (1) | no | 29 |
| path | `Vec::new` (also ours) | alloc/src/vec.rt, third_party/rust/alloc/src/vec.rt (2) | no | 49 |
| path | `env::args` | std/src/env.rt (1) | no | 2 |
<!-- api:end -->

Also used: `#[derive(Clone, Debug, PartialEq, Eq)]`, `match self` on a `&ArgError` (default binding modes), `if let ..
= &self.field`, builder methods that take `mut self`, `for (offset, c) in text.char_indices()` with `break`, and
`Option<char>` compared with `==`.

## What might be refused

- `std::env::args()` in `parse_env`: Rattle's `args` has an `ensures` about the environment. Calling it from a `.rs`
  crate is unconfined, which the dialect README says a `.rs` root is, so it should be fine, but a confined crate that
  depends on this one may be unable to call `parse_env`. `parse` alone needs no IO.
- `panic!` with a format string in a builder method. Panics abort in the dialect, which is the intent.
- `#[should_panic]` tests: supported by `rattle_test` (`rattle/tests/runner/README.md`).
- Comparing `found.values(..)` (`&[String]`) with an array of `String` in tests, and `String == &str` through `as_str()`.
- `#[cfg(test)] mod tests;` to a separate `src/tests.rs`, as in `../base64`.
