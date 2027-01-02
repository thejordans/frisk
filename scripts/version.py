#!/usr/bin/env python3
"""Frisk's version, which stands in three files that must agree.

version.py                  says it
version.py 0.2.0            sets it: the app, the Rust crates and the lock file
version.py 0.2.0-alpha.1    the same for one on the way there: alpha.1, alpha.2 … beta.1 … and then 0.2.0
version.py --check          that the files agree and CHANGELOG.md describes it (CI)
version.py --notes          its description, for the pull request, the tag and the release page

How a version is made: .claude/skills/release/SKILL.md
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO, LOCK = ROOT / "Cargo.toml", ROOT / "Cargo.lock"
PUBSPEC, CHANGES = ROOT / "app/pubspec.yaml", ROOT / "CHANGELOG.md"

NUMBER = re.compile(r"(0|[1-9]\d?)\.(0|[1-9]\d?)\.(0|[1-9]\d?)(?:-(alpha|beta)\.([1-9]|[1-3]\d))?")
IN_CARGO = re.compile(r'(?m)^(version = ")([^"]*)(")$')
IN_PUBSPEC = re.compile(r"(?m)^(version: )(\S+)()$")
IN_LOCK = re.compile(r'(?m)^(name = "frisk_\w+"\nversion = ")([^"]*)(")$')


def build(version):
    """The number phones compare, which must rise with every version: 0.2.0-alpha.1 is 20001, 0.2.0-beta.1 20051,
    0.2.0 20099 and 0.2.1 20199. (0.1.0 went out as 100, before there were any on the way.)"""
    major, minor, patch, stage, n = NUMBER.fullmatch(version).groups()
    last = {"alpha": 0, "beta": 50, None: 99}[stage] + int(n or 0)
    return int(major) * 1_000_000 + int(minor) * 10_000 + int(patch) * 100 + last


def for_phones(version):
    """Apple takes three numbers and nothing more, so what it is on the way to is said by the app itself (Profil)."""
    return f"{version.split('-')[0]}+{build(version)}"


def found(file, pattern):
    return [m[1] for m in pattern.findall(file.read_text(encoding="utf-8"))]


def current():
    return found(CARGO, IN_CARGO)[0]


def put(file, pattern, text):
    old = file.read_text(encoding="utf-8")
    file.write_text(pattern.sub(lambda m: m[1] + text + m[3], old), encoding="utf-8")


def notes(version):
    """What stands under "## 0.2.0", up to the next version, each paragraph on one line: GitHub shows
    every new line in a release or a pull request as one."""
    if not CHANGES.exists():
        return ""
    text = CHANGES.read_text(encoding="utf-8")
    m = re.search(rf"(?ms)^## {re.escape(version)}$\n(.*?)(?=^## |\Z)", text)
    return re.sub(r"(?m)(?<=\S)\n *(?=[^\s#-])", " ", m[1].strip()) if m else ""


def wrong():
    version = current()
    if not NUMBER.fullmatch(version):
        yield f"{version} isn't a version like 0.2.0 or 0.2.0-alpha.1"
        return
    places = [(CARGO, IN_CARGO, version), (LOCK, IN_LOCK, version), (PUBSPEC, IN_PUBSPEC, for_phones(version))]
    for file, pattern, want in places:
        has = found(file, pattern)
        if not has or set(has) != {want}:
            yield f"{file.relative_to(ROOT)} says {', '.join(sorted(set(has))) or 'nothing'}, not {want}"
    if not notes(version):
        yield f'CHANGELOG.md has nothing under "## {version}"'


def main(args):
    if not args:
        print(current())
    elif args == ["--check"]:
        problems = list(wrong())
        if problems:
            sys.exit("\n".join(problems))
        print(f"{current()}: the files agree, and it is described")
    elif args == ["--notes"]:
        text = notes(current())
        if not text:
            sys.exit(f'CHANGELOG.md has nothing under "## {current()}"')
        print(text)
    elif len(args) == 1 and NUMBER.fullmatch(args[0]):
        if build(args[0]) < build(current()):
            sys.exit(f"{args[0]} is lower than {current()}")
        put(CARGO, IN_CARGO, args[0])
        put(LOCK, IN_LOCK, args[0])
        put(PUBSPEC, IN_PUBSPEC, for_phones(args[0]))
        print(f"{args[0]} ({for_phones(args[0])}): now describe it in CHANGELOG.md")
    else:
        sys.exit(__doc__.strip())


if __name__ == "__main__":
    main(sys.argv[1:])
