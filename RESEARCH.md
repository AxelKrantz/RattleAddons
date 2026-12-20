# Addons for Rattle: what traditional ecosystems rely on, and what Rattle lacks

Upstream: `vendor/rattle` (github.com/anthropics/rattle @ 3237c14). Paths below are relative to `vendor/rattle/`.
Checked 2026-12-18.

## How we measured "most important"

- **VS Code installs** (Marketplace `extensionquery` API, 2026-12-18). Python 249.7M, Pylance 216.2M,
  Prettier 73.6M, ESLint 54.4M, CodeLLDB 11.3M, Error Lens 10.5M, rust-analyzer 7.0M, Even Better TOML 5.2M.
  For comparison, the closest verified-language peer, Lean 4, has 0.23M.
  In every language, the top extensions are the language server, then the formatter or linter, then the debugger.
- **crates.io all-time downloads** (API, `sort=downloads`). hashbrown, syn, getrandom, bitflags, rand, base64,
  indexmap, thiserror, itertools, memchr, serde, regex, itoa, serde_json, log, once_cell, smallvec, digest, ryu.
  Raw downloads are inflated by transitive dependencies. Direct use is better measured by how many crates depend on each one
  ([lib.rs/stats](https://lib.rs/stats)): thiserror, serde_json, log, tracing, tokio, anyhow, clap, toml, tempfile, nom.
- **PyPI** ([hugovk top-pypi-packages](https://hugovk.dev/top-pypi-packages/), 2026-12-01). The top 40 includes boto3, packaging, certifi, requests, cryptography,
  pyyaml, python-dateutil, pygments, pydantic, numpy, click, pytest, httpx, protobuf, python-dotenv and pyjwt.
- **npm last-week downloads** (api.npmjs.org). semver, minimatch, debug, commander, chalk, glob, zod, ws, typescript, yargs,
  uuid, dotenv, eslint, lodash, prettier.

Across all three registries, the same library categories recur: serialization (JSON, TOML or YAML), arg parsing, regex,
base64 or hex, hashing and crypto, random numbers, date and time, logging and tracing, error helpers, semver, glob,
and HTTP. On the tooling side, the recurring categories are the LSP, syntax highlighting, formatter, linter, debugger, test runner, docs, package manager and scaffolding.

## 1. Category table

| Category | Rust / Python / JS leaders | Rattle has it? (evidence) | Priority |
|---|---|---|---|
| Syntax highlighting (TextMate) | rust-lang grammar / MagicPython / built-in | **No** for `.rt`. AnTT only (`antt/editors/antt.tmLanguage.json`, scope `source.antt`) | P0 |
| tree-sitter grammar | tree-sitter-rust / -python / -javascript | **No** for `.rt`. AnTT only (`antt/editors/tree-sitter`). Its README says it "reads one term alone, as in a clause of Rattle", so it can be injected into contracts | P0 |
| VS Code extension | rust-analyzer 7.0M / Python 249.7M / ESLint 54.4M | **No.** No `package.json` or extension anywhere | P0 |
| Language server | rust-analyzer / Pylance / tsserver | **AnTT only** (`antt/crates/antt-lsp`, `antt-ide`). Nothing serves `.rt` | P0 (syntactic first) |
| Formatter | rustfmt / black, ruff / Prettier | **Yes**: `rattle/tools/format`, proved token-preserving. It needs the compiler, and there is no editor hook | Hook it into the extension later |
| Linter | Clippy / ruff, pylint / ESLint | **No** `.rt` linter. The prover covers safety. `antt/tools/tidy` handles AnTT only. `rattle/tests/rules` tests which proofs a build would run, and is not a linter | P2 (style and contract-hygiene lints) |
| Test runner | cargo test / pytest / jest | **Yes**: `#[test]` plus `rattle_test` (`rattle/tests/runner/README.md`) | — |
| Property and random testing | proptest / hypothesis / fast-check | **Partly**: `rattle/tests/random` generates programs to test the compiler, and is no user library | P3 |
| Debugger (DAP) | CodeLLDB 11.3M / debugpy / js-debug | **No**. GUIDE "What is missing": "no line or unwind tables" | Blocked (needs compiler work) |
| Profiler and tracing | perf, flamegraph / py-spy / Chrome devtools | **Yes**: `rattle/tools/{profile,frames,tracer}`, with Trace Event JSON output | — |
| Doc generator | rustdoc / Sphinx, pdoc / TypeDoc | **No**. The library has 3,576 `///` and 1,315 `//!` lines, but no tool renders them | P1 |
| Package manager and registry | cargo + crates.io / pip + PyPI / npm | **No**. GUIDE says "We also don't have … a package manager". The build is Bazel only (`rattle/tests/outside`) | P3 (big; Bazel modules are the workaround) |
| Project scaffolding | `cargo new` / cookiecutter / `npm init` | **No**. `rattle/tests/outside` is the only template | P1 (`rattle-new/` in progress) |
| Manifest / TOML support | Even Better TOML 5.2M / tomlkit / — | n/a. Rattle uses `BUILD.bazel` + `MODULE.bazel`, where existing Starlark extensions apply | Skip |
| REPL / playground | evcxr, play.rust-lang.org / python REPL / node | **No**. `rattle interpret MIR` exists, but needs the compiler | Blocked here |
| CI templates | actions-rs / setup-python / setup-node | **No**. A bootstrap takes 4–6 h and needs 32 GiB on x86-64 | P3; can't test here |
| Snippets | rust snippets / Python snippets / ES7 snippets | **No** | P1 (cheap, ships in the extension) |
| Agent skill | — | **Yes**: `skills/rattle/SKILL.md`, `skills/antt` | — |

Library categories. Everything in `rattle/library/std/src` is proved safe. Rows marked "port" have a crate in `rattle/library/third_party`.

| Category | Rust / Python / JS leaders | Rattle has it? (evidence) | Priority |
|---|---|---|---|
| Hash maps, ordered maps, deques | hashbrown, indexmap / dict / Map | **Yes**: `std/src/collections` (hashbrown and indexmap ports) | — |
| Iterator helpers, once-cell | itertools, once_cell / itertools / lodash | **Yes**: ports in `library/third_party` | — |
| Random numbers | rand, getrandom / random / uuid | **Partly**: `RandomState` and a xoshiro port. There is no public `rand`-style API | P2 |
| Date and time | chrono / dateutil / date-fns | **Partly**: `std/src/time/{instant,system,clock}.rt`. There is no calendar or formatting | P2 |
| CLI args | clap / argparse, click / commander, yargs | **Partly**: `std::env::args()` only (`std/src/env.rt:41`) | P1 |
| JSON | serde_json / json / built-in | **No**. `rattle/third_party/serde_json` is only a license for test snippets (NOTICE line 365), and there are no proc macros, so no serde derive | P1 |
| base64 / hex | base64 / base64 / Buffer | **No**. NOTICE line 384 mentions "our ports" of base64, hex, regex and sha2, but none is in this tree | P1 |
| Hashing and checksums | sha2, crc32fast / hashlib / crypto | **Partly**: SipHash (`core/src/hash/sip.rt`), Adler-32 in `examples/zlib`, and SHA-256 only as an interpreter denotation (`compiler/interpreter/src/denotation/sha256.rt`) | P1 |
| Regex / glob | regex / re, fnmatch / minimatch | **No** | P2 |
| Logging | log, tracing / logging / debug | **No** | P2 |
| Error helpers | thiserror, anyhow / — / — | **No** proc macros, so it would be written with `macro_rules` | P3 |
| Semver, TOML, INI | semver, toml / packaging, tomllib / semver | **No** | P3 |
| HTTP client and server | reqwest, hyper / requests, httpx / axios, express | **No**. `std/src/net` has TCP, UDP and DNS, but there is no TLS and processes can't be spawned | P3 (plain HTTP/1.1 only) |
| Compression | flate2 / zlib / zlib | **Example only**: `rattle/examples/zlib` (verified inflate and deflate). It is not packaged as a library | P2 (packaging) |

## 2. Ranked build list

### (a) Tooling we can build and test WITHOUT the compiler (on this arm64 Mac)

The test corpus is the 8,002 `.rt` files under `rattle/`.

1. **tree-sitter-rattle**: start from tree-sitter-rust, since `.rs` dialect files are valid Rattle, then add `requires`/`ensures`/`invariant` clauses,
   `ghost`, `spec`, `#[total]`, named impls (`impl Ord for P as ByX`) and `asm fn`. Inject AnTT's grammar into clause bodies and `prove!`.
   *Test:* the share of corpus files that parse with no ERROR or MISSING node (target ≥ 99%), plus `tree-sitter test` cases. *(in progress)*
2. **TextMate grammar + VS Code extension** (`vscode-rattle/`): highlighting, embedded AnTT (reuse `source.antt`),
   brackets and comments config, and snippets. *Test:* `vsce package` and vscode-tmgrammar-test snapshot tests over samples. *(in progress)*
3. **Syntactic LSP** on tree-sitter: document symbols and outline, folding, go-to-definition and references within a crate
   (via `mod`/`use` paths), hover that shows a function's contracts, and diagnostics for parse errors only.
   *Test:* LSP fixture tests over corpus crates such as `rattle/tests/programs/vec`. Proof diagnostics would need the compiler.
4. **Editor configs** for Neovim (nvim-treesitter queries), Helix (`languages.toml`) and Zed. Plain query and config files.
   *Test:* `tree-sitter query` over the corpus, with no query errors.
5. **Doc extractor** (`rattle-doc`): renders `///` and `//!` together with signatures *and contracts* to HTML or Markdown, which
   rustdoc can't show. *Test:* run it over `rattle/library/{core,std}`, check that every `pub fn` appears, and snapshot the output.
6. **Project scaffolder** (`rattle-new/`): emits `MODULE.bazel`, `BUILD.bazel`, `src/`, `specs/` and `proofs/`, following
   `rattle/tests/outside` and the GUIDE layout. *Test:* compare the output's structure with `tests/outside`. Whether it builds can't be verified here. *(in progress)*
7. **Syntactic linter** as tree-sitter queries, for example a `pub fn` without a contract in a `#![total]` crate, `unsafe` without a
   `requires`, or a TODO in `proofs/`. *Test:* run the queries over the corpus and hand-check a sample of hits.
8. **CI template** (GitHub Actions, x86-64 Linux, a large runner) that runs `bazel test`. It can be written but not tested here, so it is low priority.

Blocked on the compiler: the debugger/DAP (there is no debug info at all), semantic LSP and proof diagnostics,
format-on-save (the formatter is itself a Rattle program), the REPL and playground, and a package registry.

### (b) Rattle libraries (need the compiler to build and verify; write against std's APIs)

The order weighs registry rank against how well a functional spec fits:

1. **base64 / hex**: the top 10 on crates.io. Its spec is short (decode ∘ encode = id), which makes it an ideal first verified crate.
2. **JSON** (parse and print to a `Value` tree; no derive, since there are no proc macros): serde_json is #2 by dependents.
   Spec: the parser accepts the RFC 8259 grammar, and print∘parse round-trips.
3. **CLI arg parser** (a builder API over `std::env::args`, like clap/bpaf without derive): clap is #7 by dependents.
4. **SHA-256 + CRC32 + Adler-32 as a library**: the SHA-256 denotation already exists in AnTT (`logic/semantics/denotation/src/Sha256.antt`).
5. **rand-style API** over the existing xoshiro port, seeded through the existing `getrandom` syscall (`std/src/os/linux.rt:2584`, which has a contract).
6. **Logging facade** (`log`-like macros plus a stderr backend).
7. **Date and time** (civil calendar from `SystemTime`, RFC 3339 format and parse): its proofs are pure arithmetic.
8. **Glob and simple regex** (Thompson NFA): the spec is a regex denotation, which takes more proof effort.
9. **Semver, TOML, packaged zlib, HTTP/1.1 over `std::net::tcp`** (no TLS).

## Sources

- Rattle repo: `README.md`, `rattle/README.md`, `rattle/docs/GUIDE.md` (§What is missing), `rattle/docs/MACROS.md`,
  `rattle/NOTICE`, `rattle/tools/*/README.md`, `rattle/tests/runner/README.md`, `antt/editors/tree-sitter/README.md`.
- VS Code Marketplace API: https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery
- crates.io API: https://crates.io/api/v1/crates?sort=downloads ; dependents: https://lib.rs/stats
- PyPI: https://hugovk.dev/top-pypi-packages/
- npm: https://api.npmjs.org/downloads/point/last-week/ ; https://github.com/wooorm/npm-high-impact
- Secondary: https://visualstudiomagazine.com/Articles/2023/01/11/python-livestream.aspx
