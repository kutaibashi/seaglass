#!/bin/bash
# Stands in for Codex and Antigravity that somebody talks to, by its own name:
#   codex [resume CONVERSATION]    agy [--conversation CONVERSATION]
# Each line it reads is one of these:
#   ask WORDS   answer WORDS   title WORDS   used TOKENS PERCENT PERCENT   new   quit
#   permission   allowed
# The percents are those of the five hours and of the week. Antigravity tells them when
# it is asked: agy usage --json
# It counts its conversations, so the first is ...0001.
who=${0##*/}
if [[ $1 = usage ]]; then
    echo usage >> ~/asked
    bucket() {
        printf '{"id":"x-%s","window":"%s","remaining_fraction":%s,"reset_time":"%s"}' "$1" "$1" "$2" "$(date -u -d "$3" +%FT%TZ)"
    }
    printf '{"command":{"name":"usage","data":{"groups":[{"name":"x","buckets":[%s,%s]}]}}}\n' \
        "$(bucket weekly 0.9 '5 days')" "$(bucket 5h 0.9797 '3 hours')"
    exit
fi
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
    talk=$(printf '0199c002-0000-7000-8000-%012d' $((many + 1)))
    name_file
    [[ $who = codex ]] && line "{\"timestamp\":\"$(now)\",\"type\":\"session_meta\",\"payload\":{\"cwd\":\"$PWD\",\"source\":\"vscode\",\"originator\":\"codex-tui\"}}"
}
state=idle
about=
if [[ -n $2 ]]; then
    talk=$2
    name_file
    about=$(grep -o -m1 '"UserMessage".*"text":"[^"]*"' "$file" | sed 's/.*"text":"//; s/"$//')
fi
report idle
topic "$about"
while read -r word words; do
    case $word in
    ask)
        [[ -n $talk ]] || begin
        state=working
        report working
        if [[ $who = codex ]]; then
            event '{"type":"task_started"}'
            item UserMessage "$words"
            topic "${about:=$words}"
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
    permission)
        # It asks in the middle of a turn, and its title says that first.
        report blocked
        [[ $who = codex ]] && printf '\e]0;[ ! ] Action Required | %s | %s\a' "$about" "$place"
        ;;
    allowed)
        report working
        [[ $who = codex ]] && topic "$about"
        ;;
    title)
        [[ $who = codex ]] && printf '{"id":"%s","thread_name":"%s"}\n' "$talk" "$words" >> "$home/session_index.jsonl"
        about=$words
        topic "$about"
        ;;
    used)
        read -r tokens five week <<< "$words"
        later=$(date +%s)
        event "{\"type\":\"token_count\",\"info\":{\"last_token_usage\":{\"total_tokens\":$tokens},\"model_context_window\":258400},\"rate_limits\":{\"limit_id\":\"codex\",\"primary\":{\"used_percent\":$five.0,\"window_minutes\":300,\"resets_at\":$((later + 10800))},\"secondary\":{\"used_percent\":$week.0,\"window_minutes\":10080,\"resets_at\":$((later + 432000))}}}"
        ;;
    new)
        talk=
        about=
        state=idle
        exec 9>&-
        report idle
        topic ""
        ;;
    quit) break ;;
    esac
done
