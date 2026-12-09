"""tools/bump.py: set both crates, and both lockfiles, to one version.

    python tools/bump.py 0.1.0

lib/rust and lib/python are separate crates with separate lockfiles. A release tag v<version> must equal both
versions, and release.yml builds with --locked, so all four files have to move together. This does that, then
reads the versions back through cargo. It does not commit and it does not tag.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CRATES = [("lib/rust", "corewsp"), ("lib/python", "corewsp-py")]  # the core first: the bindings depend on it
PACKAGE_VERSION = re.compile(r'(?m)^(\[package\]$(?:\n(?!\[).*)*?\nversion = )"[^"]*"')


def cargo_version(crate_dir, name):
    out = subprocess.run(["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
                         cwd=crate_dir, check=True, capture_output=True, text=True).stdout
    return next(p["version"] for p in json.loads(out)["packages"] if p["name"] == name)


def main(argv):
    if len(argv) != 1 or not re.fullmatch(r"\d+\.\d+\.\d+", argv[0]):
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
    print(f"next: commit, then tag v{version} on main to release")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
