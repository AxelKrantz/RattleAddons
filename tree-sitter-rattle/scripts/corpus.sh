#!/usr/bin/env bash
# Parses every valid `.rt` file of the Rattle corpus and prints how many parse with no ERROR or
# MISSING node, and which constructs fail most.
#
# Usage: scripts/corpus.sh [RATTLE_CHECKOUT] [TOP_N]
#
# Every `*.rt` path is counted, symlinks included (each resolves to a `.rt` file in the checkout).
# Excluded, by path and never by result: files under a directory named `errors`, which hold
# programs that the compiler must reject (`errors_test` in Bazel). `.rs` files are out of scope.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
corpus="${1:-$here/../vendor/rattle}"
top="${2:-15}"
work="${TMPDIR:-/tmp}/tree-sitter-rattle-corpus"
mkdir -p "$work"
ts="$here/node_modules/.bin/tree-sitter"

(cd "$here" && "$ts" generate >/dev/null && "$ts" build -o "$work/rattle.so" >/dev/null)

find "$corpus" -name '*.rt' \( -type f -o -type l \) | sort >"$work/all.txt"
grep -vE '/errors/' "$work/all.txt" >"$work/valid.txt" || true

parse() {
  "$ts" parse -l "$work/rattle.so" --lang-name rattle "$@"
}

# `--quiet` prints one line for each file that has an ERROR or a MISSING node, and `--stat` the
# totals, which are checked against the list so that a parser that stops early counts nothing.
parse --quiet --stat --paths "$work/valid.txt" >"$work/failed_lines.txt" 2>"$work/stderr.txt" || true
grep -E '\((ERROR|MISSING)' "$work/failed_lines.txt" | sed -E 's/[[:space:]]+Parse:.*$//' \
  >"$work/failed.txt" || true

files=$(wc -l <"$work/valid.txt" | tr -d ' ')
failed=$(wc -l <"$work/failed.txt" | tr -d ' ')
all=$(wc -l <"$work/all.txt" | tr -d ' ')
total=$(sed -nE 's/^Total parses: ([0-9]+);.*/\1/p' "$work/failed_lines.txt")
clean=$(sed -nE 's/.*successful parses: ([0-9]+);.*/\1/p' "$work/failed_lines.txt")
if [ "$total" != "$files" ] || [ "$clean" != $((files - failed)) ]; then
  echo "error: parsed ${total:-no} files of $files, ${clean:-?} clean and $failed failed" >&2
  cat "$work/stderr.txt" >&2
  exit 1
fi

echo "corpus:      $corpus"
echo "excluded:    $((all - files)) files under errors/ (of $all .rt files)"
echo "files:       $files"
echo "clean:       $clean (no ERROR or MISSING node)"
awk -v c="$clean" -v f="$files" 'BEGIN { printf "rate:        %.2f%%\n", f ? 100 * c / f : 0 }'

if [ "$failed" -gt 0 ]; then
  parse --paths "$work/failed.txt" >"$work/failed_trees.txt" 2>/dev/null || true
  python3 -I "$here/scripts/errors.py" "$work/failed.txt" "$work/failed_trees.txt" "$top"
fi
