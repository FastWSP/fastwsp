"""The Rust crate and the Python package keep one shape.

Every module exists in both languages under the same stratum, both crates carry one version, every Rust error
is a Python exception of the same name, and the registry reads the same from Python as the crate holds it.
"""
import importlib
import re
import unittest
from pathlib import Path

import corewsp
from corewsp import _corewsp, registry

ROOT = Path(__file__).resolve().parents[1]
RUST = ROOT / "lib" / "rust"
PYTHON = ROOT / "lib" / "python"
PACKAGE = PYTHON / "corewsp"
# A capability code: a module prefix, then capital words joined by dashes (GROW-NET2WIDER).
_PREFIXES = "|".join(sorted({c.module.upper() for c in registry.capabilities()}, key=len, reverse=True))
CODE = re.compile(rf"\b(?:{_PREFIXES})-[A-Z0-9]+(?:-[A-Z0-9]+)*\b")


def crate_version(manifest):
    match = re.search(r'(?m)^\[package\]$(?:\n(?!\[).*)*?\nversion = "([^"]+)"', manifest.read_text(encoding="utf-8"))
    return match.group(1) if match else None


class Layout(unittest.TestCase):
    def test_both_crates_and_the_package_carry_one_version(self):
        self.assertEqual(crate_version(RUST / "Cargo.toml"), corewsp.__version__)
        self.assertEqual(crate_version(PYTHON / "Cargo.toml"), corewsp.__version__)

    def test_each_stratum_holds_the_same_modules_in_both_languages(self):
        for s in registry.strata():
            with self.subTest(stratum=s.name):
                rust = {p.name for p in (RUST / "src" / s.name).glob("*.rs")}
                python = {p.name for p in (PACKAGE / s.name).glob("*.py")}
                self.assertEqual(rust, {f"{m}.rs" for m in s.modules} | {"mod.rs"})
                self.assertEqual(python, {f"{m}.py" for m in s.modules} | {"__init__.py"})
                for m in s.modules:
                    importlib.import_module(f"corewsp.{s.name}.{m}")

    def test_the_package_root_holds_only_its_strata_and_two_files(self):
        found = {p.name for p in PACKAGE.iterdir()
                 if p.name != "__pycache__" and not p.name.startswith("_corewsp.")}
        want = {"__init__.py", "registry.py"} | {s.name for s in registry.strata()}
        self.assertEqual(found, want)

    def test_each_python_module_names_exactly_its_capabilities(self):
        for s in registry.strata():
            for m in s.modules:
                doc = importlib.import_module(f"corewsp.{s.name}.{m}").__doc__
                own = {c.code for c in registry.capabilities() if c.module == m}
                self.assertEqual(set(CODE.findall(doc)), own, f"corewsp.{s.name}.{m}")

    def test_every_rust_error_is_a_python_exception_of_the_same_name(self):
        names = _corewsp.error_names()
        self.assertTrue(issubclass(corewsp.Refused, Exception))
        self.assertEqual(sorted(e.__name__ for e in corewsp.Refused.__subclasses__()), sorted(names))
        for name in names:
            self.assertTrue(issubclass(getattr(corewsp, name), corewsp.Refused), name)

    def test_the_registry_reads_the_same_from_python(self):
        caps = registry.capabilities()
        self.assertEqual([c.code for c in corewsp.capabilities()], [c.code for c in caps])
        self.assertEqual(len({c.code for c in caps}), len(caps))
        for c in caps:
            self.assertEqual(c.cds, c.g + c.k + c.c + c.s, c.code)
            self.assertEqual(c.module, c.code.split("-")[0].lower(), c.code)
            self.assertIn(c.module, next(s for s in registry.strata() if s.name == c.stratum).modules, c.code)
        self.assertEqual(sum(g.total for g in registry.conformance()), 125)


if __name__ == "__main__":
    unittest.main()
