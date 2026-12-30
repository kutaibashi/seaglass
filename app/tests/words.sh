#!/bin/sh
# Fails when the code says something that has no Arabic yet, or no longer says it.
set -eu
cd "$(dirname "$0")/.."
copy=$(mktemp --suffix=.ts)
trap 'rm -f "$copy"' EXIT
cp i18n/terminal_ar.ts "$copy"
"$1" -silent -locations none src qml -ts "$copy"
# What the core says is for programmers. The window has words for each of its
# troubles.
if grep -n 'what()' src/*.cpp src/*/*.cpp; then
    echo "this shows English words of the core" >&2
    exit 1
fi
if grep -nE 'error\.to_string\(\)' ../crates/bridge/src/*.rs ../crates/projects/src/*.rs; then
    echo "this gives English words to the window" >&2
    exit 1
fi
# Words in the window that nobody can translate. A language names itself.
if grep -nE '(text|name|title): *"[^"]*[[:alpha:]]' qml/*.qml qml/*/*.qml | grep -vE '"(العربية|English|#[0-9a-f]{6})"'; then
    echo "this is not translated" >&2
    exit 1
fi
if grep -B4 -E 'type="(unfinished|vanished|obsolete)"' "$copy"; then
    exit 1
fi
