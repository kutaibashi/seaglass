#!/bin/sh
# A long day in the window, in a hidden KDE screen of its own: six sessions that
# never rest, and every panel opened again and again. It may run beside other
# work, because it uses a copy of the program. Run it after building.
#
#   tools/long-test.sh [-m MINUTES] FOLDER
#
#   -m MINUTES  how long, 480 without it (8 hours)
#   FOLDER      gets minutes.jsonl (a line a minute), result.json and log
set -eu
minutes=480
while getopts m: option; do
    case $option in
        m) minutes=$OPTARG ;;
        *) sed -n '2,10s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
    esac
done
shift $((OPTIND - 1))
[ $# -eq 1 ] && [ -x build/app/long ] || {
    sed -n '2,10s/^# \{0,1\}//p' "$0" >&2
    exit 2
}
mkdir -p "$1"
own=$(realpath "$1")
rm -f "$own/result.json" "$own/minutes.jsonl"
cp build/app/long "$own/long"
mkdir -p "$own/config" "$own/data" "$own/home"
cat > "$own/inside.sh" <<INSIDE
#!/bin/sh
kscreen-doctor output.1.scale.2 > /dev/null 2>&1
exec "$own/long" $minutes "$own"
INSIDE
chmod +x "$own/inside.sh"
env LANG=ar_SY.UTF-8 LC_ALL= LANGUAGE= HOME="$own/home" XDG_CONFIG_HOME="$own/config" XDG_DATA_HOME="$own/data" \
    XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6 QT_QPA_PLATFORM=wayland \
    timeout "$((minutes + 10))m" dbus-run-session kwin_wayland --virtual --width 3840 --height 2160 --no-lockscreen \
    --socket "long-$$" --exit-with-session "$own/inside.sh" > "$own/log" 2>&1 || true
[ -s "$own/result.json" ] || {
    tail -20 "$own/log" >&2
    echo "FAILED: it did not reach the end" >&2
    exit 1
}
cat "$own/result.json"
grep -q '"ok": true' "$own/result.json"
