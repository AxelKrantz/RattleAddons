# Rattle for tree-sitter

A tree-sitter grammar for Rattle (`.rt` files), with queries for colors, injections, locals and tags.
It follows Rattle's own grammar in `rattle/compiler/syntax/specs/` (`Grammar.antt` and `Grammar/*`, with `Tokens.antt` and `AnttText.antt` for the lexical rules).
Node names follow tree-sitter-rust wherever Rattle has the same construct.

The text inside a clause's braces is AnTT. It is one `antt_text` node, which `queries/injections.scm` hands to AnTT's grammar (`antt/editors/tree-sitter`, injection name `antt`).
The external scanner ends that text where AnTT would end it: braces in AnTT's `--` and `{- -}` comments, its strings, its `«escaped»` names and its byte literals like `b'}'` don't count.

## Measured parse rate

On 2026-12-18, against upstream `anthropics/rattle` at commit `3237c14`:

```
$ TMPDIR=/private/tmp/… scripts/corpus.sh
excluded:    332 files under errors/ (of 8002 .rt files)
files:       7670
clean:       7670 (no ERROR or MISSING node)
rate:        100.00%
```

- **What is counted.** Every `*.rt` path under `vendor/rattle` is counted. That includes 359 symlinks, each of which resolves to a `.rt` file in the checkout. Without the symlinks, it is 7317 of 7317 files.
- **What is excluded.** Files under a directory named `errors` are left out, by path and not by result. They are `errors_test` cases that the compiler must reject.
- **The excluded files.** Of the 326 regular files there, all but 2 parse clean too. Both of the 2 are syntax errors on purpose: `tests/errors/syntax.rt` and `tests/errors/tests/unread_text.rt`.
- **Other dialects.** `.rs` files in the Rust dialect are out of scope.
- **The script's own check.** It checks the parser's own totals against its file list, so a run that stops early fails instead of counting as clean.

A file that parses clean has no ERROR or MISSING node. That doesn't prove that each node is the one Rattle's parser would build.
Spot checks ran over the whole corpus. Every line that starts a clause (`requires`, `ensures`, `ghost`, `total_if`, ...) outside a macro's rules, a comment or AnTT text became a `contract_clause`, `ghost_block`, `ghost_item` or `ghost_field_declaration`. No `if`, `while`, `match` or `for` head parsed as a struct literal.

## Building

You need Node, a C compiler, and the `tree-sitter` command at 0.25 or later. `npm install` provides one locally.

```sh
npm install
npx tree-sitter generate
npx tree-sitter test
scripts/corpus.sh            # optional: a Rattle checkout, and how many error rows to show
```

The generated parser has ABI 15, which Neovim 0.12 and Helix 25.07 load. The queries use Neovim's capture names.

## What it covers

- **Items.** It covers functions and signatures with their modifiers: `final`, `const`, `async`, `unsafe`, and `safe` and `asm`, which are keywords only before `fn` or `static`. Also covered:
  - structs, enums, traits, impls (with `impl … as Name`, `impl !Trait`), type aliases, consts, statics, modules, `use` trees and `extern crate`;
  - `extern "ABI"` blocks and functions;
  - `macro_rules!` definitions and macro calls;
  - attributes, inner attributes and visibility, including `pub(in path)`.
- **Contracts.** These clauses are covered, each with an optional name:
  - `requires` and `ensures`, with an optional `*`;
  - `always`, `canceled`, `panics_only_if`, `spec` and `total_if`;
  - `ghost name: { … }` and `for "label" { … }`.

  They can stand on functions, trait methods, closures and `async` blocks. So can `ghost { … };` imports, `ghost name: { … } = { … };` members, `ghost` fields, and `prove! { … }`.
- **Generics.** It reads `level L` parameters, `logic L` and `L >= e` predicates, `use<…>` bounds, `for<'a>` binders, and `Fn<m>(…) -> …` bounds.
- **Expressions and patterns.** It reads Rattle's operator levels from `Operators.antt`, and `let` chains in conditions. Also covered:
  - `do { } finally { }`, labeled blocks and loops, const blocks, closures with `move` and `async`;
  - `&raw const|mut` and `&pin mut|const`;
  - `pin` bindings and fields, and numbered fields in struct literals and patterns.
