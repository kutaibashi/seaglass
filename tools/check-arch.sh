#!/bin/sh
# Proves the package for Arch: looks at everything in it, installs it and starts
# the program on a hidden screen. Only for a machine that is thrown away afterwards,
# such as the one of .github/workflows/arch.yml, and as root.
#
#   tools/check-arch.sh USER      the program runs as this user
set -u
[ -f CMakeLists.txt ] && [ $# = 1 ] || { echo "start it in the project's folder, with a user" >&2; exit 2; }
[ "${CI:-}" = true ] || { echo "it installs things: only for a machine that is thrown away" >&2; exit 2; }
user=$1
version=$(sed -n 's/^project(seaglass VERSION \([0-9.]*\).*/\1/p' CMakeLists.txt)
here=packaging/arch
package=$here/seaglass-$version-1-x86_64.pkg.tar.zst
names=$here/src/seaglass-$version/build/copyright-names
keeper=/usr/lib/seaglass/seaglass-keeper
work=$(mktemp -d)
said=$work/said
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

: > "$said"
[ -f "$package" ] || { echo "FAILED  there is no $package" >&2; exit 1; }
bsdtar -xOf "$package" .PKGINFO > "$work/about"
[ "$(sed -n 's/^\(pkgname\|pkgver\|arch\) = //p' "$work/about" | tr '\n' ' ')" = "seaglass $version-1 x86_64 " ]
result "its name and version"
for need in 'depend = qt6-base' 'depend = qt6-declarative' 'depend = kwindowsystem' 'depend = ttf-ibm-plex' \
    'optdepend = noto-fonts:' 'optdepend = layer-shell-qt:'; do
    grep -q "^$need" "$work/about" || echo "$need"
done > "$said"
[ ! -s "$said" ]
result "it says what it needs"
bsdtar -tvf "$package" > "$work/list"
! grep -E ' \.(INSTALL|CHANGELOG)$' "$work/list" > "$said"
result "nothing of its own runs while it is installed"
awk '$NF !~ /^\./ && ($NF !~ /^usr\// || $3 != "root" || $4 != "root" ||
    ($1 !~ /^l/ && (substr($1, 6, 1) == "w" || substr($1, 9, 1) == "w")))' "$work/list" > "$said"
[ ! -s "$said" ]
result "only files under /usr, which only root can change"

pacman -U --noconfirm "$package" > "$said" 2>&1
result "it can be installed"
# What the packager's own check calls an error. What it warns of is only shown.
namcap "$package" > "$work/namcap" 2>&1
sed 's/^/        /' "$work/namcap"
! grep ' E: ' "$work/namcap" > "$said"
result "Arch's own check finds no error"
file /usr/bin/seaglass "$keeper" > "$said"
[ "$(grep -c ', stripped' "$said")" = 2 ]
result "the program is stripped"
! readelf -d /usr/bin/seaglass "$keeper" | grep -iE 'r(un)?path' > "$said"
result "it uses the system's libraries"
! grep -aoE "(/home/$user|$PWD)[ -~]{0,80}" /usr/bin/seaglass "$keeper" > "$said"
result "it holds no paths of the machine it was built on"
desktop-file-validate /usr/share/applications/seaglass.desktop > "$said" 2>&1
result "the entry in the menu"
appstreamcli validate --no-net /usr/share/metainfo/io.github.kutaibashi.Seaglass.metainfo.xml > "$said" 2>&1
result "the description for software centres"
for voice in english.tzf.gz arabic.tzf.gz tongues.bin.gz pauses.onnx.gz; do
    [ -s "/usr/share/seaglass/voice/$voice" ] || echo "$voice"
done > "$said"
[ ! -s "$said" ]
result "what understands speech is there"
sed -n 's/^== //p' /usr/share/licenses/seaglass/copyright | sed 's/ (.*//; s/ standard library//' > "$work/licences"
sed 's/ standard library//' "$names" | grep -vxFf "$work/licences" > "$said"
[ ! -s "$said" ] && [ -s "$names" ]
result "the licences of everything inside"

as_user() {
    runuser -u "$user" -- env -u XDG_RUNTIME_DIR HOME="/home/$user" "$@"
}
as_user LANG=C.UTF-8 seaglass --version > "$said" 2>&1
[ "$(cat "$said")" = "seaglass $version" ]
result "--version"
as_user LANG=ar_SY.UTF-8 seaglass --help > "$said" 2>&1
grep -q 'seaglass \[المجلد\]' "$said"
result "--help in Arabic"

# A shell that paints: what it prints must be in the picture. It also tells who
# keeps it.
mkdir -p build
cat > build/arch-shell <<'SHELL'
#!/bin/sh
echo "$PPID" > build/arch-kept-by
printf '\033[48;2;255;0;255m%60s\033[0m\n' ""
printf 'السلام عليكم، هذه Seaglass على Arch.\n'
exec sleep 60
SHELL
cat > build/arch-inside.sh <<'INSIDE'
#!/bin/sh
SEAGLASS_TEST_UPDATES="" SHELL=$PWD/build/arch-shell /usr/bin/seaglass "$PWD" &
app=$!
sleep 8
grim build/arch.png
# The window is killed. Its session belongs to the program that keeps it.
kill -KILL "$app"
sleep 1
keeper=$(cat build/arch-kept-by)
readlink "/proc/$keeper/exe" > build/arch-keeper
kill "$keeper"
swaymsg exit
INSIDE
chmod +x build/arch-shell build/arch-inside.sh
printf 'output * resolution 3840x2160 scale 2\ndefault_border none\nexec build/arch-inside.sh\n' > build/arch-sway
rm -f build/arch.png build/arch-keeper build/arch-kept-by
runtime=$(mktemp -d)
chown -R "$user" "$runtime" build
# With settings, it doesn't ask what a first start asks.
as_user mkdir -p "/home/$user/.config/seaglass"
printf 'beginning = "known"\n' | as_user tee "/home/$user/.config/seaglass/settings.toml" > /dev/null
as_user XDG_RUNTIME_DIR="$runtime" LANG=C.UTF-8 QT_QPA_PLATFORM=wayland \
    WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
    timeout 60 dbus-run-session sway -c build/arch-sway > "$said" 2>&1
python3 -I -c "
from PIL import Image
image = Image.open('build/arch.png').convert('RGB').resize((960, 540))
painted = sum(1 for red, green, blue in image.getdata() if red > 200 and green < 80 and blue > 200)
print(painted, 'points are painted')
raise SystemExit(painted < 500)" >> "$said" 2>&1
result "it starts on a desktop and shows what a shell prints"
cat build/arch-keeper > "$said" 2>&1
[ "$(cat "$said")" = "$keeper" ]
result "a session goes on when the window is killed, with the program that was installed"

[ "$bad" = 0 ] && echo "the package is good"
exit "$bad"
