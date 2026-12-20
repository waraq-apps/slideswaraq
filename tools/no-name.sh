#!/usr/bin/env bash
# Fails if a personal name or handle appears in any tracked file or file name: the programs carry the company
# name, Waraq Software. The words are built from pieces so that this script does not hold them.
#
#   bash tools/no-name.sh              check the tracked files and file names of this git repository
#   bash tools/no-name.sh --bin FILE…  check built binaries (ASCII and UTF-8 or UTF-16 text)
#
# App repositories can copy this file unchanged to tools/no-name.sh.
set -euo pipefail
export LC_ALL=C
pattern="aar""ef|abur[o]?[u]?wais|abu[ _.-]?r[o]?[u]?wais|(أ|ا)بو *روي""س|عا""رف +محمد"

if [ "${1:-}" = "--bin" ]; then
  shift
  [ $# -gt 0 ] || { echo "no files given"; exit 2; }
  bad=0
  for f in "$@"; do
    [ -r "$f" ] || { echo "cannot read $f"; exit 2; }
    # Dropping NUL bytes turns UTF-16 Latin text into plain text.
    hits=$(tr -d '\000' <"$f" | { grep -a -i -o -E "$pattern" || true; } | sort -u)
    if [ -n "$hits" ]; then echo "$f: holds a personal name"; printf '%s\n' "$hits"; bad=1; else echo "$f: clean"; fi
  done
  exit $bad
fi

cd "$(git rev-parse --show-toplevel)"
bad=0
names=$(git ls-files | grep -i -E "$pattern" || true)
if [ -n "$names" ]; then echo "File names with a personal name:"; echo "$names"; bad=1; fi
body=$(git grep -n -I -i -E "$pattern" -- . || true)
if [ -n "$body" ]; then echo "Files with a personal name:"; echo "$body" | cut -c1-200; bad=1; fi
[ $bad = 0 ] && echo "no personal name found"
exit $bad
