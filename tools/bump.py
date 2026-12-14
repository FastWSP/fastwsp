"""tools/bump.py: set every crate, every lockfile and the npm package to one version.

    python tools/bump.py 0.1.0
    python tools/bump.py --forms 1.0.0-rc.1

A version is X.Y.Z, or X.Y.Z-rc.N for a release candidate, which cargo and pip take only when asked for it.

lib/rust, lib/python and lib/js are separate crates with separate lockfiles, and lib/js/package.json is the npm
package. A release tag v<version> must equal every one of those versions, and check.yml builds with --locked, so all
seven files have to move together. This does that, then reads the crate versions back through cargo. It does not
commit and it does not tag.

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
NPM_PACKAGE = "lib/js/package.json"
NPM_VERSION = re.compile(r'(?m)^(  "version": )"[^"]*"')
VERSION = re.compile(r"\d+\.\d+\.\d+(?:-rc\.\d+)?")
PACKAGE_VERSION = re.compile(r'(?m)^(\[package\]$(?:\n(?!\[).*)*?\nversion = )"[^"]*"')


def forms(version):
    """The forms a version takes where it is published."""
    python = re.sub(r"-rc\.(\d+)$", r"rc\1", version)
    candidate = python != version
    return {"python": python, "npm_tag": "next" if candidate else "latest", "prerelease": str(candidate).lower()}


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
    package = ROOT / NPM_PACKAGE
    text, n = NPM_VERSION.subn(rf'\g<1>"{version}"', package.read_text(encoding="utf-8"), count=1)
    if n != 1 or json.loads(text)["version"] != version:
        print(f"bump: no top-level version in {NPM_PACKAGE}", file=sys.stderr)
        return 1
    package.write_text(text, encoding="utf-8")
    print(f"{json.loads(text)['name']} ({NPM_PACKAGE}) is at {version}")
    print(f"next: commit and push to main; when its check is green, run release.yml on main as the dry run, then tag v{version}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
