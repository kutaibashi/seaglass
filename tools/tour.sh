#!/bin/sh
# Lives through a day in the window (app/tests/tour.cpp) on a hidden KDE screen,
# and keeps a picture of every station in build/tour/pictures. Run it from the
# project's folder, after building. Nothing of yours is read, changed or shown.
#
#   tools/tour.sh [STATION...]
#
#   STATION   only these, such as typing; many need those before them
set -eu
[ -x build/app/tour ] || {
    echo "build it first: cmake --build build" >&2
    exit 2
}
own=$PWD/build/tour
mkdir -p build/tour/config build/tour/data build/tour/home build/tour/pictures
rm -f build/tour/pictures/*.png build/tour/code
cp /usr/share/color-schemes/BreezeDark.colors "$own/config/kdeglobals"
env -u LC_ALL -u LANGUAGE LANG=en_US.UTF-8 HOME="$own/home" XDG_CONFIG_HOME="$own/config" XDG_DATA_HOME="$own/data" \
    XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6 QT_QPA_PLATFORM=wayland SEAGLASS_TEST_BUS=1 \
    TOUR_PICTURES="$own/pictures" TOUR_STATIONS="$*" \
    timeout 600 dbus-run-session --config-file=app/tests/bus.conf kwin_wayland --virtual --width 3840 --height 2160 \
    --no-lockscreen --socket "tour-$$" --exit-with-session tools/tour-inside.sh 2> "$own/log" || true
[ -s build/tour/code ] || {
    cat build/tour/log >&2
    echo "the hidden screen did not get to the end" >&2
    exit 1
}
grep -qx 0 build/tour/code
