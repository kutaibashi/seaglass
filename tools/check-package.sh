#!/bin/sh
# Proves the package without installing it: unpacks it into build/package-check,
# looks at everything in it, and starts the program from there on a hidden screen.
# The package comes from: cmake --build build --target package
#
#   tools/check-package.sh
set -u
[ -f CMakeLists.txt ] || { echo "start it in the project's folder" >&2; exit 2; }
version=$(sed -n 's/^project(seaglass VERSION \([0-9.]*\).*/\1/p' CMakeLists.txt)
package=build/seaglass_${version}_amd64.deb
said=build/package-check-said
bad=0

# result WORDS: what the command before it came to.
result() {
    if [ $? = 0 ]; then echo "ok      $1"; else
        echo "FAILED  $1" >&2
        head -20 "$said" | sed 's/^/        /' >&2
        bad=1
    fi
    : > "$said"
}

[ -f "$package" ] || { echo "FAILED  there is no $package" >&2; exit 1; }
: > "$said"
rm -rf build/package-check
mkdir -p build/package-check/root build/package-check/control
dpkg-deb --extract "$package" build/package-check/root
dpkg-deb --control "$package" build/package-check/control

dpkg-deb --field "$package" Package Version Architecture > "$said"
[ "$(tr '\n' ' ' < "$said")" = "Package: seaglass Version: $version Architecture: amd64 " ]
result "its name and version"

dpkg-deb --field "$package" Depends | tr ',' '\n' | sed 's/^ *//; s/ .*//' > build/package-check/needs
printf '%s\n' fonts-ibm-plex libqt6quick6 libkf6windowsystem6 qml6-module-qtquick qml6-module-qtquick-window \
    qml6-module-qtquick-layouts qml6-module-qtquick-shapes qml6-module-qtquick-templates \
    qml6-module-qtquick-dialogs qt6-wayland | grep -vxFf build/package-check/needs > "$said"
[ ! -s "$said" ]
result "it says what it needs"
apt-get --simulate --reinstall install "./$package" > "$said" 2>&1
grep -q '^Inst seaglass' "$said" && ! grep '^Inst' "$said" | grep -qv seaglass &&
    ! grep '^Remv' "$said" | grep -qv '^Remv arabic-terminal '
result "it can be installed here, brings nothing else along, and replaces only what it was called before"
dpkg-deb --field "$package" Recommends > "$said"
grep -q fonts-noto-core "$said"
result "it recommends the other Arabic font"

# Only the list of files and what it says of itself: nothing runs as root.
find build/package-check/control -type f ! -name control ! -name md5sums > "$said"
[ ! -s "$said" ]
result "nothing runs while it is installed"
dpkg-deb --contents "$package" | awk '$6 !~ /^\.\/(usr\/|$)/ || $2 != "root/root" ||
    substr($1, 6, 1) == "w" || substr($1, 9, 1) == "w"' > "$said"
[ ! -s "$said" ]
result "only files under /usr, which only root can change"

program=build/package-check/root/usr/bin/seaglass
keeper=build/package-check/root/usr/libexec/seaglass-keeper
file "$program" "$keeper" > "$said"
[ "$(grep -c ', stripped' "$said")" = 2 ]
result "the program is stripped"
! readelf -d "$program" "$keeper" | grep -iE 'r(un)?path' > "$said"
result "it uses the system's libraries"
! grep -aoE "$HOME[ -~]{0,80}" "$program" "$keeper" > "$said"
result "it holds no paths of this computer"

desktop-file-validate build/package-check/root/usr/share/applications/seaglass.desktop > "$said" 2>&1
result "the entry in the menu"
appstreamcli validate --no-net \
    build/package-check/root/usr/share/metainfo/io.github.kutaibashi.Seaglass.metainfo.xml > "$said" 2>&1
result "the description for software centres"
grep -qx Icon=seaglass build/package-check/root/usr/share/applications/seaglass.desktop &&
    [ -s build/package-check/root/usr/share/icons/hicolor/scalable/apps/seaglass.svg ] &&
    [ -s build/package-check/root/usr/share/icons/hicolor/22x22/apps/seaglass.png ]
result "its icon"
# KDE takes the nearest picture and stretches it, even where the drawing would do.
for size in 16 22 24 32 48 64 72 96 128 192 256 512; do
    picture=build/package-check/root/usr/share/icons/hicolor/${size}x${size}/apps/seaglass.png
    file -b "$picture" | grep -q "^PNG image data, $size x $size," || echo "$size"
done > "$said"
[ ! -s "$said" ]
result "its icon is sharp at every size"
for voice in english.tzf.gz arabic.tzf.gz tongues.bin.gz pauses.onnx.gz; do
    cmp "third-party/voices/$voice" "build/package-check/root/usr/share/seaglass/voice/$voice" 2>&1
