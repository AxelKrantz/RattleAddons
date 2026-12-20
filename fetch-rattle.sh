#!/bin/bash
# Fetches the upstream Rattle repo at the pinned commit into vendor/rattle.
set -euo pipefail
cd "$(dirname "$0")"
REV=3237c1496bb7566637d2bacf51c67d8c984d4e56
if [ ! -d vendor/rattle/.git ]; then
  mkdir -p vendor/rattle
  git -C vendor/rattle init -q
  git -C vendor/rattle remote add origin https://github.com/anthropics/rattle
fi
if [ "$(git -C vendor/rattle rev-parse -q --verify HEAD 2>/dev/null)" != "$REV" ]; then
  git -C vendor/rattle fetch -q --depth 1 origin "$REV"
  git -C vendor/rattle checkout -q FETCH_HEAD
fi
echo "vendor/rattle at $(git -C vendor/rattle rev-parse --short HEAD)"
