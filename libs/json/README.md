# json

JSON (RFC 8259) for Rattle, written in the Rust dialect: a strict parser into a `Value` tree, and a printer, compact or
indented. There is no serde-style derive, because Rattle has no proc macros; you match on `Value` or use its accessors.

**Behaviour tested with rustc; never compiled or verified by the Rattle compiler.** No Rattle compiler can be built on the
machine this was written on, so whether Rattle accepts and proves it is unknown until someone builds it.

## API

```rust
pub enum Value { Null, Bool(bool), Number(Number), String(String), Array(Vec<Value>), Object(Vec<(String, Value)>) }

json::parse(text: &str) -> Result<Value, ParseError>           // nesting limit 128, as serde_json
json::parse_with_max_depth(text, max_depth) -> Result<Value, ParseError>
value.to_json() -> String                                      // compact; also `Display`
value.to_json_pretty() -> String                               // 2-space indent, as JSON.stringify(v, null, 2)
value.get("name") / value.at(3)                                // Option<&Value>; `get` finds the last duplicate
value.as_bool() / as_str() / as_f64() / as_i64() / as_u64() / as_number() / as_array() / as_object() / is_null()
Number::from_i64 / from_u64 / from_f64 (None for NaN and infinities) / as_str / as_f64 / as_i64 / as_u64
ParseError { reason: Reason, offset: usize }                   // byte offset; `Display`
```

Design choices:

- **Objects are `Vec<(String, Value)>`**, in document order, duplicates kept. That avoids the dialect's maps, which are
  the "loose" `std::lang::rust` collections (see `rattle/tests/dialect/README.md#comparisons`), and makes printing
  deterministic.
- **A number keeps its text.** Printing gives back the parsed digits exactly (`1.5e999` and 20-digit integers survive),
  and `as_f64`/`as_i64`/`as_u64` parse it on demand. So `Value` equality compares number texts: `1` and `1.0` differ.
