"""The package carries its types: a stub beside every module, and the py.typed marker.

tools/stubs.py writes each stub from the installed module, for its names, parameters and defaults, and from the Rust
signatures of the binding, for their types; BUILT in it states the type of each value the binding builds by hand, and
of nothing else. A stub names only what its module exports, and a class it names from another module is one that
module exports, so a type checker reads the package as Python runs it.
"""
import ast
import importlib
import importlib.util
import inspect
import re
import tempfile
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

    def test_the_binding_is_read_from_every_source_file_lib_rs_first(self):
        # A module's binding may live in a file of its own beside lib.rs: the stubs read every *.rs file of
        # lib/python/src/, lib.rs first, then the others by name.
        tool = load_tool()
        self.assertEqual(tool.BINDING, ROOT / "lib" / "python" / "src")
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp)
            (src / "sum.rs").write_text(
                '#[pyfunction]\n#[pyo3(name = "total")]\nfn sum_total(a: Pair, b: i64) -> PyResult<i64> {\n    Ok(b)\n}\n',
                encoding="utf-8")
            (src / "lib.rs").write_text("mod sum;\ntype Pair = (i64, i64);\n", encoding="utf-8")
            (src / "notes.txt").write_text("fn no_source() {}\n", encoding="utf-8")
            self.assertTrue(tool.sources(src).startswith("mod sum;\n"))
            binding = tool.Binding(src)
            self.assertEqual(binding.aliases, {"Pair": "(i64, i64)"})
            self.assertEqual(list(binding.functions), ["total"])
            self.assertEqual(binding.functions["total"].params, [("a", "Pair"), ("b", "i64")])
            self.assertEqual(binding.functions["total"].ret, "PyResult<i64>")
            # Rust keeps the private names of two files apart, and the stubs read the files as one text: a type alias, a
            # class or a flat function written a second time is refused, never taken in place of the first.
            thing = '#[pyclass(module = "fastwsp.ground.sum", name = "Thing")]\nstruct PyThing {}\n'
            (src / "thing.rs").write_text(thing, encoding="utf-8")
            self.assertEqual(list(tool.Binding(src).classes), ["PyThing"])
            total = '#[pyfunction]\n#[pyo3(name = "total")]\nfn other_total(a: i64) -> PyResult<i64> {\n    Ok(a)\n}\n'
            for again in ("type Pair = (u8, u8);\n", thing, total):
                (src / "twice.rs").write_text(again, encoding="utf-8")
                with self.subTest(again=again), self.assertRaises(ValueError):
                    tool.Binding(src)


    def test_every_choice_is_typed_by_the_words_of_its_core_type(self):
        # The binding reads a choice by choice::<T>(p) where it has a default, which None gives, and by chosen::<T>(p)
        # where it must be given; the stub types it as a Literal of the words of T's impl Choice in the core.
        tool = load_tool()
        binding = tool.Binding(tool.BINDING)
        read = {}
        for fn in [*binding.functions.values(), *(f for m in binding.methods.values() for f in m.values())]:
            for path, defaulted in fn.choices.values():
                read.setdefault(path, []).append(defaulted)
        self.assertEqual({p: (d.count(True), d.count(False)) for p, d in read.items()}, {
            "wide::Rounding": (10, 2), "wide::Edge": (5, 0), "wide::Pivot": (2, 0), "wide::Zeros": (2, 0),
            "wide::ErrorUnit": (2, 0), "num::BudgetEnd": (1, 0),
            "pick::Method": (0, 2), "seed::Scale": (0, 2), "vec::Family": (0, 1), "vec::Coding": (0, 1),
            "span::Unit": (0, 6), "stat::Tail": (0, 2), "stat::PairOrder": (0, 1), "text::Layout": (2, 0),
            "count::Layout": (3, 0), "repair::Winnow": (0, 1)})
        six = ["nearest_even", "floor", "ceiling", "towards_zero", "away_from_zero", "nearest_away"]
        rounding = "Literal[" + ", ".join(f'"{w}"' for w in six) + "]"
        self.assertEqual(tool.choice_words("wide::Rounding"), six)
        stub = (PACKAGE / "ground" / "wide.pyi").read_text(encoding="utf-8")
        self.assertEqual(stub.count(f"rounding: {rounding} | None = None"), 10)
        self.assertEqual(stub.count(f"rounding: {rounding})"), 2)
        # The words are read in one form only: any other is refused, never guessed at.
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "thing.rs").write_text(
                'impl crate::Choice for Kind {\n    const WORDS: &[&str] = &["a", "b"];\n}\n', encoding="utf-8")
            with self.assertRaises(ValueError):
                tool.choice_words("thing::Kind", Path(tmp))

    def test_no_parameter_defaults_to_a_word(self):
        # A choice with a default takes None for it; a word as a default is left only where it is data, a stream.
        tool = load_tool()
        words = []
        for name in tool.modules():
            module = importlib.import_module(name)
            for member in getattr(module, "__all__", []):
                obj = getattr(module, member)
                for f in [obj, *vars(obj).values()] if isinstance(obj, type) else [obj]:
                    try:
                        params = inspect.signature(f).parameters.values()
                    except (TypeError, ValueError):
                        continue
                    words += [(name, member, p.name) for p in params
                              if isinstance(p.default, str) and p.name != "streams"]
        self.assertEqual(words, [])

    def test_each_javascript_choice_is_typed_by_the_words_of_its_core_type(self):
        # The JavaScript binding reads a choice by choice_in::<T>(&p) or choice::<T>(p) where it has a default, which
        # undefined and null give, and by chosen_in::<T>(&p) or chosen::<T>(p) where it must be given; each such
        # parameter carries unchecked_param_type, the union of T's words, with undefined and null where it has a default.
        tool = load_tool()
        src = ROOT / "lib" / "js" / "src"
        found = {}
        for path in sorted(src.glob("*.rs")):
            text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
            blanked = tool.blank(text)
            for m in re.finditer(r"\bfn (\w+)", blanked):
                k = m.end()
                if blanked[k] == "<":
                    k = tool.closing(blanked, k)
                if blanked[k] != "(":
                    continue
                p_end = tool.closing(blanked, k)
                body = blanked.find("{", p_end)
                if body < 0 or ";" in blanked[p_end:body]:
                    continue
                calls = re.findall(r"\b(choice_in|chosen_in|chosen|choice)::<([\w:]+)>\(&?(\w+)\)",
                                   blanked[body:tool.closing(blanked, body)])
                if not calls:
                    continue
                params = {}
                for part in tool.split_top(text[k + 1:p_end - 1]):
                    typed = re.search(r'unchecked_param_type = "((?:[^"\\]|\\.)*)"', part)
                    name = re.sub(r"#\[[^\]]*\]", "", part).split(":")[0].strip()
                    params[name] = typed.group(1).replace('\\"', '"') if typed else None
                for how, ty, param in calls:
                    with self.subTest(fn=m.group(1), param=param):
                        words = " | ".join(f'"{w}"' for w in tool.choice_words(ty))
                        defaulted = how in ("choice_in", "choice")
                        self.assertEqual(params[param], words + (" | undefined | null" if defaulted else ""))
                    found.setdefault(ty, []).append(defaulted)
        self.assertEqual({p: (d.count(True), d.count(False)) for p, d in found.items()}, {
            "wide::Rounding": (10, 2), "wide::Edge": (5, 0), "wide::Pivot": (2, 0), "wide::Zeros": (2, 0),
            "wide::ErrorUnit": (2, 0), "num::BudgetEnd": (1, 0),
            "pick::Method": (0, 2), "seed::Scale": (0, 2), "vec::Family": (0, 1), "vec::Coding": (0, 1),
            "span::Unit": (0, 6), "stat::Tail": (0, 2), "stat::PairOrder": (0, 1), "text::Layout": (2, 0),
            "count::Layout": (3, 0), "repair::Winnow": (0, 1)})


if __name__ == "__main__":
    unittest.main()
