#!/bin/bash
# Stands in for Claude Code, Codex and Antigravity, by the name it is called with:
#   NAME CONVERSATION [COMMAND…]
# It keeps its conversation where the real one does, holds the same files open, and
# starts the command with the same variable. Without a command it waits for a line.
me=${0##*/} id=$1
shift
case $me in
claude)
    sign=CLAUDE_CODE_SESSION_ID
    own=${CLAUDE_CONFIG_DIR:-$HOME/.claude}
    mkdir -p "$own/sessions" "$own/projects/x"
    echo '{}' >>"$own/projects/x/$id.jsonl"
    # The name of this process has no spaces.
    read -r -a about <"/proc/$$/stat"
    echo "{\"sessionId\":\"$id\",\"procStart\":\"${about[21]}\",\"status\":\"busy\"}" >"$own/sessions/$$.json"
    ;;
codex)
    sign=CODEX_THREAD_ID
    own=${CODEX_HOME:-$HOME/.codex}/sessions/2027/01/01
    mkdir -p "$own"
    [[ $SAVES ]] || exec 8>>"$own/rollout-2027-01-01T00-00-00-$id.jsonl"
    [[ $ALSO ]] && exec 9>>"$own/rollout-2027-01-01T00-00-00-$ALSO.jsonl"
    ;;
agy)
    sign=ANTIGRAVITY_CONVERSATION_ID
    own=$HOME/.gemini/antigravity-cli
    mkdir -p "$own/presence" "$own/brain/$id/.system_generated/logs"
    echo '{}' >>"$own/brain/$id/.system_generated/logs/transcript_full.jsonl"
    exec 8>>"$own/presence/$id.lock"
    ;;
esac
echo "$id" >>"$HOME/begun"
if (($#)); then
    env "$sign=$id" "$@" 8>&- 9>&-
else
    read -r _
fi
:
