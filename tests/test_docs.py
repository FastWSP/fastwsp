"""The repository's documents refer only to the repository, and only to capabilities that exist.

The README, the design specification, the two notebooks, the attributions and the changelog are read on GitHub, and the
README also on crates.io, PyPI and npm. Each link into the repository, relative or by its GitHub URL, must name a file
that is here, and a heading there when it names one; each capability code must be one the registry holds; and no
document may point at a file outside the repository. The changelog holds each version once, newest first, under an
Unreleased section being written for the next.
"""
import json
import re
import unittest
from pathlib import Path

import fastwsp
import fastwsp.registry

ROOT = Path(__file__).resolve().parents[1]
DOCS = ["README.md", "FASTWSP-SPEC-LLD.md", "FASTWSP-NOTEBOOK.ipynb", "FASTWSP-SCAFFOLD.ipynb", "ATTRIBUTIONS.md",
        "CHANGELOG.md"]
REPO_URL = "https://github.com/FastWSP/fastwsp/blob/main/"

LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
_PREFIXES = "|".join(sorted({c.module.upper() for c in fastwsp.registry.capabilities()}, key=len, reverse=True))
# The tail of a longer dashed name is no code: the file name FASTWSP-DETERMINISM-SCORE-INDEX.csv, which the changelog
# of older releases holds, names no capability of the module `score`.
CODE = re.compile(rf"(?<![A-Z0-9]-)\b(?:{_PREFIXES})-[A-Z0-9]+(?:-[A-Z0-9]+)*\b")
FENCE = re.compile(r"^```.*?^```", re.S | re.M)
HEADING = re.compile(r"^#{1,6} (.+)$", re.M)
SECTION = re.compile(r"^## (.+)$", re.M)
VERSION = re.compile(r"(\d+)\.(\d+)\.(\d+)(?:-rc\.(\d+))?")
# Signs of a reference to something outside the repository: private notes or a local path.
OUTSIDE = re.compile(r"_WIP|/Users/|/home/|/private/|file://")


def present():
    """The documents that exist; test_every_document_exists reports any that do not."""
    return [name for name in DOCS if (ROOT / name).is_file()]


def read(name, prose_only=False):
    """A document's text. Of a notebook: its markdown cells, and unless `prose_only` its code and stored output."""
    text = (ROOT / name).read_text(encoding="utf-8")
    if not name.endswith(".ipynb"):
        return text
    parts = []
    for cell in json.loads(text)["cells"]:
        if cell["cell_type"] == "markdown" or not prose_only:
            parts.append("".join(cell["source"]))
        if not prose_only:
            parts += ["".join(o.get("text", "")) for o in cell.get("outputs", [])]
    return "\n".join(parts)


def link_targets(name, fragments=False):
    """Every link target outside code, without its #fragment, or with `fragments` as (target, fragment) pairs."""
    targets = [target.partition("#") for target in LINK.findall(FENCE.sub("", read(name, prose_only=True)))]
    return [(t, f) for t, _, f in targets] if fragments else [t for t, _, _ in targets]


def headings(name):
    """The anchors GitHub gives the headings of a Markdown file: lowercased, punctuation dropped, spaces as dashes."""
    text = FENCE.sub("", (ROOT / name).read_text(encoding="utf-8"))
    return {re.sub(r"[^\w\- ]", "", h.strip().lower()).replace(" ", "-") for h in HEADING.findall(text)}


class Docs(unittest.TestCase):
    def test_every_document_exists(self):
        for name in DOCS:
            with self.subTest(doc=name):
                self.assertTrue((ROOT / name).is_file(), name + " is missing")

    def test_relative_links_name_files_in_the_repository(self):
        for name in present():
            for target in link_targets(name):
                if not target or re.match(r"[a-z][a-z0-9+.-]*:", target):
                    continue  # a fragment within the page, or an absolute URL
                with self.subTest(doc=name, link=target):
                    self.assertTrue((ROOT / name).parent.joinpath(target).resolve().is_file())

    def test_links_to_this_repository_on_github_name_files_in_it(self):
        for name in present():
            for target in link_targets(name):
                if target.startswith(REPO_URL):
                    with self.subTest(doc=name, link=target):
                        self.assertTrue((ROOT / target[len(REPO_URL):]).is_file())

    def test_links_to_a_heading_name_one_that_exists(self):
        for name in present():
            for target, fragment in link_targets(name, fragments=True):
                if not fragment:
                    continue
                if target.startswith(REPO_URL):
                    page = target[len(REPO_URL):]
                elif target == REPO_URL.split("/blob/")[0]:
                    page = "README.md"
                elif target and not re.match(r"[a-z][a-z0-9+.-]*:", target):
                    page = str((ROOT / name).parent.joinpath(target).resolve().relative_to(ROOT))
                elif not target:
                    page = name
                else:
                    continue  # another site
                if page.endswith(".md"):
                    with self.subTest(doc=name, link=f"{target}#{fragment}"):
                        self.assertIn(fragment, headings(page))

    def test_capability_codes_exist(self):
        codes = {c.code for c in fastwsp.registry.capabilities()}
        for name in present():
            with self.subTest(doc=name):
                self.assertEqual(sorted(set(CODE.findall(read(name))) - codes), [], "codes the registry does not hold")

    def test_every_credited_name_is_in_the_attributions(self):
        attributions = read("ATTRIBUTIONS.md")
        for c in fastwsp.registry.capabilities():
            names = re.findall(r"[A-ZÀ-Ý][\w'’-]+", c.credit)
            years = re.findall(r"\b(?:19|20)\d\d\b", c.credit)
            with self.subTest(code=c.code, credit=c.credit):
                self.assertEqual([n for n in names + years if n not in attributions], [])

    def test_the_changelog_holds_each_version_once_newest_first(self):
        # An Unreleased section, being written for the next version, comes first if there is one; then one section a
        # version, newest first, a candidate before its release. The version the packages carry has its section, with or
        # without an Unreleased one above it: tools/bump.py names that one after the version it sets, and the version
        # before keeps its own.
        sections = SECTION.findall(FENCE.sub("", read("CHANGELOG.md")))
        self.assertNotIn("Unreleased", sections[1:], "an Unreleased section comes first, and only once")
        versions = [s for s in sections if s != "Unreleased"]
        for v in versions:
            self.assertRegex(v, VERSION.pattern + "$")

        def order(v):
            x, y, z, rc = VERSION.fullmatch(v).groups()
            return int(x), int(y), int(z), rc is None, int(rc or 0)

        self.assertEqual(versions, sorted(set(versions), key=order, reverse=True), "each version once, newest first")
        self.assertIn(fastwsp.__version__, versions, "the version the packages carry has its entry")

    def test_nothing_points_outside_the_repository(self):
        for name in present():
            for number, line in enumerate(read(name).splitlines(), 1):
                if OUTSIDE.search(line):
                    with self.subTest(doc=name, line=number):
                        self.fail(f"{name}:{number}: {line.strip()[:120]}")


if __name__ == "__main__":
    unittest.main()
