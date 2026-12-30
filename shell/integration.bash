# Bash loads this instead of ~/.bashrc, so that file comes first.
#
# It tells the terminal where prompts, typed commands and their output begin,
# how each command ended, and which folder the shell is in. It changes no file.

# The marks carry a secret, so that no program can pass for this shell.
__terminal_mark=${SEAGLASS_MARK-}
unset SEAGLASS_MARK

__terminal_account_file=${SEAGLASS_ACCOUNT-}
unset SEAGLASS_ACCOUNT

if [[ -r ~/.bashrc ]]; then
    source ~/.bashrc
fi

# The account of Claude Code that this session's project uses stands in a file.
# Nothing in it means the shell's own. The terminal changes the file, and then
# sends a signal that means nothing to shells without this script.
__terminal_own_account=${CLAUDE_CONFIG_DIR-}
__terminal_account=
__terminal_choose_account() {
    local account=
    [[ -r $__terminal_account_file ]] && IFS= read -r -d '' account <"$__terminal_account_file"
    [[ $account != "$__terminal_account" ]] || return 0
    __terminal_account=$account
    account=${account:-$__terminal_own_account}
    # Claude Code finds its usual folder only when nothing is set.
    if [[ -z $account || $account == ~/.claude ]]; then
        unset CLAUDE_CONFIG_DIR
    else
        export CLAUDE_CONFIG_DIR=$account
    fi
}
__terminal_choose_account
trap __terminal_choose_account URG

# Claude Code draws pictures by itself only in terminals that it knows. It alone is
# told that they can be drawn here: inside of tmux or screen, whose programs would
# know it too, only empty boxes would be left. Whoever has set one of these to 0
# gets no pictures.
if ! declare -F claude >/dev/null; then
    function claude {
        CLAUDE_CODE_IMAGE_THUMBNAILS=${CLAUDE_CODE_IMAGE_THUMBNAILS-1} \
            CLAUDE_CODE_FORCE_TERMINAL_IMAGES=${CLAUDE_CODE_FORCE_TERMINAL_IMAGES-1} \
            command claude "$@"
    }
fi

# Sets REPLY to the text, safe to put into a mark. Too long a text is left out,
# because half a command is another one.
__terminal_encode() {
    local LC_ALL=C text=$1 i letter code
    REPLY=
    ((${#text} <= 4000)) || return 0
    for ((i = 0; i < ${#text}; i++)); do
        letter=${text:i:1}
        case $letter in
            [a-zA-Z0-9/._~-]) REPLY+=$letter ;;
            *)
                printf -v code '%d' "'$letter"
                printf -v code '%%%02X' "$((code & 255))"
                REPLY+=$code
                ;;
        esac
    done
}

# Runs just before a command, in a process of its own.
__terminal_started() {
    local HISTTIMEFORMAT= REPLY text word entry
    # The number of the entry, a sign for changed ones, a blank, the command.
    entry='^ *[0-9]+[* ] (.*)$'
    text=$(history 1)
    [[ $text =~ $entry ]] && text=${BASH_REMATCH[1]} || text=
    word=${text%%[[:space:]\;\|\&]*}
    if [[ -n $word && -n ${BASH_ALIASES[$word]-} ]]; then
        text=${BASH_ALIASES[$word]}${text#"$word"}
    fi
    __terminal_encode "$text"
    printf '\e]133;C;cmdline_url=%s;mark=%s\a' "$REPLY" "$__terminal_mark"
}

# Runs before every prompt, after the person's own prompt commands.
__terminal_prompt() {
    local status=$? REPLY
    if [[ -n ${__terminal_running-} ]]; then
        printf '\e]133;D;%d;mark=%s\a' "$status" "$__terminal_mark"
        __terminal_running=
    fi
    if [[ $PWD != "${__terminal_folder-}" ]]; then
        __terminal_folder=$PWD
        __terminal_encode "$PWD"
        printf '\e]7;file://%s%s\a' "${HOSTNAME//[^a-zA-Z0-9._-]/}" "$REPLY"
    fi
    printf '\e]133;A;redraw=last;mark=%s\a' "$__terminal_mark"
    # Prompts may be made anew each time, so look again each time.
    if [[ ${PS1-} != *'133;B'* ]]; then
        PS1='\[\e]133;P;k=i\a\]'${PS1-}'\[\e]133;B\a\]'
    fi
    if [[ ${PS2-} != *'133;B'* ]]; then
        PS2='\[\e]133;P;k=s\a\]'${PS2-}'\[\e]133;B\a\]'
    fi
    if [[ ${PS0-} != *__terminal_started* ]]; then
        # The first part writes nothing; it only notes that a command runs.
        PS0=${PS0-}'${PWD:0:$((__terminal_running = 1, 0))}$(__terminal_started)'
    fi
}

# Before 5.1, Bash knows only one prompt command.
if [[ $- == *i* ]] && ((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501)); then
    PROMPT_COMMAND+=(__terminal_prompt)
fi
