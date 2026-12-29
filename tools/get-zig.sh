#!/bin/sh
# Fetches the Zig compiler that builds Ghostty's engine into tools/zig/.
# Run it from the project's folder.
set -eu
test -d tools || { echo "Run this from the project's folder." >&2; exit 1; }
if test -x tools/zig/zig; then
  echo "Zig is already here."
  exit 0
fi
mkdir -p tools/zig-download
curl -fL --retry 5 -C - -o tools/zig-download/zig.tar.xz \
  https://ziglang.org/download/0.17.1/zig-x86_64-linux-0.17.1.tar.xz
echo "3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a  tools/zig-download/zig.tar.xz" \
  | sha256sum --check --quiet
mkdir tools/zig
tar -xJf tools/zig-download/zig.tar.xz -C tools/zig --strip-components=1
rm -r tools/zig-download
echo "Zig is ready in tools/zig."
