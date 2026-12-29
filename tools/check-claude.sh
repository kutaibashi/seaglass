#!/bin/sh
# Checks the terminal with the real Claude Code on its cheapest model, in about
# two minutes: first the engine, then the whole window without a screen. It asks
# six short questions and refuses every permission it is asked for. Run it from
# the project's folder, after building. Every line should say "ok".
#
#   tools/check-claude.sh [FOLDER]
#
#   FOLDER  where Claude Code runs; you must have told it before that you trust it
set -eu
folder=$(realpath "${1:-.}")
cargo run --quiet --locked -p term --example check_claude -- "$folder"
cargo run --quiet --locked -p claude --example check_asking
echo
before=$(readlink -f "$(command -v claude)")
code=0
env QT_QPA_PLATFORM=offscreen SEAGLASS_TEST_BUS=1 \
    dbus-run-session --config-file=app/tests/bus.conf -- build/app/real_claude "$folder" || code=$?
# Claude Code installs itself where it thinks its folders are.
if [ "$(readlink -f "$(command -v claude)")" != "$before" ]; then
    echo "FAILED: the command claude no longer leads to $before"
    code=1
fi
exit $code
