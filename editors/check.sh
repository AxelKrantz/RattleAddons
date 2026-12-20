#!/bin/sh
# Checks the editor configs without the editors:
#   1. every query file compiles against its grammar and runs over sample files (tree-sitter query);
#   2. the Helix and Zed copies use only predicates those editors accept, and Zed's highlight
#      captures all have a color in Zed's One theme;
#   3. the generated copies are up to date with translate-queries.sh;
#   4. every TOML file parses.
# Run ./prepare-grammars.sh first. Exits non-zero on the first failure class it finds.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
ts="$repo/tree-sitter-rattle/node_modules/.bin/tree-sitter"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/editors-check.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
fail=0

"$ts" build -o "$tmp/rattle.dylib" "$repo/tree-sitter-rattle" >/dev/null
"$ts" build -o "$tmp/antt.dylib" "$here/build/tree-sitter-antt" >/dev/null

# Sample files: rattledoc's fixture, and from the Rattle checkout if it is there.
rattle_samples="$repo/rattledoc/tests/fixtures/demo/src/lib.rt"
for f in rattle/library/core/src/option.rt rattle/library/std/src/fs.rt rattle/tests/programs/separate/a/src/lib.rt; do
  [ -f "$repo/vendor/rattle/$f" ] && rattle_samples="$rattle_samples $repo/vendor/rattle/$f"
done
antt_sample="$tmp/sample.antt"
printf 'module M\n\n-- a comment\ndata Nat : Type where\n  zero : Nat\n  succ : Nat → Nat\n' > "$antt_sample"
for f in rattle/library/core/specs/Allows.antt rattle/library/core/specs/Cells.antt; do
  [ -f "$repo/vendor/rattle/$f" ] && antt_sample="$antt_sample $repo/vendor/rattle/$f"
done

# 1. Compile and run each query.
for q in "$here"/neovim/queries/rattle/*.scm "$here"/helix/runtime/queries/rattle/*.scm "$here"/zed/languages/rattle/*.scm; do
  if out=$("$ts" query -l "$tmp/rattle.dylib" --lang-name rattle "$q" $rattle_samples 2>&1); then
    echo "ok   $(echo "$q" | sed "s|$here/||") ($(echo "$out" | grep -c 'capture:') captures)"
  else
    echo "FAIL $q"; echo "$out" | tail -5; fail=1
  fi
done
for q in "$here"/neovim/queries/antt/*.scm "$here"/helix/runtime/queries/antt/*.scm "$here"/zed/languages/antt/*.scm; do
  if out=$("$ts" query -l "$tmp/antt.dylib" --lang-name antt "$q" $antt_sample 2>&1); then
    echo "ok   $(echo "$q" | sed "s|$here/||") ($(echo "$out" | grep -c 'capture:') captures)"
  else
    echo "FAIL $q"; echo "$out" | tail -5; fail=1
  fi
done

# 2. Predicates. Helix (tree-house) rejects any it doesn't know, so the query fails to load.
helix_ok='eq? not-eq? any-eq? any-not-eq? match? not-match? any-match? any-not-match? any-of? not-any-of? set! is? is-not?'
for p in $(cat "$here"/helix/runtime/queries/*/*.scm | grep -o '(#[a-z-]*[?!]' | sed 's/^(#//' | sort -u); do
  case " $helix_ok " in *" $p "*) ;; *) echo "FAIL helix: unsupported predicate #$p"; fail=1 ;; esac
done
if grep -l '#offset!' "$here"/zed/languages/*/*.scm >/dev/null 2>&1; then echo "FAIL zed: #offset!"; fail=1; fi
# Zed's One theme has these; a capture outside them (by first component, as Zed falls back) has no color.
zed_keys='attribute boolean comment constant constructor embedded emphasis enum function hint keyword label link_text link_uri namespace number operator predictive preproc primary property punctuation selector string tag text title type variable variant'
for c in $(cat "$here"/zed/languages/*/highlights.scm | grep -o '@[a-z_.]*' | sed 's/^@//' | sort -u); do
  base=${c%%.*}
  case "$base" in _*|'') continue ;; esac
  case " $zed_keys " in *" $base "*) ;; *) echo "FAIL zed: capture @$c has no theme color"; fail=1 ;; esac
done
echo "predicates and captures checked"

# 3. Generated copies are current.
mkdir -p "$tmp/copy"
cp -R "$here/helix" "$here/zed" "$here/translate-queries.sh" "$tmp/copy/"
ln -s "$here/build" "$tmp/copy/build"
mkdir -p "$tmp/tree-sitter-rattle" && ln -s "$repo/tree-sitter-rattle/queries" "$tmp/tree-sitter-rattle/queries"
sh "$tmp/copy/translate-queries.sh" >/dev/null
for d in helix zed; do
  if ! diff -r "$here/$d" "$tmp/copy/$d" -x target -x Cargo.lock -x grammars >/dev/null; then
    echo "FAIL $d queries are stale: run ./translate-queries.sh"; fail=1
  fi
done
echo "generated queries are current"

# 4. TOML.
for t in "$here/helix/languages.toml" "$here/zed/extension.toml" "$here/zed/Cargo.toml" "$here"/zed/languages/*/config.toml; do
  python3 -c 'import sys, tomllib; tomllib.load(open(sys.argv[1], "rb"))' "$t" || { echo "FAIL toml $t"; fail=1; }
done
echo "TOML parses"

exit $fail
