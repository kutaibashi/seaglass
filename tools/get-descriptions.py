#!/usr/bin/env python3
"""Fetches what commands do, one line each, from tldr-pages (CC BY 4.0).

Run it from the project's folder. It writes crates/explain/data/tldr.tsv: the
name, what it does in English, and the same in Arabic or nothing.
"""
import io
import pathlib
import re
import sys
import urllib.request
import zipfile

FROM = "https://github.com/tldr-pages/tldr/releases/latest/download/"
TO = pathlib.Path("crates/explain/data/tldr.tsv")
LONGEST = 110


def pages(archive):
    """The first line of what each page says about its command."""
    with urllib.request.urlopen(FROM + archive, timeout=60) as answer:
        files = zipfile.ZipFile(io.BytesIO(answer.read()))
    found = {}
    # What is only for Linux counts more than what is for all.
    for folder in ("common/", "linux/"):
        for name in files.namelist():
            if not name.startswith(folder) or not name.endswith(".md"):
                continue
            text = files.read(name).decode("utf-8")
            title = re.search(r"^# (.+)$", text, re.M)
            about = re.search(r"^> (.+)$", text, re.M)
            if title and about:
                words = re.sub(r"`([^`]*)`", r"\1", about[1])
                words = re.sub(r"\s+", " ", words).strip()
                found[title[1].strip()] = words
    return found


def main():
    if not pathlib.Path("tools").is_dir():
        sys.exit("Run this from the project's folder.")
    english, arabic = pages("tldr-pages.en.zip"), pages("tldr-pages.ar.zip")
    lines = []
    for name in sorted(english):
        # Where one page only leads to another, there is nothing to say.
        if not re.fullmatch(r"[a-z0-9][a-z0-9._+-]*( [a-z][a-z0-9-]*)?", name) or "alias of" in english[name]:
            continue
        words = english[name]
        if len(words) > LONGEST or "\t" in words:
            continue
        other = arabic.get(name, "")
        lines.append(f"{name}\t{words}\t{other if len(other) <= LONGEST else ''}")
    TO.parent.mkdir(parents=True, exist_ok=True)
    TO.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(len(lines), "commands,", sum(1 for line in lines if line.split("\t")[2]), "in Arabic,", TO.stat().st_size // 1024, "KB")


main()
