"""The notebook proves its claims through fastwsp, and holds exactly the registry's checks.

NOTEBOOK.FASTWSP.v0.2.ipynb states the mathematics in its markdown cells. Each of its 125 checks is a function under
`@check(group, *codes, claim=...)`, which runs once the installed fastwsp implements every capability the check names,
and reports the release it waits for until then. This test runs the notebook from the top, as tools/notebook.py does,
and reads its check cells as source, so that it can hold the checks to the registry even while they are pending.
"""
import ast
import importlib.util
import unittest
from collections import Counter
from pathlib import Path

import fastwsp.registry

ROOT = Path(__file__).resolve().parents[1]
NOTEBOOK = ROOT / "NOTEBOOK.FASTWSP.v0.2.ipynb"


def load_tool():
    spec = importlib.util.spec_from_file_location("fastwsp_tools_notebook", ROOT / "tools" / "notebook.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


def version(text):
    return tuple(int(part) for part in text.split("."))


def entry_names(capability):
    """The names a check may import for a capability: the first segment of each entry within its module.

    "text::parse, text::render" gives parse and render; "build::conj, disj" gives conj and disj; "seed::Seed::stream"
    and "oracle::Aim::evaluate (refusals)" give the types Seed and Aim, whose methods the check then calls.
    """
    names = set()
    for entry in capability.entry.split(","):
        path = entry.split()[0]
        if path.startswith(capability.module + "::"):
            path = path[len(capability.module) + 2:]
        names.add(path.split("::")[0])
    return names


def declared_checks(nb, tool):
    """Every `@check(...)`-decorated function of the notebook: its group, its codes and the imports in its body."""
    checks = []
    for index, cell in enumerate(nb["cells"]):
        if cell["cell_type"] != "code":
            continue
        for node in ast.walk(ast.parse(tool.source(cell))):
            if not isinstance(node, ast.FunctionDef):
                continue
            for deco in node.decorator_list:
                if isinstance(deco, ast.Call) and getattr(deco.func, "id", None) == "check":
                    args = [a.value for a in deco.args]
                    imports = [n for n in ast.walk(node) if isinstance(n, (ast.Import, ast.ImportFrom))]
                    checks.append({"cell": index + 1, "group": args[0], "codes": args[1:], "imports": imports})
    return checks


@unittest.skipUnless(NOTEBOOK.is_file(), "the notebook is not in the repository yet")
class Notebook(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tool = load_tool()
        cls.nb = cls.tool.load(NOTEBOOK)
        cls.namespace, cls.printed = cls.tool.execute(cls.nb, NOTEBOOK.name)
        cls.checks = declared_checks(cls.nb, cls.tool)
        cls.caps = {c.code: c for c in fastwsp.registry.capabilities()}
        cls.groups = {g.file: g for g in fastwsp.registry.conformance()}
        release = {s.name: s.release for s in fastwsp.registry.strata()}
        cls.release = {c.code: release[c.stratum] for c in cls.caps.values()}
        cls.module_release = {c.module: release[c.stratum] for c in cls.caps.values()}

    def test_the_stored_output_is_what_a_fresh_run_prints(self):
        self.assertEqual(self.tool.stored(self.nb), self.printed,
                         "stale: run python tools/notebook.py --run " + NOTEBOOK.name)

    def test_it_holds_each_groups_checks_in_the_registrys_number(self):
        expected = {name: g.total for name, g in self.groups.items()}
        self.assertEqual(dict(Counter(k["group"] for k in self.checks)), expected)
        self.assertEqual(dict(Counter(k["group"] for k in self.namespace["CHECKS"])), expected)

    def test_a_check_is_green_exactly_when_its_capabilities_are_implemented(self):
        for k in self.namespace["CHECKS"]:
            ready = all(self.caps[code].status == "implemented" for code in k["codes"])
            with self.subTest(group=k["group"], number=k["number"]):
                self.assertEqual(k["state"] == "green", ready)

    def test_a_check_imports_only_the_entries_of_the_capabilities_it_names(self):
        for k in self.checks:
            allowed = {}
            for code in k["codes"]:
                c = self.caps[code]
                allowed.setdefault(f"fastwsp.{c.stratum}.{c.module}", set()).update(entry_names(c))
            for node in k["imports"]:
                with self.subTest(cell=k["cell"], group=k["group"], line=node.lineno):
                    self.assertIsInstance(node, ast.ImportFrom, "a check imports from fastwsp's modules only")
                    self.assertIn(node.module, allowed, "not the home of a capability the check names")
                    self.assertLessEqual({a.name for a in node.names}, allowed[node.module],
                                         "not an entry of a capability the check names")

    def test_no_check_waits_for_a_release_later_than_its_groups(self):
        for k in self.checks:
            group = self.groups[k["group"]]
            turns_green = max((self.module_release[m] for m in group.modules), key=version)
            needs = max((self.release[code] for code in k["codes"]), key=version)
            with self.subTest(cell=k["cell"], group=k["group"], codes=k["codes"]):
                self.assertLessEqual(version(needs), version(turns_green))


if __name__ == "__main__":
    unittest.main()
