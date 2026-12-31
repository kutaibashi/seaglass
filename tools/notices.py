#!/usr/bin/env python3
"""Writes the licences of everything that is built into the program.

    tools/notices.py FILE NAMES

FILE gets the whole text, NAMES what must be in it, one a line.

What the program only uses from the system (Qt, KDE, the fonts) brings its own.
On Windows, Qt stands beside the program, so it is here as well.
"""

import json
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ENGINE = "ghostty-vt-sys"
WINDOWS = os.name == "nt"
# In the sources of the engine, but only used while building.
ONLY_BUILDS = ("aro-", "translate_c-")
OTHERS = """
It contains the work of others, whose licences follow. Many of them give a
choice between two licences; both are here.
"""


def tool(*words):
    path = f"{pathlib.Path.home()}/.cargo/bin{os.pathsep}{os.environ.get('PATH', '')}"
    surroundings = {**os.environ, "PATH": path, "RUSTUP_AUTO_INSTALL": "0"}
    done = subprocess.run(words, cwd=ROOT, env=surroundings, check=True, capture_output=True, text=True)
    return done.stdout


def cargo(*words):
    return tool("cargo", *words)


def inside():
    """The libraries of the core, without those that only help to build it."""
    # On a new computer, only what the build needed is there.
    cargo("fetch", "--locked")
    about = json.loads(cargo("metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform",
                             "x86_64-pc-windows-msvc" if WINDOWS else "x86_64-unknown-linux-gnu"))
    packages = {package["id"]: package for package in about["packages"]}
    needs = {node["id"]: node["deps"] for node in about["resolve"]["nodes"]}
    ours = set(about["workspace_members"])
    left = [one for one in ours if packages[one]["name"] == "bridge"]
    seen = set()
    while left:
        one = left.pop()
        if one in seen:
            continue
        seen.add(one)
        # What a macro is made of isn't in the program, but its own words may be.
        if any("proc-macro" in target["kind"] for target in packages[one]["targets"]):
            continue
        left += [need["pkg"] for need in needs[one] if any(kind["kind"] is None for kind in need["dep_kinds"])]
    return sorted((packages[one] for one in seen - ours), key=lambda package: (package["name"], package["version"]))


def texts(folder):
    """The files with licences right in a folder."""
    names = ("licen", "copying", "unlicense", "notice")
    return sorted(file for file in pathlib.Path(folder).iterdir()
                  if file.is_file() and file.name.lower().startswith(names))


seen = {}


def part(title, about, files):
    if not files:
        sys.exit(f"there is no licence for {title}")
    text = f"\n\n{'=' * 78}\n== {title}\n{'=' * 78}\n{about}\n"
    for file in files:
        words = file.read_text(encoding="utf-8").strip()
        # Many libraries bring the very same text.
        first = seen.setdefault(" ".join(words.split()), title)
        text += f"\n-- {file.name}\n\n{words if first == title else f'The same text as under {first}.'}\n"
    return text


def engine():
    """The folder with the sources that the engine was built from."""
    built = [out for out in (ROOT / "target/release/build" / ENGINE).glob("*/out") if (out / "src/LICENSE").is_file()]
    if not built:
        sys.exit("the engine is not built yet: cmake --build build")
    return max(built, key=lambda out: out.stat().st_mtime)


def main():
    libraries = inside()
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    text = "\n\n".join((ROOT / name).read_text(encoding="utf-8").strip() for name in ("NOTICE", "LICENSE")) + "\n" + OTHERS
    out = engine()
    text += part("Ghostty (libghostty-vt)", "https://ghostty.org", texts(out / "src"))
    text += part("simdutf", "https://github.com/simdutf/simdutf", texts(out / "src/pkg/simdutf/vendor"))
    for folder in sorted((out / "deps").iterdir()):
        if not folder.is_dir() or folder.name.startswith(ONLY_BUILDS):
            continue
        if folder.name.startswith("uucode-"):
            name, about = "uucode", "https://github.com/jacobsandlund/uucode"
        elif (folder / "hwy").is_dir():
            name, about = "highway", "https://github.com/google/highway"
        elif (folder / "release/c").is_dir():
            name, about = "wuffs", "https://github.com/google/wuffs"
        else:
            sys.exit(f"nobody has said yet what this is: {folder}")
        text += part(name, about, texts(folder))
    text += part("Zig standard library", "https://ziglang.org", [ROOT / ("tools/zig-windows/LICENSE" if WINDOWS else "tools/zig/LICENSE")])
    text += part("Lobe Icons", "https://github.com/lobehub/lobe-icons\nThe marks of the AIs. They belong to those who make "
                 "the programs, and only say which one runs.", [ROOT / "packaging/assistants/LICENSE"])
    text += part("tldr-pages", "https://github.com/tldr-pages/tldr", [ROOT / "packaging/tldr/LICENSE"])
    text += part("miniaudio", "https://github.com/mackron/miniaudio", [ROOT / "third-party/miniaudio/LICENSE"])
    text += part("The voices of TinyASR", "https://github.com/dkaraush/tinyasr\nWhat understands speech, under the licence of "
                 "TinyASR. It learned from YODAS (https://huggingface.co/datasets/espnet/yodas), CC BY 3.0.",
                 [ROOT / "third-party/tinyasr/LICENSE"])
    text += part("Silero VAD", "https://github.com/snakers4/silero-vad\nIt hears where speech begins and ends.",
                 [ROOT / "packaging/voices/Silero-LICENSE"])
    rust = pathlib.Path(tool("rustc", "--print", "sysroot").strip())
    # From rustup they lie in the first, from Arch in the second.
    places = [rust / "share/doc" / name / "licenses" for name in ("rust", "rustc")]
    of_rust = next((place for place in places if place.is_dir()), places[0])
    text += part("Rust standard library", "https://www.rust-lang.org", [of_rust / "MIT.txt", of_rust / "Apache-2.0.txt"])
    for library in libraries:
        folder = pathlib.Path(library["manifest_path"]).parent
        about = f"Version {library['version']}, {library['license']}\n{library['repository'] or ''}"
        text += part(library["name"], about, texts(folder))
    if WINDOWS:
        # There it stands beside the program.
        licences = ROOT / "packaging/windows/licences"
        text += part("Windows pseudoconsole (conpty.dll, OpenConsole.exe)", "https://github.com/microsoft/terminal",
                     [licences / "ConPTY.txt"])
        text += part("Qt", "https://www.qt.io\nThe files whose names begin with Qt6, unchanged. The sources are at "
                     "https://download.qt.io/archive/qt/. You may put your own build of them in their place.",
                     [licences / "LGPL-3.0.txt", licences / "GPL-3.0.txt"])
    pathlib.Path(sys.argv[1]).write_text(text, encoding="utf-8")
    names = ["Ghostty", "uucode", "simdutf", "highway", "wuffs", "Zig", "Lobe Icons", "tldr-pages", "miniaudio",
             "The voices of TinyASR", "Silero VAD", "Rust standard library"]
    names += [library["name"] for library in libraries]
    pathlib.Path(sys.argv[2]).write_text("\n".join(names) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
