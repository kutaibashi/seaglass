#!/bin/sh
# Proves the package for Fedora: looks at everything in it, installs it and starts
# the program on a hidden screen. Only for a machine that is thrown away afterwards,
# such as the one of .github/workflows/fedora.yml, and as root.
#
#   tools/check-rpm.sh USER       the program runs as this user
set -u
[ -f CMakeLists.txt ] && [ $# = 1 ] || { echo "start it in the project's folder, with a user" >&2; exit 2; }
[ "${CI:-}" = true ] || { echo "it installs things: only for a machine that is thrown away" >&2; exit 2; }
user=$1
version=$(sed -n 's/^project(seaglass VERSION \([0-9.]*\).*/\1/p' CMakeLists.txt)
fedora=$(rpm -E '%{dist}')
package=build/seaglass-$version-1$fedora.x86_64.rpm
said=$(mktemp)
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
[ "$(rpm -qp --qf '%{NAME} %{VERSION} %{ARCH}' "$package")" = "seaglass $version x86_64" ]
result "its name and version"
rpm -qp --requires "$package" > build/rpm-needs
for need in ibm-plex-mono-fonts ibm-plex-sans-fonts ibm-plex-sans-arabic-fonts qt6-qtdeclarative qt6-qtwayland \
    libQt6Quick libKF6WindowSystem; do
    grep -q "^$need" build/rpm-needs || echo "$need"
done > "$said"
[ ! -s "$said" ]
result "it says what it needs"
rpm -qp --recommends "$package" > "$said"
grep -q google-noto-naskh-arabic-fonts "$said" && grep -q layer-shell-qt "$said"
result "it recommends the other Arabic font and what lets a window drop down"
rpm -qp --scripts "$package" > "$said"
[ ! -s "$said" ]
result "nothing of its own runs while it is installed"
rpm -qp --qf '[%{FILENAMES} %{FILEUSERNAME} %{FILEGROUPNAME} %{FILEMODES:perms}\n]' "$package" |
    awk '$1 !~ /^\/usr\// || $2 != "root" || $3 != "root" || ($4 !~ /^l/ && (substr($4, 6, 1) == "w" || substr($4, 9, 1) == "w"))' > "$said"
[ ! -s "$said" ]
result "only files under /usr, which only root can change"
rpm -qlp "$package" | grep -xE '/usr/(bin|libexec|share(/(applications|metainfo|licenses|icons|icons/hicolor))?)' > "$said"
[ ! -s "$said" ]
result "it claims no folder of the system"

dnf install -y "./$package" > "$said" 2>&1
result "it can be installed"
file /usr/bin/seaglass /usr/libexec/seaglass-keeper > "$said"
[ "$(grep -c ', stripped' "$said")" = 2 ]
result "the program is stripped"
! readelf -d /usr/bin/seaglass /usr/libexec/seaglass-keeper | grep -iE 'r(un)?path' > "$said"
result "it uses the system's libraries"
! grep -aoE "(/home/$user|$PWD)[ -~]{0,80}" /usr/bin/seaglass /usr/libexec/seaglass-keeper > "$said"
result "it holds no paths of the machine it was built on"
desktop-file-validate /usr/share/applications/seaglass.desktop > "$said" 2>&1
result "the entry in the menu"
appstreamcli validate --no-net /usr/share/metainfo/io.github.kutaibashi.Seaglass.metainfo.xml > "$said" 2>&1
result "the description for software centres"
for voice in english.tzf.gz arabic.tzf.gz tongues.bin.gz pauses.onnx.gz; do
    # Fedora takes the date out of what is packed so.
    ours=$(gzip -dc "third-party/voices/$voice" | sha256sum)
    [ "$(gzip -dc "/usr/share/seaglass/voice/$voice" | sha256sum)" = "$ours" ] || echo "$voice"
done > "$said"
[ ! -s "$said" ]
result "what understands speech is there"
sed -n 's/^== //p' /usr/share/licenses/seaglass/copyright | sed 's/ (.*//; s/ standard library//' > build/rpm-licences
sed 's/ standard library//' build/copyright-names | grep -vxFf build/rpm-licences > "$said"
[ ! -s "$said" ] && [ -s build/copyright-names ]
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

# A shell that paints: what it prints must be in the picture.
cat > build/rpm-shell <<'SHELL'
#!/bin/sh
printf '\033[48;2;255;0;255m%60s\033[0m\n' ""
printf 'السلام عليكم، هذه Seaglass على Fedora.\n'
exec sleep 60
SHELL
chmod +x build/rpm-shell
# Sway draws without a graphics card. Fedora's KWin does too, but it crashes when
# it is asked for a picture there.
cat > build/rpm-inside.sh <<'INSIDE'
#!/bin/sh
SHELL=$PWD/build/rpm-shell /usr/bin/seaglass &
app=$!
sleep 8
grim build/fedora.png
kill "$app"
swaymsg exit
INSIDE
chmod +x build/rpm-inside.sh
printf 'output * resolution 3840x2160 scale 2\ndefault_border none\nexec build/rpm-inside.sh\n' > build/rpm-sway
rm -f build/fedora.png
runtime=$(mktemp -d)
chown "$user" "$runtime" build
# With settings, it doesn't ask what a first start asks. Nothing goes on afterwards.
as_user mkdir -p "/home/$user/.config/seaglass"
printf 'beginning = "known"\nkeep_running = false\n' | as_user tee "/home/$user/.config/seaglass/settings.toml" > /dev/null
as_user XDG_RUNTIME_DIR="$runtime" LANG=C.UTF-8 QT_QPA_PLATFORM=wayland \
    WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
    timeout 60 dbus-run-session sway -c build/rpm-sway > "$said" 2>&1
python3 -I -c "
from PIL import Image
image = Image.open('build/fedora.png').convert('RGB').resize((960, 540))
painted = sum(1 for red, green, blue in image.getdata() if red > 200 and green < 80 and blue > 200)
print(painted, 'points are painted')
raise SystemExit(painted < 500)" >> "$said" 2>&1
result "it starts on a desktop and shows what a shell prints"

[ "$bad" = 0 ] && echo "the package is good"
exit "$bad"
