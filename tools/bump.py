"""tools/bump.py: set every crate, every lockfile, the npm package and the design document to one version.

    python tools/bump.py 0.1.0

lib/rust, lib/python and lib/js are separate crates with separate lockfiles, and lib/js/package.json is the npm
package. A release tag v<version> must equal every one of those versions, and release.yml builds with --locked, so all
seven files have to move together. This does that, then reads the crate versions back through cargo.

The design document carries the same version in its name, SPEC.FASTWSP-LLD-v<version>.md. This renames it with
git mv, sets its version line, and rewrites every reference to its old name in the tracked files. It does not
commit and it does not tag.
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
PACKAGE_VERSION = re.compile(r'(?m)^(\[package\]$(?:\n(?!\[).*)*?\nversion = )"[^"]*"')
SPEC_GLOB = "SPEC.FASTWSP-LLD-*.md"
SPEC_VERSION_LINE = re.compile(r"(?m)^\*\*Version [^*]*\*\*")


def rename_spec(version):
    """Give the design document the release's version: its name, its title, its version line, every reference."""
    specs = sorted(ROOT.glob(SPEC_GLOB))
    if len(specs) != 1:
        raise SystemExit(f"bump: expected one {SPEC_GLOB}, found {[p.name for p in specs]}")
    old = specs[0].stem
    new = f"SPEC.FASTWSP-LLD-v{version}"
    if old != new:
        subprocess.run(["git", "mv", f"{old}.md", f"{new}.md"], cwd=ROOT, check=True)
        tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, check=True, capture_output=True,
                                 text=True).stdout.split("\n")
        for name in tracked:
            path = ROOT / name
            if not name or name.startswith("_WIP/") or not path.is_file():
                continue
            try:
                text = path.read_text(encoding="utf-8")
            except UnicodeDecodeError:
                continue
            if old in text:
                path.write_text(text.replace(old, new), encoding="utf-8")
    spec = ROOT / f"{new}.md"
    text, n = SPEC_VERSION_LINE.subn(f"**Version {version}.**", spec.read_text(encoding="utf-8"), count=1)
    if n != 1:
        raise SystemExit(f"bump: no version line in {spec.name}")
    spec.write_text(text, encoding="utf-8")
    print(f"the design document is {spec.name}")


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
    package = ROOT / NPM_PACKAGE
    text, n = NPM_VERSION.subn(rf'\g<1>"{version}"', package.read_text(encoding="utf-8"), count=1)
    if n != 1 or json.loads(text)["version"] != version:
        print(f"bump: no top-level version in {NPM_PACKAGE}", file=sys.stderr)
        return 1
    package.write_text(text, encoding="utf-8")
    print(f"{json.loads(text)['name']} ({NPM_PACKAGE}) is at {version}")
    rename_spec(version)
    print(f"next: commit, then tag v{version} on main to release")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
