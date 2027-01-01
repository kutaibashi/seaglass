#!/bin/bash
# Stands in for a Codex that somebody calls: codex CONVERSATION
# It works until a line comes into ~/go-CONVERSATION. With "fail" it ends without
# an answer, and with "stay" it answers and ends after another line.
own=~/.codex/sessions/2027/01/01
mkdir -p "$own"
exec 8>> "$own/rollout-2027-01-01T10-00-00-$1.jsonl"
say() {
    printf '{"timestamp":"%s","type":"event_msg","payload":%s}\n' "$(date -u +%FT%T.000Z)" "$1" >&8
}
say '{"type":"task_started"}'
say '{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"Which one is the best?"}]}}'
mkfifo ~/"go-$1"
read -r word <> ~/"go-$1"
[[ $word = fail ]] || say '{"type":"task_complete","last_agent_message":"The first."}'
[[ $word = stay ]] && read -r word <> ~/stays
:
