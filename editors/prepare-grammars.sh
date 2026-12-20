#!/bin/sh
# Prepares the two grammars the editor configs load:
#
#   build/tree-sitter-antt   AnTT's grammar from the Rattle checkout, generated. Upstream keeps no
#                            parser.c, and its grammar.js reads ../../tools/words/words.json.
#   build/git/<grammar>      With --zed: one-commit git copies of both grammars, since Zed fetches a
#                            grammar by git revision. Their revisions go into zed/extension.toml.
#
# Needs Node, a C compiler, and tree-sitter-rattle/node_modules (npm install there).
# usage: ./prepare-grammars.sh [--zed]
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
rattle_grammar="$repo/tree-sitter-rattle"
antt_src="${RATTLE_CHECKOUT:-$repo/vendor/rattle}/antt"
ts="$rattle_grammar/node_modules/.bin/tree-sitter"
build="$here/build"

[ -x "$ts" ] || { echo "missing $ts: run npm install in tree-sitter-rattle" >&2; exit 1; }
[ -f "$antt_src/editors/tree-sitter/grammar.js" ] || { echo "missing $antt_src: run ../fetch-rattle.sh" >&2; exit 1; }

# AnTT, laid out as in the checkout so that grammar.js finds words.json.
stage="$build/antt-stage"
rm -rf "$stage" "$build/tree-sitter-antt"
mkdir -p "$stage/editors" "$stage/tools/words"
cp -R "$antt_src/editors/tree-sitter" "$stage/editors/"
cp "$antt_src/tools/words/words.json" "$stage/tools/words/"
(cd "$stage/editors/tree-sitter" && "$ts" generate)
mv "$stage/editors/tree-sitter" "$build/tree-sitter-antt"
rm -rf "$stage"
echo "generated $build/tree-sitter-antt"

[ "${1:-}" = "--zed" ] || exit 0

# Zed: snapshot each grammar into a git repository with one commit, and pin that commit.
snapshot() { # name source-dir
  dest="$build/git/tree-sitter-$1"
  rm -rf "$dest"
  mkdir -p "$dest"
  (cd "$2" && tar cf - --exclude node_modules --exclude .git .) | (cd "$dest" && tar xf -)
  git -C "$dest" init -q
  git -C "$dest" add -A -f  # -f: a copied .gitignore may exclude the generated parser
  git -C "$dest" -c user.name=prepare-grammars -c user.email=prepare-grammars@localhost commit -q -m "snapshot of tree-sitter-$1"
  rev=$(git -C "$dest" rev-parse HEAD)
  # Rewrite the rev and repository lines of [grammars.<name>] in extension.toml.
  awk -v name="$1" -v rev="$rev" -v url="file://$dest" '
    /^\[/ { inside = ($0 == "[grammars." name "]") }
    inside && /^repository = / { print "repository = \"" url "\""; next }
    inside && /^rev = / { print "rev = \"" rev "\""; next }
    { print }
  ' "$here/zed/extension.toml" > "$here/zed/extension.toml.new"
  mv "$here/zed/extension.toml.new" "$here/zed/extension.toml"
  echo "zed: $1 at $dest, rev $rev"
}
snapshot rattle "$rattle_grammar"
snapshot antt "$build/tree-sitter-antt"
