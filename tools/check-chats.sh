#!/bin/sh
# Checks the window with the real Codex and the real Antigravity, without a screen
# and in about two minutes. Each is asked one short question, Codex two, and for a
# command that is then refused. Nothing is ever approved.
# The two conversations stay among yours; they are about the colour of a banana.
# Run it from the project's folder, after building. Every line should say "ok".
#
#   tools/check-chats.sh FOLDER [codex|agy]
#
#   FOLDER  where they run; you must have told both before that you trust it
#
# With SEAGLASS_CHECK_PICTURES=FOLDER it keeps pictures of the window there.
set -eu
folder=$(realpath "$1")
code=0
export SEAGLASS_CHECK_BUS="${DBUS_SESSION_BUS_ADDRESS:-}"
for program in ${2:-codex agy}; do
    env QT_QPA_PLATFORM=offscreen SEAGLASS_TEST_BUS=1 \
        dbus-run-session --config-file=app/tests/bus.conf -- build/app/real_chats "$folder" "$program" || code=1
done
exit $code
