#!/bin/bash
# A made-up Claude Code with a box to write in, or a Codex or an Antigravity when it
# is called codex or agy. What it was sent goes to
# ~/entered, one line each, together with how it stood. ~/turn says what it
# does once the box holds so many letters: "LETTERS STATUS LATE", where LATE is
# "file" when its file is written after its question shows. With ~/deaf it
# shows no letter. The path of a pasted file becomes a picture, as in Claude Code,
# and goes to ~/pictures. With ~/blind it stays a path. The others want it as a
# shell would read it. With ~/field a question wants words instead of a number.
# What Codex would run as a command goes to ~/entered as "ran".
# Questions about itself. Antigravity is asked "usage".
[[ $1 = usage ]] && exit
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
who=${0##*/}
if [ "$who" = claude ]; then
    account=${CLAUDE_CONFIG_DIR:?}
    mkdir -p "$account/sessions"
fi
read -r stat < /proc/$$/stat
set -- $stat
began=${22}
status=idle
text=$(cat ~/held 2>/dev/null)
read -r _ width < <(stty size < /dev/tty)
width=$((width - 4))
stty raw -echo
# Bash would turn Enter into a new line if it read from the terminal itself.
exec 3< <(exec cat)
reader=$!

tell() {
    if [ "$who" != claude ]; then
        local state=
        case $status in
            idle) state=idle ;;
            busy) state=working ;;
            waiting) state=blocked ;;
        esac
        [ -z "$state" ] || printf '\e]7501;state=%s:app=%s\e\\' "$state" "${who/agy/antigravity}"
        return
    fi
    printf '{"sessionId":"3f2b8c1e-0000-4000-8000-123456789abc","cwd":"%s","procStart":"%s","status":"%s"}' \
        "$PWD" "$began" "$status" > "$account/sessions/$$.new"
    mv "$account/sessions/$$.new" "$account/sessions/$$.json"
}
# Breaks lines as Claude Code does, with two blanks before each.
broken() {
    local line shown=
    while IFS= read -r line; do
        while [ ${#line} -gt $width ]; do
            shown+=${line:0:width}$'\r\n  '
            line=${line:width}
        done
        shown+=$line$'\r\n  '
    done <<< "$text"
    printf '%s' "${shown%$'\r\n  '}"
}
draw() {
    local hint=
    if [ "$who" = codex ]; then
        [ -n "$text" ] || hint=$'\e[2mAsk Codex\e[m'
        if [ "$status" = waiting ] && [ -e ~/field ]; then
            printf '\e[?2026h\e[?25h\e[H\e[J› old\r\n\r\n  Share details.\r\n\r\n  › %s\e[?2026l' "$text"
        elif [ "$status" = waiting ]; then
            printf '\e[?2026h\e[?25l\e[H\e[J  May I?\r\n\r\n› 1. Yes (y)\r\n  2. No (esc)\r\n\r\n  Press enter to confirm\e[?2026l'
        else
            printf '\e[?2026h\e[?25h\e[H\e[J› old\r\n\r\n• %s\r\n\r\n› %s\e7%s\r\n\r\n  a line below\e8\e[?2026l' \
                "$status" "$(broken)" "$hint"
        fi
    elif [ "$who" = agy ]; then
        # In a colour of its own.
        [ -n "$text" ] || hint=$'\e[90mAuto mode\e[39m'
        if [ "$status" = waiting ]; then
            printf '\e[?2026h\e[?25l\e[H\e[JCommand\r\n────\r\nRun it?\r\n> 1. Yes\r\n  2. No\r\n\r\nesc to cancel\e[?2026l'
        else
            printf '\e[?2026h\e[?25h\e[H\e[J%s\r\n%s\r\n────\r\n> %s\e7%s\r\n────\r\n  a line below\e8\e[?2026l' \
                "$status" "${images:+  ▸ 📎 $images media attached  (ctrl+o to expand)}" "$(broken)" "$hint"
        fi
    elif [ "$status" = waiting ]; then
        printf '\e[?2026h\e[?25l\e[H\e[J────\r\nMay I?\r\n❯ 1. Yes\r\n  2. No\e[?2026l'
    else
        printf '\e[?2026h\e[?25h\e[H\e[J%s\r\n────\r\n❯ %s\e7\r\n────\r\n  a line below\e8\e[?2026l' "$status" "$(broken)"
    fi
}
printf '\e[?2004h'
tell
draw
while :; do
    # Byte by byte: with a time limit, Bash loses the first half of a letter.
    if IFS= LC_ALL=C read -rN1 -u 3 -t 0.01 letter; then
        case $letter in
            '~')
                text+=$letter
                if [[ $text = *$'\e[201~' ]]; then
                    path=${text##*$'\e[200~'}
                    path=${path%$'\e[201~'}
                    text=${text%$'\e[200~'*}
                    if [ "$who" != claude ]; then
                        # One word, as a shell reads it.
                        words=()
                        eval "words=($path)"
                        [ ${#words[@]} = 1 ] && path=${words[0]} || path="no picture: $path"
                    fi
                    if [ -f "$path" ] && ! [ -e ~/blind ]; then
                        printf '%s\n' "$path" >> ~/pictures
                        images=$((images + 1))
                        [ "$who" = agy ] && path= || path="[Image #$images] "
                    fi
                    text+=$path
                fi ;;
            $'\r')
                how=$status
                # Codex forgets the blanks at both ends first.
                [[ $who = codex && $text =~ ^[[:space:]]*! ]] && how=ran
                [ "$who" = agy ] && how+=${images:++$images}
                printf '%s:%s\0' "$how" "$text" >> ~/entered
                [ "$status" = idle ] && text= && { [ "$who" != agy ] || images=; } ;;
            $'\x04') break ;;
            *) [ -e ~/deaf ] || { [ "$status" = waiting ] && ! [ -e ~/field ]; } || text+=$letter ;;
        esac
        more=$(read -t 0 -u 3 && echo 1)
    else
        more=
    fi
    # As if the person had emptied the box.
    if [ -e ~/wipe ]; then
        rm ~/wipe
        text=
    fi
    if [ -e ~/turn ]; then
        read -r at next late < ~/turn
        if [ ${#text} -ge "$at" ]; then
            rm ~/turn
            status=$next
            [ "$late" = file ] || tell
            draw
            [ "$late" = file ] && sleep 0.05 && tell
        fi
    fi
    [ -n "$more" ] || draw
done
kill "$reader"
rm "$account/sessions/$$.json"
