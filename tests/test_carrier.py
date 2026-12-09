"""The Python package carries calls into the crate and does no work of its own.

Every file of lib/python/corewsp is a docstring, imports from corewsp._corewsp, and __all__: no def, no class,
no branch, no loop. No public name is a Python keyword or builtin, and no stratum star-exports a module that
shares its name with the standard library.
"""
import ast
import builtins
import importlib
import keyword
import re
import unittest
from pathlib import Path

from corewsp import registry

ROOT = Path(__file__).resolve().parents[1]
PACKAGE = ROOT / "lib" / "python" / "corewsp"
FORBIDDEN = set(keyword.kwlist) | set(getattr(keyword, "softkwlist", [])) | set(dir(builtins))


def python_files():
    return sorted(PACKAGE.rglob("*.py"))


def module_name(path):
    parts = path.relative_to(PACKAGE.parent).with_suffix("").parts
    return ".".join(parts[:-1] if parts[-1] == "__init__" else parts)


class Carrier(unittest.TestCase):
    def test_every_file_is_a_docstring_imports_and_all(self):
        for path in python_files():
            with self.subTest(file=str(path.relative_to(ROOT))):
                body = ast.parse(path.read_text(encoding="utf-8")).body
                first = body[0] if body else None
                self.assertTrue(isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant)
                                and isinstance(first.value.value, str), "it starts with a docstring")
                imported, exported = [], None
                for node in body[1:]:
                    if isinstance(node, ast.ImportFrom) and node.module == "corewsp._corewsp" and node.level == 0:
                        imported += [alias.asname or alias.name for alias in node.names]
                    elif (isinstance(node, ast.Assign) and len(node.targets) == 1
                          and isinstance(node.targets[0], ast.Name) and node.targets[0].id == "__all__"
                          and isinstance(node.value, ast.List)
                          and all(isinstance(e, ast.Constant) and isinstance(e.value, str) for e in node.value.elts)):
                        self.assertIsNone(exported, "__all__ is assigned once")
                        exported = [e.value for e in node.value.elts]
                    else:
                        self.fail(f"line {node.lineno}: a {type(node).__name__}; only imports from "
                                  f"corewsp._corewsp and __all__ are allowed")
                self.assertIsNotNone(exported, "it declares __all__")
                self.assertEqual(sorted(exported), sorted(imported), "it exports exactly what it imports")
                self.assertEqual(len(set(exported)), len(exported), "no name is exported twice")

    def test_every_file_imports_and_its_names_resolve(self):
        for path in python_files():
            with self.subTest(module=module_name(path)):
                module = importlib.import_module(module_name(path))
                for name in module.__all__:
                    self.assertTrue(hasattr(module, name), name)

    def test_no_public_name_is_a_python_keyword_or_builtin(self):
        names = set()
        for s in registry.strata():
            names |= {s.name} | set(s.modules)
        for c in registry.capabilities():
            names |= set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", re.sub(r"\(.*?\)", "", c.entry)))
        for path in python_files():
            names |= {n for n in importlib.import_module(module_name(path)).__all__ if not n.startswith("__")}
        self.assertEqual(sorted(names & FORBIDDEN), [])

    def test_no_stratum_star_exports_a_standard_library_name(self):
        stdlib = set(getattr(__import__("sys"), "stdlib_module_names", ()))
        for s in registry.strata():
            exported = set(importlib.import_module(f"corewsp.{s.name}").__all__)
            self.assertEqual(sorted(exported & stdlib), [], s.name)


if __name__ == "__main__":
    unittest.main()
