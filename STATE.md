# State

Goal (from the user, 2026-12-18): pull Anthropic's Rattle language and build the addons/extensions that traditional languages rely on, autonomously.

Upstream: `vendor/rattle` = github.com/anthropics/rattle @ 3237c14 (fetch with `./fetch-rattle.sh`; not committed).

## Constraints / decisions
- No Rattle compiler here: there is no release, and the bootstrap needs 4–6 h on x86-64 Linux with 32 GiB; this Mac is arm64 with 16 GB and Docker has 8 GB. So nothing written *in* Rattle can be built or verified here. We build tooling that we can test against the ~8000 `.rt` files in the corpus.
- Already upstream, so don't rebuild: formatter (`rattle/tools/format`), test runner, profiler, tracer, AnTT tree-sitter, TextMate grammar and LSP (`antt/`).
- The repo `AxelKrantz/RattleAddons` is public (the user made it public on 2026-12-21). Don't publish to any registry (npm included) without the user's go-ahead. No upstream PRs; upstream takes no contributions.
- Commit with the GitHub no-reply address (set in this repo's git config).

## Addons
| Addon | Dir | Status | Test |
|---|---|---|---|
| Research / gap analysis | `RESEARCH.md` | done | ranked build list inside |
| tree-sitter grammar | `tree-sitter-rattle/` | done | 7670/7670 non-`errors/` corpus files clean; 17/17 `tree-sitter test`; rejects malformed samples |
| Language server | `rattle-lsp/` | done, syntax-based only | cargo test 6 pass; smoke test over 7643 files / 138k symbols, 240k requests, no panics; ~2.5 s index |
| Doc generator (rattledoc) | `rattledoc/` | done | cargo test 2/2; core+alloc+std: 141 module pages, 2658 contract blocks, 0 unaccounted items, ~1.3 s |
| Neovim/Helix/Zed configs | `editors/` | done, untested in editors | `check.sh`: all queries compile, TOML parses; no editor installed (downloading one was blocked) |
| TextMate + VS Code extension | `vscode-rattle/` | done, v0.2.0 .vsix with LSP client | `npm test`: 115 + 23 cases, 13 samples, 5 client checks; corpus 8002 files, 0 exceptions; never loaded in real VS Code |
| Rattle libraries (base64/hex, args, json, hash, semver) | `libs/` | done, rustc-tested only | cargo test 12/20/13/8/10 pass; `bazel build --nobuild` passes on 35 targets; never compiled by Rattle |
| Linter (rattle-lint) | `rattle-lint/` | done, syntax-only | cargo test 10+4 pass; corpus 7643 files in ~3.5 s, no panics; 0 false positives in hand-checked hits (table in README) |
| Project scaffolder | `rattle-new/` | done | generates bin/lib projects; `bazel build --nobuild` passes on both; never compiled |

## Next
- Open listing PRs (2026-12-21): mikamika06/awesome-rattle#27, lahavi/awesome-rattle#23. Many programming subreddits ban AI-built projects; r/ClaudeAI is fine.
- Clean-tree check (tracked files only, in a scratch copy) passed for every suite on 2026-12-18.
- Before going public: try the .vsix with `rattle-lsp` in real VS Code. `tree-sitter-rattle` is prepared for npm, but `"private": true` stays until the user says to publish.
- Once a Rattle toolchain exists, run `cd libs && bazel test //...`. Possible further libs: logging, rand, datetime.
