#!/bin/sh
# Copies the public part of mtg/ into a git clone and checks it. Usage: publish-copy.sh CLONE_FOLDER
# Nothing is committed or pushed. Stop if it reports problems.
set -e
SRC="$(cd "$(dirname "$0")/.." && pwd)"; DST="$1"
[ -d "$DST" ] || { echo "no such folder: $DST"; exit 2; }
cmp -s "$SRC/engine/dist/engine.js" "$SRC/ui/engine.js" || { echo "ui/engine.js is not the current engine build"; exit 2; }
(cd "$SRC" && tar c --exclude=target --exclude=./local --exclude=cards.json --exclude=README.md --exclude='sample-*.json' .) | tar x -C "$DST"
python3 -I "$SRC/tools/check-public.py" "$DST" "$SRC/decks/cards.json"
