#!/bin/bash
# Questions about itself.
if [[ $1 = -p ]]; then
    echo "$*" >> ~/asked
    case $2 in
        /usage)
            echo 'Current session: 12% used · 7m of 5h · resets Dec 29, 4:20pm (Asia/Damascus)'
            echo 'Current week (all models): 48% used · day 7 of 7 · resets Dec 29, 8pm (Asia/Damascus)' ;;
        /context)
            echo '**Tokens:** 18.4k / 400k (5%)'
            echo '| Autocompact buffer | 33k | 8.3% |' ;;
    esac
    exit
fi
account=${CLAUDE_CONFIG_DIR:?}
mkdir -p "$account/sessions" "$account/projects/x"
read -r stat < /proc/$$/stat
set -- $stat "$@"
began=${22}
id=3f2b8c1e-0000-4000-8000-123456789abc
printf '\e]2;✳ إصلاح الموقع\a'
status=idle
while
    printf '{"sessionId":"%s","cwd":"%s","procStart":"%s","status":"%s"}' \
        "$id" "$PWD" "$began" "$status" > "$account/sessions/$$.json"
    echo "status $status"
    read -r status
do
    case $status in
        quit) break ;;
        save) echo '{}' > "$account/projects/x/$id.jsonl"; status=idle ;;
        full\ *)
            printf '{"type":"assistant","message":{"model":"opus","content":[],"usage":{"input_tokens":%s}}}\n' \
                "${status#full }000" >> "$account/projects/x/$id.jsonl"
            status=idle ;;
        cut\ *)
            printf '{"type":"assistant","message":{"model":"opus","content":[]}}\n%s\n' \
                '{"type":"system","subtype":"compact_boundary","timestamp":"2026-12-31T01:00:00.000Z","compactMetadata":{"trigger":"auto","preTokens":'"${status#cut }"'000}}' \
                >> "$account/projects/x/$id.jsonl"
            status=idle ;;
        server) sleep 300 & status=idle ;;
        anew\ *) id=${status#anew }; status=idle ;;
        calls\ *) CLAUDE_CODE_SESSION_ID=$id codex "${status#calls }" & status=busy ;;
    esac
done
rm "$account/sessions/$$.json"
