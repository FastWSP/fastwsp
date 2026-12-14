"""The package carries its types: a stub beside every module, and the py.typed marker.

tools/stubs.py writes each stub from the installed module, for its names, parameters and defaults, and from the Rust
signatures of the binding, for their types; BUILT in it states the type of each value the binding builds by hand, and
of nothing else. A stub names only what its module exports, and a class it names from another module is one that
module exports, so a type checker reads the package as Python runs it.
"""
import ast
import importlib
import importlib.util
import unittest
from pathlib import Path

import fastwsp

ROOT = Path(__file__).resolve().parents[1]
PACKAGE = ROOT / "lib" / "python" / "fastwsp"


def load_tool():
    spec = importlib.util.spec_from_file_location("fastwsp_tools_stubs", ROOT / "tools" / "stubs.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


def stub_of(path):
    return ast.parse(path.with_suffix(".pyi").read_text(encoding="utf-8"))


def module_name(path):
    parts = path.relative_to(PACKAGE.parent).with_suffix("").parts
    return ".".join(parts[:-1] if parts[-1] == "__init__" else parts)


class Stubs(unittest.TestCase):
    def test_every_stub_is_what_the_tool_writes(self):
        tool = load_tool()
        written, unstated = tool.stubs()
        self.assertEqual(unstated, [], "BUILT lacks a type or states one Rust states: see tools/stubs.py")
        for path, text in written.items():
            with self.subTest(stub=str(path)):
                self.assertEqual((PACKAGE / path).read_text(encoding="utf-8"), text,
                                 "stale: run python tools/stubs.py")

    def test_every_module_has_a_stub_and_the_package_is_marked_typed(self):
        # The source, and the package as installed: in CI the wheel, which must carry them.
        for package in (PACKAGE, Path(fastwsp.__file__).parent):
            with self.subTest(package=str(package)):
                self.assertTrue((package / "py.typed").is_file())
                for path in sorted(package.rglob("*.py")):
                    self.assertTrue(path.with_suffix(".pyi").is_file(), f"{path.name} has no stub")
                for path in sorted(package.rglob("*.pyi")):
                    self.assertTrue(path.with_suffix(".py").is_file(), f"{path.name} is a stub with no module")

    def test_a_stub_declares_what_its_module_exports(self):
        for path in sorted(PACKAGE.rglob("*.py")):
            name = module_name(path)
            with self.subTest(module=name):
                declared = set()
                for node in stub_of(path).body:
                    if isinstance(node, (ast.ClassDef, ast.FunctionDef)):
                        declared.add(node.name)
                    elif isinstance(node, ast.AnnAssign) and node.target.id != "__all__":
                        declared.add(node.target.id)
                self.assertEqual(declared, set(importlib.import_module(name).__all__))

    def test_every_class_a_stub_imports_from_the_package_is_exported_there(self):
        for path in sorted(PACKAGE.rglob("*.py")):
            for node in stub_of(path).body:
                if isinstance(node, ast.ImportFrom) and node.module.startswith("fastwsp"):
                    exported = importlib.import_module(node.module).__all__
                    for alias in node.names:
                        with self.subTest(stub=module_name(path), name=f"{node.module}.{alias.name}"):
                            self.assertIn(alias.name, exported)


if __name__ == "__main__":
    unittest.main()