- **Lexical rules.** It covers nested `/* */` comments, and raw strings (`r#"…"#`, `br"…"`, `cr"…"`). It reads `1.` as a float, but not `1..2` or `1.max(2)`, and reads `t.0.1` as two field accesses. Raw names (`r#type`) are covered too.

The contextual words stay usable as names: `let spec = 1`, `pin(x)`, `safe.len()` and so on. As in Rattle's parser, the scanner treats them as keywords only before the token that the grammar's lookahead test names.

### Node names for symbols

`queries/tags.scm` uses these. An LSP or an outline can use them too.

| Construct | Node | Name field |
|---|---|---|
| Function with a body | `function_item` | `name: (identifier)` |
| Function without a body (trait method, `extern` block) | `function_signature_item` | `name: (identifier)` |
| Struct | `struct_item` | `name: (type_identifier)` |
| Enum | `enum_item` | `name: (type_identifier)` |
| Enum variant | `enum_variant` | `name: (identifier)` |
| Trait | `trait_item` | `name: (type_identifier)` |
| Impl | `impl_item` | `type: (_)`, `trait: (_)`, `alias: (identifier)` for `as Name` |
| Type alias | `type_item` | `name: (type_identifier)` |
| Module | `mod_item` | `name: (identifier)`, `body: (declaration_list)` |
| Const | `const_item` | `name: (identifier)` |
| Static | `static_item` | `name: (identifier)` |
| Macro definition | `macro_definition` | `name: (identifier)` |
| Field | `field_declaration` | `name: (field_identifier)` |
| Ghost field (invariant) | `ghost_field_declaration` | `name: (field_identifier)`, `value: (antt_block)` |
| Ghost member | `ghost_item` | `name: (identifier)`, `type:` and `value: (antt_block)` |
| Ghost import | `ghost_block` | `body: (antt_block)` |
| Clause | `contract_clause` | `kind`, optional `name: (identifier)` or `(string_literal)`, `body: (antt_block)` |
| AnTT text | `antt_text`, inside `antt_block` | |

## Known gaps

- **Macros.** The bodies of macro calls and of `macro_rules!` are opaque `token_tree`s, as in tree-sitter-rust. So an item that a macro writes has no symbol.
- **AnTT text.** It is opaque here. Highlighting and structure inside it come from the injected AnTT grammar.
- **Hints.** Hints such as `#[allow(..)]` are read as ordinary `attribute_item`s, wherever an attribute may stand. Rattle's parser drops them from its tree.
- **Stricter than Rattle.** `let` tests (`let_condition`, `let_chain`) are read only as the condition of `if` and `while` and in match guards, joined by `&&`. Rattle's grammar allows a `let` test as any operand, but the corpus uses none elsewhere.
- **Attributes are siblings.** An `attribute_item` is a sibling of the item, field, statement or argument it annotates, as in tree-sitter-rust, not a child of it.
- **Looser than Rattle.** The grammar accepts some text that Rattle rejects. Item modifiers may come in any order and repeat, and attribute arguments are any token tree.
- **Parenthesized types.** Any type in parentheses, such as `(dyn Fn() + Send)` or a bound `(Copy)`, reads as a one-element `tuple_type`, as in tree-sitter-rust.
- **Empty bounds.** In `T: for "label" { … }`, an empty bound list is followed by a `for "…"` clause. The `for` reads as part of the bounds.
- **Byte literals in AnTT.** In AnTT text, a `b'}'` whose `}` would otherwise close the text at its first level is handled. Other uses of more than one character of lookahead follow `AnttText.antt` as closely as one-character lookahead allows.
- **Comparison after `as`.** A `<` after `as Type` reads as generic arguments, as it does in Rattle's parser. `x as u8 < y` needs parentheses there too.
- **Characters outside ASCII.** Outside AnTT text, comments, strings and macro bodies, these are an error, as they are in Rattle.
