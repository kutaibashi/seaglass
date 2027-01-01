#!/bin/sh
# Photographs the app on a hidden 4K screen at twice the size, with KDE's own blur.
# Run it from the project's folder, after building.
#
#   tools/hidden-screen.sh [options] PICTURE.png [PROGRAM]
#
#   PROGRAM      what runs in the terminal instead of a shell, without arguments
#   -b FILE      a picture behind the window, or a colour such as '#ffffff', or 'stripes'
#   -c LINES     settings, as in the settings file
#   -d           by day instead of night
#   -l LANGUAGE  such as ar_SY.UTF-8
#   -p WORDS     a made-up working day instead of the empty app: "", or some of
#                "first split three small question menu palette found
#                find writing settings"
#   -s SECONDS   how long to wait before the picture (3)
#   -x FILE      this program instead of build/app/seaglass
set -eu
usage() {
    sed -n '2,16s/^# \{0,1\}//p' tools/hidden-screen.sh >&2
    exit 2
}
back='#2a2d31'
scheme=BreezeDark
language=$LANG
wait=3
app=build/app/seaglass
wishes=
settings=
while getopts b:c:dl:p:s:x: option; do
    case $option in
        b) back=$OPTARG ;;
        c) settings=$OPTARG ;;
        d) scheme=BreezeLight ;;
        l) language=$OPTARG ;;
        p) app=build/app/scene wishes=$OPTARG ;;
        s) wait=$OPTARG ;;
        x) app=$OPTARG ;;
        *) usage ;;
    esac
done
shift $((OPTIND - 1))
[ $# -ge 1 ] && [ -x build/app/backdrop ] || usage
picture=$(realpath -m "$1")
shell=${2:-/bin/bash}

# A folder for each picture, so that several can be taken at once. No spaces
# there, because KWin splits the command.
part=build/hidden-screen/$(basename "$picture" .png | tr ' ' '-')
own=$PWD/$part
# Helpers of the last hidden desktop may still write there while it goes.
for _ in 1 2 3 4 5 6; do
    rm -rf "$part" 2> /dev/null && break
    sleep 1
done
mkdir -p "$part/config/seaglass" "$part/data"
# Nothing goes on when the picture is taken.
printf '%s\n' 'keep_running = false' "$settings" > "$own/config/seaglass/settings.toml"
cp "/usr/share/color-schemes/$scheme.colors" "$own/config/kdeglobals"

cat > "$own/inside.sh" <<'INSIDE'
#!/bin/sh
kscreen-doctor output.1.scale.2 > /dev/null 2>&1
sleep 0.5
build/app/backdrop "$HIDDEN_BACK" > /dev/null 2>&1 &
backdrop=$!
sleep 1.5
# The wishes are several words.
# shellcheck disable=SC2086
"$HIDDEN_APP" $HIDDEN_WISHES &
app=$!
sleep "$HIDDEN_WAIT"
spectacle -b -n -f -o "$HIDDEN_PICTURE" > /dev/null 2>&1
kill "$app" "$backdrop" 2> /dev/null
wait
INSIDE
chmod +x "$own/inside.sh"

rm -f "$picture"
env -u LC_ALL -u LANGUAGE LANG="$language" SHELL="$shell" HOME="$own" XDG_CONFIG_HOME="$own/config" \
    XDG_DATA_HOME="$own/data" SEAGLASS_TEST_UPDATES= HIDDEN_APP="$app" HIDDEN_WISHES="$wishes" \
    XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6 QT_QPA_PLATFORM=wayland \
    HIDDEN_BACK="$back" HIDDEN_WAIT="$wait" HIDDEN_PICTURE="$picture" \
    timeout 90 dbus-run-session kwin_wayland --virtual --width 3840 --height 2160 --no-lockscreen \
    --socket "hidden-$$" --exit-with-session "$part/inside.sh" > "$own/log" 2>&1 || true
# Some helpers of a desktop don't end with it, and each holds a connection.
for left in $(grep -lzxF "HOME=$own" /proc/[0-9]*/environ 2> /dev/null); do
    left=${left#/proc/}
    kill "${left%/environ}" 2> /dev/null || true
done
[ -s "$picture" ] || {
    cat "$own/log" >&2
    echo "no picture was taken" >&2
    exit 1
}
