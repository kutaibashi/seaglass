#!/bin/bash
# Stands in for Codex and Antigravity that somebody talks to, by its own name:
#   codex [resume CONVERSATION]    agy [--conversation CONVERSATION]
# Each line it reads is one of these:
#   ask WORDS   answer WORDS   title WORDS   new   quit
# It counts its conversations, so the first is ...0001.
who=${0##*/}
place=${PWD##*/}
talk=
[[ $who = codex ]] && home=~/.codex app=codex || home=~/.gemini/antigravity-cli app=antigravity
now() { date -u +%FT%T.%3NZ; }
report() {
    printf '\e]7501;state=%s:app=%s:title=%s\e\\' "$1" "$app" "$(printf %s "$2" | base64 -w0)"
}
topic() {
    if [[ $who = codex ]]; then
        printf '\e]0;%s%s\a' "${1:+$1 | }" "$place"
    else
        report "$state" "$1"
    fi
}
line() { printf '%s\n' "$1" >> "$file"; }
event() { line "{\"timestamp\":\"$(now)\",\"type\":\"event_msg\",\"payload\":$1}"; }
item() { event "{\"type\":\"item_completed\",\"item\":{\"type\":\"$1\",\"content\":[{\"type\":\"text\",\"text\":\"$2\"}]}}"; }
name_file() {
    if [[ $who = codex ]]; then
        file=$home/sessions/2027/01/01/rollout-2027-01-01T10-00-00-$talk.jsonl
    else
        file=$home/brain/$talk/.system_generated/logs/transcript_full.jsonl
        mkdir -p "$home/presence"
        # It holds this of the conversation in front.
        exec 9> "$home/presence/$talk.lock"
    fi
    mkdir -p "${file%/*}"
}
begin() {
    local many
    many=$(cat ~/many 2> /dev/null)
    echo $((many + 1)) > ~/many
    talk=$(printf '0199c001-0000-7000-8000-%012d' $((many + 1)))
    name_file
    [[ $who = codex ]] && line "{\"timestamp\":\"$(now)\",\"type\":\"session_meta\",\"payload\":{\"cwd\":\"$PWD\",\"source\":\"vscode\",\"originator\":\"codex-tui\"}}"
}
state=idle
if [[ -n $2 ]]; then
    talk=$2
    name_file
fi
report idle
topic ""
while read -r word words; do
    case $word in
    ask)
        [[ -n $talk ]] || begin
        state=working
        report working
        if [[ $who = codex ]]; then
            event '{"type":"task_started"}'
            item UserMessage "$words"
            topic "$words"
        else
            line "{\"type\":\"USER_INPUT\",\"status\":\"DONE\",\"created_at\":\"$(date -u +%FT%TZ)\",\"content\":\"$words\"}"
        fi
        ;;
    answer)
        if [[ $who = codex ]]; then
            item AgentMessage "$words"
            event "{\"type\":\"task_complete\",\"last_agent_message\":\"$words\"}"
        else
            line "{\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"created_at\":\"$(date -u +%FT%TZ)\",\"content\":\"$words\"}"
        fi
        state=done
        report done
        ;;
    title)
        [[ $who = codex ]] && printf '{"id":"%s","thread_name":"%s"}\n' "$talk" "$words" >> "$home/session_index.jsonl"
        topic "$words"
        ;;
    new)
        talk=
        state=idle
        exec 9>&-
        report idle
        topic ""
        ;;
    quit) break ;;
    esac
done
