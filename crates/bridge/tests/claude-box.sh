#!/bin/bash
# A made-up Claude Code with a box to write in. What it was sent goes to
# ~/entered, one line each, together with how it stood. ~/turn says what it
# does once the box holds so many letters: "LETTERS STATUS LATE", where LATE is
# "file" when its file is written after its question shows. With ~/deaf it
# shows no letter. The path of a pasted file becomes a picture, as in Claude Code,
# and goes to ~/pictures. With ~/blind it stays a path.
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
mkdir -p "$account/sessions"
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
    if [ "$status" = waiting ]; then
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
                    if [ -f "$path" ] && ! [ -e ~/blind ]; then
                        printf '%s\n' "$path" >> ~/pictures
                        images=$((images + 1))
                        path="[Image #$images] "
                    fi
                    text+=$path
                fi ;;
            $'\r') printf '%s:%s\0' "$status" "$text" >> ~/entered; [ "$status" = idle ] && text= ;;
            $'\x04') break ;;
            *) [ -e ~/deaf ] || [ "$status" = waiting ] || text+=$letter ;;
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
