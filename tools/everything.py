#!/usr/bin/env python3
"""Tries every feature of the terminal and says, one by one, whether it works.

    tools/everything.py [--claude FOLDER] [--speed BIG-TEXT-FILE]

    --claude FOLDER   also the real Claude Code, in a folder that it trusts already.
                      It asks six short questions on the cheapest model.
    --speed FILE      also the speed, on the real screen. Leave the keyboard alone.
    --self-test       only looks whether this run would notice a fault

tests/features.txt names the features and what proves each one.
"""

import argparse
import json
import os
import pathlib
import re
import subprocess
import sys
import xml.etree.ElementTree as xml

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "build/everything"
KINDS = ("core", "window", "tour", "package", "claude", "speed")


class Results:
    """What the tests said: for each kind, its tests and whether they passed."""

    def __init__(self):
        self.found = {kind: {} for kind in KINDS}
        self.tried = set()

    def add(self, kind, name, passed):
        self.found[kind][name] = self.found[kind].get(name, True) and passed


def features(text):
    """The areas with their features, each with its proofs."""
    areas = []
    for number, line in enumerate(text.splitlines(), 1):
        if not line.strip() or (line.startswith("#") and not line.startswith("## ")):
            continue
        if line.startswith("## "):
            areas.append((line[3:], []))
        elif not line.startswith(" "):
            areas[-1][1].append((line, []))
        else:
            kind, _, name = line.strip().partition(" ")
            if kind not in KINDS:
                sys.exit(f"tests/features.txt, line {number}: nothing is known about '{kind}'")
            areas[-1][1][-1][1].append((kind, name))
    return areas


def judge(areas, results):
    """Says for every feature how it stands. Returns the lines and the faults."""
    lines, faults, used = [], [], set()
    counts = {"ok": 0, "FAILED": 0, "not tried": 0}
    for area, listed in areas:
        lines.append(f"\n{area}")
        for feature, proofs in listed:
            state, why = "ok", []
            if not proofs:
                state, why = "FAILED", ["nothing proves it"]
            for kind, name in proofs:
                if kind not in results.tried:
                    state = "not tried" if state == "ok" else state
                    continue
                known = results.found[kind]
                if kind == "speed":
                    figure, limit = name.split()
                    matching = [figure] if figure in known else []
                    passed = bool(matching) and known[figure] <= float(limit)
                    shown = f"{figure} is {known.get(figure)}, not under {limit}"
                else:
                    # A proof of the core may stand for all tests that begin so.
                    matching = [test for test in known if test == name or (kind == "core" and test.startswith(name))]
                    wrong = [test for test in matching if not known[test]]
                    passed = bool(matching) and not wrong
                    shown = f"{kind}: {', '.join(wrong) if wrong else name + ' does not exist'}"
                used.update((kind, test) for test in matching)
                if not passed:
                    state = "FAILED"
                    why.append(shown)
            counts[state] += 1
            lines.append(f"  {state:<10}{feature}")
            lines += [f"            {reason}" for reason in why]
            faults += [f"{feature}: {reason}" for reason in why]
    stray = [f"{kind} {name}" for kind in KINDS if kind != "speed"
             for name in results.found[kind] if (kind, name) not in used]
    faults += [f"no feature in tests/features.txt names this test: {name}" for name in stray]
    return lines, faults, counts


def run(*words, log, seconds=1800, **more):
    """Runs a program and keeps what it says."""
    surroundings = {**os.environ, "PATH": f"{pathlib.Path.home()}/.cargo/bin:{os.environ.get('PATH', '')}",
                    "RUSTUP_AUTO_INSTALL": "0", "CARGO_TERM_COLOR": "never", **more}
    done = subprocess.run(words, cwd=ROOT, env=surroundings, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          text=True, errors="replace", timeout=seconds, check=False)
    (OUT / log).write_text(done.stdout, encoding="utf-8")
    return done


def core(results):
    done = run("cargo", "nextest", "run", "--workspace", "--locked", "--no-fail-fast", "--status-level", "all",
               "--final-status-level", "none", log="core.log")
    for state, name in re.findall(r"^ +(PASS|FAIL|SKIP|TIMEOUT|SIG\w+|ABORT)\b.*?(?:\) |\] +)([a-z]+(?:::\w+)? \S+)$", done.stdout, re.M):
        if state != "SKIP":
            results.add("core", name.replace(" tests::", " ").replace("::tests::", "::"), state == "PASS")
    results.tried.add("core")
    return done.returncode == 0


def window(results):
    said = OUT / "window"
    said.mkdir(exist_ok=True)
    tests = sorted(file.stem for file in (ROOT / "app/tests").glob("tst_*.cpp"))
    home = ROOT / "build/app/home"
    for test in tests:
        report = said / f"{test}.xml"
        report.unlink(missing_ok=True)
        try:
            done = run("dbus-run-session", "--config-file=app/tests/bus.conf", "--", f"build/app/{test}",
                       "-o", f"{report},junitxml", "-o", "-,txt", log=f"window/{test}.log", seconds=300,
                       QT_QPA_PLATFORM="offscreen", SEAGLASS_TEST_BUS="1", SEAGLASS_TEST_UPDATES="", HOME=str(home),
                       XDG_DATA_HOME=str(home / "data"), XDG_CONFIG_HOME=str(home / "config"))
            ended = done.returncode
        except subprocess.TimeoutExpired:
            ended = -1
        name = test.removeprefix("tst_")
        cases = xml.parse(report).iter("testcase") if report.is_file() else []
        failed = False
        for case in cases:
            title = case.get("name").partition("(")[0]
            if title in ("initTestCase", "cleanupTestCase"):
                continue
            wrong = case.find("failure") is not None or case.find("error") is not None or case.find("skipped") is not None
            failed = failed or wrong
            results.add("window", f"{name} {title}", not wrong)
        if ended != 0 and not failed:
            results.add("window", f"{name} (it broke off: {ended})", False)
    done = run("ctest", "--test-dir", "build", "-R", "^words$", log="window/words.log")
    results.add("window", "words all", done.returncode == 0)
    results.tried.add("window")


