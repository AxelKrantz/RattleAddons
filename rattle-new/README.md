# rattle-new

Scaffolds a new Rattle project, the way `cargo new` does for Rust. The result is a Bazel module that uses Rattle's rules, laid out like upstream's `rattle/tests/outside`.

```sh
rattle-new --rattle ~/src/rattle/rattle hello          # a binary
rattle-new --lib --rattle ~/src/rattle/rattle mathy    # a library with a #[test]
```

`--rattle` (or `$RATTLE_HOME`) is the `rattle/` folder of a Rattle checkout. That folder holds `MODULE.bazel`, and needs a built compiler in `build/rattle`. Both templates use the Rust dialect, `#![dialect(Rust)]`, which Rattle proves safe without contracts.

## What's tested

- Generating both kinds of project, and rejecting bad names, a missing `--rattle`, and an existing directory.
- `bazel build --nobuild //...` (Bazel 9.3.1 through bazelisk) succeeds on both generated projects against upstream commit 3237c14. This is the same analysis-only check that upstream uses for `tests/outside`.
- **Not tested:** an actual build, which compiles and verifies the code. No Rattle compiler was available. It needs x86-64 Linux and a multi-hour bootstrap.