- **Strict parsing**: whitespace is only space, tab, LF and CR; no BOM, comments, trailing commas, single quotes, `NaN`,
  leading zeros or `+`; raw control characters in strings are refused; a lone surrogate escape is refused (a `String`
  can't hold one).
- **Printing** escapes `"`, `\` and control characters (`\n` `\r` `\t` `\b` `\f`, else `\u00XX`), and writes everything
  else as UTF-8, `/` included, as Python's `json.dumps(ensure_ascii=False)` does.

## Tests

`cargo test`. 13 tests:

- 5 documents whose compact and indented output must equal Python's `json.dumps` (an independent oracle).
- 75 must-accept and 154 must-refuse cases in the style of [JSONTestSuite](https://github.com/nst/JSONTestSuite)'s
  `y_` and `n_` files, written out inline (structure, numbers, strings, escapes, surrogates, whitespace, BOM, literals).
  Each accepted one must also round-trip through both printers. The invalid-UTF-8 cases of the suite can't be written
  as a `&str`, which is what `parse` takes.
- The suite's `i_` (implementation-defined) cases that apply, pinned to this parser's choices.
- Error reasons and byte offsets.
- Nesting: exactly 128 accepted, 129 refused, for arrays, objects and both mixed; 100,000 unclosed `[`; wide documents
  whose siblings don't add to the depth; other limits.
- 3,000 random trees (strings with quotes, backslashes, control characters, non-ASCII and astral characters; integers
  and fractions) round-trip through both printers.
- 30,000 random texts over JSON's own tokens: never a panic, and whatever parses round-trips.
- Every prefix of a document is refused.
- `Number::from_f64` gives valid JSON that reads back as the same `f64`, for extremes including `5e-324` and `f64::MAX`.

## Rattle APIs relied on

Found and checked as in [`../base64/README.md`](../base64/README.md#rattle-apis-relied-on). Checked by hand:
`<[T]>::get` (`core/src/slice.rt:87`), `str::parse` (`core/src/str/parse.rt:23`, with `FromStr` for `f64`, `i64` and `u64`
in `core/src/str/parse_float.rt` and `parse.rt`), `Result::ok` (`core/src/result.rt:61`), `Formatter::write_str`
(`std/src/fmt/formatter.rt:228`), `String::from_utf8(Vec<u8>)` (`std/src/string.rt:87`), `char::from_u32` and
`char::encode_utf8` (`third_party/rust/core/src/char.rt`) and `f64::is_finite` (`core/src/num/floats.rt`, macro-made)
have no `requires`. `f64` `{}` is `std/src/fmt/float/plain.rt`. Rows marked "(also ours)" are this crate's inherent
methods on its own types (`Value`, `Number`, the private `Reader`).

<!-- api:start -->
| kind | name | defined in (first 3) | requires? | corpus .rs files |
|---|---|---|---|---|
| macro | `assert` | core/src/macros.rt, std/src/macros.rt, third_party/rust/core/src/macros.rt (4) | no | 99 |
| macro | `assert_eq` | core/src/macros.rt, std/src/macros.rt, third_party/rust/core/src/macros.rt (4) | no | 38 |
| macro | `format` | std/src/macros.rt, third_party/rust/std/src/macros.rt (2) | no | 57 |
| macro | `panic` | core/src/macros.rt, std/src/macros.rt, third_party/rust/core/src/macros.rt (4) | no | 5 |
| macro | `vec` | std/src/vec.rt, third_party/rust/std/src/vec.rt (2) | no | 82 |
| macro | `write` | std/src/macros.rt, third_party/rust/std/src/macros.rt (2) | no | 9 |
| method | `array` (also ours) | core/src/alloc/layout.rt, third_party/rust/core/src/alloc/layout.rt (2) | no | 0 |
| method | `as_array` (also ours) | core/src/patterns.rt, core/src/simd/views.rt, core/src/slice/arrays.rt (4) | no | 0 |
| method | `as_bytes` | core/src/panicking.rt, core/src/str.rt, std/src/ffi/c_string.rt (12) | no | 12 |
| method | `as_str` (also ours) | core/src/str/chars.rt, std/src/fmt/pieces.rt, std/src/net/show.rt (8) | no | 13 |
| method | `at` (also ours) | alloc/src/vec.rt, alloc/src/vec/block.rt, core/src/str/parse/radix/wide.rt (11) | in alloc/src/vec.rt, alloc/src/vec/block.rt, core/src/str/parse/radix/wide.rt | 12 |
| method | `below` (also ours) | core/tests/sequences/searches/src/lib.rt, heap/tests/stress/src/main.rt, std/tests/collections/hash/src/main.rt (6) | in core/tests/sequences/searches/src/lib.rt | 3 |
| method | `chars` | core/src/str/chars.rt, third_party/rust/core/src/str/chars.rt (2) | no | 8 |
| method | `clone` | alloc/src/boxed.rt, alloc/src/boxed/slice.rt, alloc/src/boxed/text.rt (70) | no | 62 |
| method | `contains` | core/src/cmp/blocks.rt, core/src/lang/rust/blocks.rt, core/src/lang/rust/bounds.rt (22) | in core/src/cmp/blocks.rt, core/src/lang/rust/blocks.rt | 40 |
| method | `digits` (also ours) | core/src/num/elementary/quarter_turns.rt, core/src/str/parse_float/format.rt, core/tests/sequences/bytes/wide/src/lib.rt (4) | in core/src/num/elementary/quarter_turns.rt, third_party/go/core/src/num/elementary/quarter_turns.rt | 0 |
| method | `encode_utf8` | core/src/char.rt, third_party/rust/core/src/char.rt (2) | no | 0 |
| method | `enter` (also ours) | heap/src/local.rt, std/src/io/shared_stream.rt, std/src/lang/rust/sync/condvar.rt (8) | no | 1 |
| method | `error` (also ours) | std/src/io/buf_writer.rt, std/tests/float_error/src/main.rt, third_party/rand_xoshiro/std/tests/float_error/src/main.rt (4) | no | 11 |
| method | `extend_from_slice` | alloc/src/vec/editing.rt, third_party/rust/alloc/src/vec/editing.rt (2) | no | 3 |
| method | `get` (also ours) | core/src/cell.rt, core/src/cell/once_cell.rt, core/src/cell/plain_cell.rt (45) | in core/src/slot.rt, std/src/collections/linked_list/blocks.rt | 59 |
| method | `is_empty` | alloc/src/vec.rt, alloc/src/vec/gap.rt, core/src/lang/rust/ranges.rt (39) | in heap/src/slots.rt | 36 |
| method | `is_err` | core/src/result.rt (1) | no | 18 |
| method | `is_finite` | core/src/num/floats.rt (1) | no | 0 |
| method | `is_null` (also ours) | core/src/ptr.rt, core/src/ptr/casts.rt (2) | no | 6 |
| method | `is_ok` | core/src/result.rt (1) | no | 22 |
| method | `is_some` | core/src/option.rt, third_party/rust/core/src/option.rt (2) | no | 20 |
| method | `len` | alloc/src/boxed.rt, alloc/src/object/iterators.rt, alloc/src/vec.rt (90) | no | 117 |
| method | `number` (also ours) | core/src/num/nonzero.rt, std/src/signal.rt (2) | no | 3 |
| method | `ok` | core/src/result.rt (1) | no | 21 |
| method | `parse` (also ours) | core/src/str/parse.rt, std/src/net/dns/settings.rt (2) | no | 5 |
| method | `peek` (also ours) | core/src/iter/order.rt, std/src/collections/binary_heap.rt, std/src/collections/btree_set/merge.rt (12) | no | 0 |
| method | `push` | alloc/src/vec.rt, alloc/src/vec/gap.rt, core/tests/threads/ring/src/lib.rt (24) | in alloc/src/vec/gap.rt, heap/src/abandoned/visits.rt, heap/src/vacant.rt | 78 |
| method | `push_str` | std/src/fmt/builders.rt, std/src/fmt/formatter.rt, std/src/string.rt (4) | no | 3 |
| method | `split_at` | core/src/slice.rt, core/src/str.rt (2) | in core/src/slice.rt | 4 |
| method | `string` (also ours) | std/src/fs/path.rt (1) | no | 0 |
| method | `text` (also ours) | core/src/panicking.rt, std/src/shared.rt, third_party/rust/core/src/panicking.rt (3) | no | 7 |
| method | `to_string` | std/src/fmt/pieces.rt, std/src/fs/system.rt, std/src/string.rt (3) | no | 44 |
| method | `to_vec` | std/src/slice.rt, third_party/rust/std/src/slice.rt (2) | no | 17 |
| method | `unwrap` | core/src/num/nonzero.rt, core/src/option.rt, core/src/option/expect.rt (6) | no | 66 |
| method | `unwrap_err` | core/src/option/expect.rt, std/src/rt/expect.rt, third_party/rust/std/src/rt/expect.rt (3) | no | 16 |
| method | `value` (also ours) | std/src/fmt/builders.rt (1) | no | 1 |
| method | `wrapping_add` | core/src/intrinsics.rt, core/src/num/signed/arithmetic.rt, core/src/num/unsigned/arithmetic.rt (6) | no | 10 |
| method | `wrapping_mul` | core/src/intrinsics.rt, core/src/num/signed/arithmetic.rt, core/src/num/unsigned/arithmetic.rt (5) | no | 6 |
| method | `write_str` | std/src/ffi/os_string.rt, std/src/fmt.rt, std/src/fmt/formatter.rt (10) | no | 6 |
| path | `String::from` | std/src/boxed.rt, std/src/string.rt (2) | no | 36 |
| path | `String::from_utf8` | std/src/string.rt (1) | no | 0 |
| path | `String::new` | std/src/string.rt (1) | no | 29 |
| path | `Vec::new` | alloc/src/vec.rt, third_party/rust/alloc/src/vec.rt (2) | no | 49 |
| path | `char::from_u32` | core/src/char.rt, third_party/rust/core/src/char.rt (2) | no | 0 |
<!-- api:end -->

Also used: `#[derive(Clone, Debug, PartialEq, Eq)]` on enums and structs, a struct with a lifetime (`Reader<'a>` holding
`&'a [u8]`), `let digits = &self.bytes[a..b];` (the dialect rewrites it to `get(..).unwrap()`), match guards on `Option<u8>`,
`Value::Bool(true)` as a pattern, `?` on `Result`, recursion (bounded by the nesting limit), and `c as u32` on `char`.

## What might be refused or differ

- **`f64` text.** `Number::from_f64` relies on `{}` never writing an exponent, `inf` or `NaN` for a finite value, as
  rustc's doesn't. Rattle's float printing (`std/src/fmt/float/plain.rt`) has its own proved spec and may lay digits
  out differently; any layout is fine if it is valid JSON, but that is untested. Parsing (`parse::<f64>`) likewise.
- **Recursion and `Drop`.** Parsing, printing and dropping a `Value` recurse once per nesting level. The parse limit
  bounds that for parsed values; the GUIDE notes that deep generic types can abort at run time, which this isn't, but
  stack use is untested under Rattle.
- `assert_eq!` on `Result<Value, ParseError>` in tests needs the derived `Debug`/`PartialEq`, which the dialect gives
  loosely. `impl fmt::Display for Value` calling `f.write_str`.
- Test constants of type `&[&str]` with non-ASCII and control characters in literals (the dialect README allows
  invisible characters in literals, but not ones that override text direction; none are used).
