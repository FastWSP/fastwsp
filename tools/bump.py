"""tools/bump.py: set every crate, every lockfile, the npm package and the changelog to one version.

    python tools/bump.py 0.1.0
    python tools/bump.py --forms 1.0.0-rc.1

A version is X.Y.Z, or X.Y.Z-rc.N for a release candidate, which cargo and pip take only when asked for it.

lib/rust, lib/python and lib/js are separate crates with separate lockfiles, and lib/js/package.json is the npm
package. A release tag v<version> must equal every one of those versions, and check.yml builds with --locked, so all
seven files have to move together. This does that, then reads the crate versions back through cargo. host/rust, the
host line's crate, holds the core by path, so its lockfile records the core's version and is brought up to it too; its
own version is the host line's, and this leaves it as it is. The host packages work with one line of the core, X.Y
before 1.0.0 and X after, and refuse a core of another; when the version begins a new line, this moves the line they
name in their manifests, their checks and their READMEs to it, refusing, changing nothing, if one of those places does
not read as it should. It also names
CHANGELOG.md's Unreleased section after the version, and refuses, changing nothing, when there is no such section at
the changelog's top or the version has an entry already: each version says what it changes. It does not commit and it
does not tag.

With --forms it changes nothing and prints, as name=value lines for the release workflow, the forms the version takes
where it is published: its PEP 440 form, which the wheels and the sdist carry (1.0.0rc1, as maturin writes it); its
npm dist-tag, next for a candidate, so that latest stays the last release; and whether it is a prerelease.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CRATES = [("lib/rust", "fastwsp"), ("lib/python", "fastwsp-py"), ("lib/js", "fastwsp-js")]  # the core first
HOST_LOCKS = ["host/rust"]  # crates of the host line that hold the core by path: their lockfiles move, not their versions
# Where the host packages name the core line they work with: (file, pattern, what it becomes), each matched exactly once.
HOST_LINE = [
    ("host/js/version.js", r'(?m)^export const coreMinor = "[^"]+";$', 'export const coreMinor = "{line}";'),
    ("host/python/src/fastwsp_host/_child.py", r'(?m)^CORE_MINOR = "[^"]+"$', 'CORE_MINOR = "{line}"'),
    ("host/js/package.json", r'"@fastwsp/fastwsp": ">=[^"]*"', '"@fastwsp/fastwsp": ">={line}.0 <{after}.0"'),
    ("host/python/pyproject.toml", r'"fastwsp>=[^,"]+,<[^"]+"', '"fastwsp>={line},<{after}"'),
    ("host/rust/Cargo.toml", r'(?m)^fastwsp = \{ version = "[^"]+", path = "\.\./\.\./lib/rust" \}$',
     'fastwsp = {{ version = "{line}", path = "../../lib/rust" }}'),
    ("host/js/README.md", r"`@fastwsp/fastwsp` [0-9.]+ is its peer", "`@fastwsp/fastwsp` {line} is its peer"),
    ("host/python/README.md", r"`fastwsp` [0-9.]+ is its one dependency", "`fastwsp` {line} is its one dependency"),
    ("host/rust/README.md", r"`fastwsp` [0-9.]+ is its one dependency", "`fastwsp` {line} is its one dependency"),
]
NPM_PACKAGE = "lib/js/package.json"
CHANGELOG = "CHANGELOG.md"
SECTION = re.compile(r"(?m)^## (.+)$")
NPM_VERSION = re.compile(r'(?m)^(  "version": )"[^"]*"')
VERSION = re.compile(r"\d+\.\d+\.\d+(?:-rc\.\d+)?")
PACKAGE_VERSION = re.compile(r'(?m)^(\[package\]$(?:\n(?!\[).*)*?\nversion = )"[^"]*"')


def forms(version):
    """The forms a version takes where it is published."""
    python = re.sub(r"-rc\.(\d+)$", r"rc\1", version)
    candidate = python != version
    return {"python": python, "npm_tag": "next" if candidate else "latest", "prerelease": str(candidate).lower()}


def changelog(text, version):
    """The changelog `text` with its Unreleased section named `version`; a ValueError says why it cannot be."""
    sections = SECTION.findall(text)
    if version in sections:
        raise ValueError(f"{CHANGELOG} has an entry for {version} already")
    if sections[:1] != ["Unreleased"]:
        raise ValueError(f"{CHANGELOG} has no Unreleased section at its top: write there what {version} changes")
    return SECTION.sub(f"## {version}", text, count=1)


def core_line(version):
    """The line of the core a version is on, and the next: X.Y before 1.0.0, X from it."""
    major, minor = (int(p) for p in version.split(".")[:2])
    return (f"0.{minor}", f"0.{minor + 1}") if major == 0 else (str(major), str(major + 1))


def host_line(version):
    """Each HOST_LINE file's text naming `version`'s line; a ValueError names a place that does not read."""
    line, after = core_line(version)
    out = {}
    for path, pattern, form in HOST_LINE:
        text, n = re.subn(pattern, form.format(line=line, after=after), (ROOT / path).read_text(encoding="utf-8"))
        if n != 1:
            raise ValueError(f"{path} names the core line {n} times where it should once ({pattern})")
        out[path] = text
    return out


def cargo_version(crate_dir, name):
    out = subprocess.run(["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
                         cwd=crate_dir, check=True, capture_output=True, text=True).stdout
    return next(p["version"] for p in json.loads(out)["packages"] if p["name"] == name)


def main(argv):
    if len(argv) == 2 and argv[0] == "--forms" and VERSION.fullmatch(argv[1]):
        for name, value in forms(argv[1]).items():
            print(f"{name}={value}")
        return 0
    if len(argv) != 1 or not VERSION.fullmatch(argv[0]):
        print(__doc__, file=sys.stderr)
        return 2
    version = argv[0]
    try:
        notes = changelog((ROOT / CHANGELOG).read_text(encoding="utf-8"), version)
    except ValueError as refusal:
        print(f"bump: {refusal}", file=sys.stderr)
        return 1
    core = PACKAGE_VERSION.search((ROOT / CRATES[0][0] / "Cargo.toml").read_text(encoding="utf-8"))
    was = re.search(r'"([^"]*)"$', core.group(0)).group(1)
    hosts = {}
    if core_line(was) != core_line(version):
        try:
            hosts = host_line(version)
        except ValueError as refusal:
            print(f"bump: {refusal}", file=sys.stderr)
            return 1
    for directory, name in CRATES:
        crate = ROOT / directory
        manifest = crate / "Cargo.toml"
        text, n = PACKAGE_VERSION.subn(rf'\g<1>"{version}"', manifest.read_text(encoding="utf-8"), count=1)
        if n != 1:
            print(f"bump: no [package] version in {manifest.relative_to(ROOT)}", file=sys.stderr)
            return 1
        manifest.write_text(text, encoding="utf-8")
        # Resolving without --locked rewrites the lockfile's entries for the path packages.
        subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"],
                       cwd=crate, check=True, stdout=subprocess.DEVNULL)
    for directory, name in CRATES:
        got = cargo_version(ROOT / directory, name)
        if got != version:
            print(f"bump: {name} reads {got}, not {version}", file=sys.stderr)
            return 1
        print(f"{name} ({directory}) is at {version}, lockfile current")
    for path, text in hosts.items():
        (ROOT / path).write_text(text, encoding="utf-8")
    if hosts:
        print(f"the host packages work with the core's {core_line(version)[0]}, which {version} begins: "
              f"{', '.join(hosts)}")
    for directory in HOST_LOCKS:
        crate = ROOT / directory
        subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"],
                       cwd=crate, check=True, stdout=subprocess.DEVNULL)
        subprocess.run(["cargo", "metadata", "--locked", "--offline", "--format-version", "1"],
                       cwd=crate, check=True, stdout=subprocess.DEVNULL)
        print(f"{directory}: its lockfile holds fastwsp {version}, its own version left to the host line")
    package = ROOT / NPM_PACKAGE
    text, n = NPM_VERSION.subn(rf'\g<1>"{version}"', package.read_text(encoding="utf-8"), count=1)
    if n != 1 or json.loads(text)["version"] != version:
        print(f"bump: no top-level version in {NPM_PACKAGE}", file=sys.stderr)
        return 1
    package.write_text(text, encoding="utf-8")
    print(f"{json.loads(text)['name']} ({NPM_PACKAGE}) is at {version}")
    (ROOT / CHANGELOG).write_text(notes, encoding="utf-8")
    print(f"{CHANGELOG}: its Unreleased section is now {version}")
    print(f"next: commit and push to main; when its check is green, run release.yml on main as the dry run, then tag v{version}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