done > "$said"
[ ! -s "$said" ]
result "what understands speech is there"

sed -n 's/^== //p' build/package-check/root/usr/share/doc/seaglass/copyright | sed 's/ (.*//; s/ standard library//' \
    > build/package-check/licences
sed 's/ standard library//' build/copyright-names | grep -vxFf build/package-check/licences > "$said"
[ ! -s "$said" ] && [ -s build/copyright-names ]
result "the licences of everything inside"

# Without a screen and without a home.
env -i LANG=C.UTF-8 build/package-check/root/usr/bin/seaglass --version > "$said" 2>&1
[ "$(cat "$said")" = "seaglass $version" ]
result "--version"
env -i LANG=C.UTF-8 build/package-check/root/usr/bin/seaglass --help > "$said" 2>&1
grep -q 'seaglass \[FOLDER\]' "$said"
result "--help"
env -i LANG=ar_SY.UTF-8 build/package-check/root/usr/bin/seaglass --help > "$said" 2>&1
grep -q 'seaglass \[المجلد\]' "$said"
result "--help in Arabic"

# A shell that paints: what it prints must be in the picture.
cat > build/package-check/shell <<'SHELL'
#!/bin/sh
printf '\033[48;2;255;0;255m%60s\033[0m\n' ""
exec sleep 60
SHELL
chmod +x build/package-check/shell
sh tools/hidden-screen.sh -x build/package-check/root/usr/bin/seaglass -s 6 build/package-check/window.png \
    "$PWD/build/package-check/shell" > "$said" 2>&1
python3 -I -c "
from PIL import Image
image = Image.open('build/package-check/window.png').convert('RGB').resize((960, 540))
painted = sum(1 for red, green, blue in image.getdata() if red > 200 and green < 80 and blue > 200)
print(painted, 'points are painted')
raise SystemExit(painted < 500)" >> "$said" 2>&1
result "it starts from there with an empty home and shows what a shell prints"

# Two builds on one desktop: the installed one is open, a newer one is started.
mkdir -p "build/package-check/home/مشروع أول" build/package-check/home/second
cat > build/package-check/told <<'SHELL'
#!/bin/sh
printf '%s %s\n' "$PPID" "$PWD" >> "$HOME/started-in"
exec sleep 60
SHELL
cat > build/package-check/two <<'SHELL'
#!/bin/sh
cd build/package-check/home
../root/usr/bin/seaglass "مشروع أول" &
first=$!
sleep 3
timeout 10 ../../app/seaglass second
echo "the second start ended with $?"
sleep 2
kill "$first"
wait
SHELL
chmod +x build/package-check/told build/package-check/two
env HOME="$PWD/build/package-check/home" XDG_CONFIG_HOME= XDG_DATA_HOME= XDG_RUNTIME_DIR= WAYLAND_DISPLAY= DISPLAY= \
    QT_QPA_PLATFORM=offscreen SHELL="$PWD/build/package-check/told" \
    dbus-run-session build/package-check/two > "$said" 2>&1
cat build/package-check/home/started-in >> "$said"
grep -q 'the second start ended with 0' "$said" && awk '
    { window[$1]; places = places " " substr($0, index($0, "/home/") + 6) }
    END { for (one in window) windows++; exit !(windows == 1 && NR == 2 && places ~ /مشروع أول .*second$/) }
' build/package-check/home/started-in
result "a folder can be given, and a newer build hands it to the window that is open"

# The window is killed. Its session belongs to the keeper of the package.
cat > build/package-check/kept <<'SHELL'
#!/bin/sh
echo "$PPID" > "$HOME/keeper"
exec sleep 60
SHELL
cat > build/package-check/killed <<'SHELL'
#!/bin/sh
build/package-check/root/usr/bin/seaglass &
window=$!
sleep 3
kill -KILL "$window"
sleep 1
keeper=$(cat "$HOME/keeper")
readlink "/proc/$keeper/exe"
kill "$keeper"
SHELL
chmod +x build/package-check/kept build/package-check/killed
runtime=$(mktemp -d)
env HOME="$PWD/build/package-check/home/second" XDG_CONFIG_HOME= XDG_DATA_HOME= XDG_RUNTIME_DIR="$runtime" \
    WAYLAND_DISPLAY= DISPLAY= QT_QPA_PLATFORM=offscreen SHELL="$PWD/build/package-check/kept" \
    dbus-run-session build/package-check/killed > "$said" 2>&1
rm -rf "$runtime"
grep -qx "$(realpath "$keeper")" "$said"
result "a session goes on when the window is killed"

[ $bad = 0 ] || exit 1
echo "the package is good"