def said(results, kind, text):
    """Takes lines such as 'ok     what' and 'FAILED what'."""
    for state, name in re.findall(r"^(ok|FAILED) +(.+?)(?: \(\d+ s\))?$", text, re.M):
        # What was copied is told behind the name.
        results.add(kind, name.partition(": Some(")[0], state == "ok")
    results.tried.add(kind)


def ended_well(results, kind, done):
    """A run that breaks off must not look like one that passed."""
    if done.returncode != 0 and all(results.found[kind].values()):
        results.add(kind, f"(it broke off: {done.returncode})", False)


def everything(wishes):
    OUT.mkdir(parents=True, exist_ok=True)
    results = Results()
    print("building", flush=True)
    for words in (["cmake", "-S", ".", "-B", "build", "-G", "Ninja"], ["cmake", "--build", "build", "--target", "all", "package"]):
        if (done := run(*words, log="build.log")).returncode != 0:
            sys.exit(f"it does not build:\n{done.stdout[-3000:]}")
    print("the core", flush=True)
    core(results)
    print("the window", flush=True)
    window(results)
    print("a day in the window", flush=True)
    done = run("sh", "tools/tour.sh", log="tour.log")
    for state, name in re.findall(r"^(PASS|FAIL!|SKIP) +: Tour::(\w+)\(\)", done.stdout, re.M):
        if name not in ("initTestCase", "cleanupTestCase"):
            results.add("tour", re.sub(r"([A-Z])", lambda letter: "-" + letter[1].lower(), name), state == "PASS")
    results.tried.add("tour")
    ended_well(results, "tour", done)
    print("the package", flush=True)
    done = run("sh", "tools/check-package.sh", log="package.log")
    said(results, "package", done.stdout)
    ended_well(results, "package", done)
    if wishes.claude:
        print("the real Claude Code", flush=True)
        done = run("sh", "tools/check-claude.sh", wishes.claude, log="claude.log")
        # A failure shows the screen, too. Only the check's own lines have a time.
        said(results, "claude", "\n".join(line for line in done.stdout.splitlines() if line.endswith(" s)")))
        ended_well(results, "claude", done)
    if wishes.speed:
        print("the speed", flush=True)
        done = run("build/app/figures", wishes.speed, log="speed.log")
        line = next((line for line in done.stdout.splitlines() if line.startswith("{")), "{}")
        results.found["speed"] = json.loads(line)
        results.tried.add("speed")
    return results


def self_test():
    """Three faults that must never pass unseen, and a run without one."""
    areas = features("## A\none\n    core a::b\n    window c d\ntwo\n    claude e\n")
    good = Results()
    good.tried = {"core", "window"}
    good.found["core"] = {"a::bc": True, "a::bd": True}
    good.found["window"] = {"c d": True}
    lines, faults, counts = judge(areas, good)
    assert not faults and counts == {"ok": 1, "FAILED": 0, "not tried": 1}, (lines, faults)
    good.found["core"]["a::bd"] = False
    assert judge(areas, good)[1] == ["one: core: a::bd"]
    good.found["core"] = {}
    assert judge(areas, good)[1] == ["one: core: a::b does not exist"]
    good.found["core"] = {"a::b": True, "x": True}
    assert judge(areas, good)[1] == ["no feature in tests/features.txt names this test: core x"]
    assert judge(features("## A\none\n"), good)[2]["FAILED"] == 1
    fast = Results()
    fast.tried = {"speed"}
    fast.found["speed"] = {"ms": 9.0}
    assert judge(features("## A\none\n    speed ms 8\n"), fast)[2]["FAILED"] == 1
    assert judge(features("## A\none\n    speed ms 10\n"), fast)[2]["ok"] == 1
    print("it would notice")


def main():
    wishes = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    wishes.add_argument("--claude", metavar="FOLDER")
    wishes.add_argument("--speed", metavar="FILE")
    wishes.add_argument("--self-test", action="store_true")
    wishes = wishes.parse_args()
    if wishes.self_test:
        self_test()
        return
    areas = features((ROOT / "tests/features.txt").read_text(encoding="utf-8"))
    results = everything(wishes)
    lines, faults, counts = judge(areas, results)
    tests = sum(len(found) for found in results.found.values())
    end = f"\n{sum(counts.values())} features: {counts['ok']} work, {counts['FAILED']} failed, {counts['not tried']} not tried ({tests} tests)"
    text = "\n".join(lines) + "\n" + end
    if faults:
        text += "\n\nFaults:\n" + "\n".join(f"  {fault}" for fault in faults)
    print(text)
    (OUT / "report.txt").write_text(text + "\n", encoding="utf-8")
    sys.exit(1 if faults else 0)


if __name__ == "__main__":
    main()
