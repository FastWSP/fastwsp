"""The notebook proves its claims through fastwsp, and holds exactly the registry's checks.

FASTWSP-NOTEBOOK.ipynb states the mathematics in its markdown cells. Each of its 165 checks is a function under
`@check(group, *codes, claim=...)`, which runs once the installed fastwsp implements every capability the check names,
and is reported as pending until then. This test runs the notebook from the top, as tools/notebook.py does, and reads
its check cells as source, so that it can hold the checks to the registry even while they are pending.

Each group's checks are ported to Rust in lib/rust/tests/<group>.rs: one `#[test]` for each check, in the notebook's
order, under a doc comment that states the check's claim word for word. A check that names SEED-STREAMS is ported as a
public function of the seed, `<name>_under`, which its test runs; lib/rust/tests/seeds.rs runs each such function under
seeds 0 … 99.

Every document that says how many checks the notebook holds, the READMEs, the specification and the notebook itself,
says the registry's number.

FASTWSP-SCAFFOLD.ipynb, beside it, states laws instead of checks: how the capabilities rest on one another. Each law
names the test that holds it in the gate, in Rust or Python, and is held here the same way: run from the top, its
imports read as source.
"""
import ast
import importlib.util
import re
import unittest
from collections import Counter
from pathlib import Path

import fastwsp.registry

ROOT = Path(__file__).resolve().parents[1]
NOTEBOOK = ROOT / "FASTWSP-NOTEBOOK.ipynb"
SCAFFOLD = ROOT / "FASTWSP-SCAFFOLD.ipynb"
RUST_TESTS = ROOT / "lib" / "rust" / "tests"
COUNTED = ["README.md", "lib/rust/README.md", "lib/python/README.md", "lib/js/README.md", "FASTWSP-SPEC-LLD.md",
           "FASTWSP-NOTEBOOK.ipynb"]
STATED = re.compile(r"\b(\d+) checks\b|\bThat makes (\d+)\b")


def load_tool():
    spec = importlib.util.spec_from_file_location("fastwsp_tools_notebook", ROOT / "tools" / "notebook.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


def entry_names(capability):
    """The names a check may import for a capability: the segment after the module of each path of its entry.

    "text::parse" and "text::render" give parse and render; "seed::Seed::stream" and "oracle::Aim::evaluate" give the
    types Seed and Aim, whose methods the check then calls.
    """
    return {path.split("::")[1] for path in capability.entry}


def declared_checks(nb, tool):
    """Every `@check(...)`-decorated function of the notebook: its group, its codes, its claim and its imports."""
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
                    claim = next(k.value.value for k in deco.keywords if k.arg == "claim")
                    imports = [n for n in ast.walk(node) if isinstance(n, (ast.Import, ast.ImportFrom))]
                    checks.append({"cell": index + 1, "group": args[0], "codes": args[1:], "claim": claim,
                                   "imports": imports})
    return checks


def rust_ports(path):
    """Each `#[test]` function of a Rust test file, in order: its name, its doc comment with lines joined by a space,
    and its body.

    The doc comment is the run of `///` lines above the function; attributes may stand between them. The body runs to
    the first line that closes it at the left margin.
    """
    ports, doc, test, body = [], [], False, None
    for line in path.read_text(encoding="utf-8").splitlines():
        if body is not None:
            if line == "}":
                ports[-1] += ("\n".join(body),)
                body = None
            else:
                body.append(line)
            continue
        text = line.strip()
        if text.startswith("///"):
            doc.append(text[3:].strip())
        elif text == "#[test]":
            test = True
        elif text.startswith("#["):
            continue
        else:
            name = re.match(r"(?:pub(?:\(\w+\))? )?fn (\w+)", text)
            if name and test:
                ports.append((name.group(1), " ".join(doc)))
                body = []
            doc, test = [], False
    return ports


class StatedCount(unittest.TestCase):
    def test_every_document_states_the_registrys_number_of_checks(self):
        total = sum(g.total for g in fastwsp.registry.conformance())
        for name in COUNTED:
            stated = [int(a or b) for a, b in STATED.findall((ROOT / name).read_text(encoding="utf-8"))]
            with self.subTest(document=name):
                self.assertTrue(stated, "it states no count of the checks")
                self.assertEqual([n for n in stated if n != total], [], f"the registry holds {total} checks")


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

    def test_every_group_is_ported_to_rust_with_its_claims_in_order_one_test_each(self):
        claims = {name: [k["claim"] for k in self.checks if k["group"] == name] for name in self.groups}
        files = {path.stem: path for path in RUST_TESTS.glob("nb*.rs")}
        self.assertEqual(set(files), set(self.groups), "each check group has one Rust test file, named after it")
        names = Counter()
        for group, path in files.items():
            ports = rust_ports(path)
            names.update(name for name, _, _ in ports)
            with self.subTest(group=group):
                self.assertEqual([claim for _, claim, _ in ports], claims[group])
        self.assertEqual([name for name, n in names.items() if n > 1], [], "two ported checks share a name")

    def test_a_check_that_names_seed_streams_is_swept_under_every_seed(self):
        swept = []
        for group in sorted(self.groups):
            path = RUST_TESTS / f"{group}.rs"
            ports = rust_ports(path)
            codes = [k["codes"] for k in self.checks if k["group"] == group]
            seeded = [name for (name, _, _), named in zip(ports, codes) if "SEED-STREAMS" in named]
            functions = re.findall(r"^pub fn (\w+)_under\(", path.read_text(encoding="utf-8"), re.M)
            with self.subTest(group=group):
                self.assertEqual(functions, seeded, "a check is a function of its seed exactly when it names SEED-STREAMS")
                for name, _, body in ports:
                    if name in seeded:
                        self.assertRegex(body, rf"\b{name}_under\(", "the test runs its function of the seed")
            swept += [f"{group}::{name}_under" for name in seeded]
        listed = re.findall(r"\b(nb\d\d_\w+::\w+_under)\b", (RUST_TESTS / "seeds.rs").read_text(encoding="utf-8"))
        self.assertEqual(listed, swept, "seeds.rs sweeps each of them once, in the notebook's order")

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


def declared_laws(nb, tool):
    """Every `@law(...)`-decorated function of the scaffold notebook: its codes, where it is held, its claim and its
    imports."""
    laws = []
    for index, cell in enumerate(nb["cells"]):
        if cell["cell_type"] != "code":
            continue
        for node in ast.walk(ast.parse(tool.source(cell))):
            if not isinstance(node, ast.FunctionDef):
                continue
            for deco in node.decorator_list:
                if isinstance(deco, ast.Call) and getattr(deco.func, "id", None) == "law":
                    keywords = {k.arg: k.value.value for k in deco.keywords}
                    imports = [n for n in ast.walk(node) if isinstance(n, (ast.Import, ast.ImportFrom))]
                    laws.append({"cell": index + 1, "codes": [a.value for a in deco.args],
                                 "held_by": keywords["held_by"], "claim": keywords["claim"], "imports": imports})
    return laws


def tests_in(path):
    """The names of the tests a file holds: a Rust function under `#[test]`, attributes allowed between, or a Python
    method named `test_...`."""
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".py":
        return set(re.findall(r"^\s*def (test_\w+)\(", text, re.M))
    names, test = set(), False
    for line in text.splitlines():
        line = line.strip()
        if line == "#[test]":
            test = True
        elif test and not line.startswith(("#[", "///")):
            name = re.match(r"(?:pub(?:\(\w+\))? )?fn (\w+)", line)
            if name:
                names.add(name.group(1))
            test = False
    return names


def held_by_list(text, name):
    """The `(A, B, reading)` triples of the Rust constant `name`."""
    body = re.search(rf"const {name}: &\[\(&str, &str, &str\)\] = &\[(.*?)\n\];", text, re.S).group(1)
    return re.findall(r'\(\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)",?\s*\)', body)


@unittest.skipUnless(SCAFFOLD.is_file(), "the scaffold notebook is not in the repository yet")
class Scaffold(unittest.TestCase):
    """FASTWSP-SCAFFOLD.ipynb states how the capabilities rest on one another, as laws. Each law runs through fastwsp
    once fastwsp implements every capability it names, and names the test that holds the same law in the gate. A law
    is not one of the registry's checks: no count of the checks includes it."""

    @classmethod
    def setUpClass(cls):
        cls.tool = load_tool()
        cls.nb = cls.tool.load(SCAFFOLD)
        cls.namespace, cls.printed = cls.tool.execute(cls.nb, SCAFFOLD.name)
        cls.laws = declared_laws(cls.nb, cls.tool)
        cls.caps = {c.code: c for c in fastwsp.registry.capabilities()}

    def test_the_stored_output_is_what_a_fresh_run_prints(self):
        self.assertEqual(self.tool.stored(self.nb), self.printed,
                         "stale: run python tools/notebook.py --run " + SCAFFOLD.name)

    def test_every_law_ran_and_is_green_exactly_when_its_capabilities_are_implemented(self):
        ran = self.namespace["LAWS"]
        self.assertEqual([k["claim"] for k in ran], [k["claim"] for k in self.laws])
        for k in ran:
            ready = all(self.caps[code].status == "implemented" for code in k["codes"])
            with self.subTest(claim=k["claim"]):
                self.assertEqual(k["state"] == "green", ready)

    def test_a_law_names_a_test_that_holds_it_in_the_gate(self):
        for k in self.laws:
            path, _, name = k["held_by"].partition("::")
            with self.subTest(claim=k["claim"]):
                self.assertTrue((ROOT / path).is_file(), path)
                self.assertIn(name, tests_in(ROOT / path))

    def test_a_law_imports_only_the_entries_of_the_capabilities_it_names(self):
        for k in self.laws:
            allowed = {}
            for code in k["codes"]:
                c = self.caps[code]
                allowed.setdefault(f"fastwsp.{c.stratum}.{c.module}", set()).update(entry_names(c))
            for node in k["imports"]:
                with self.subTest(cell=k["cell"], claim=k["claim"], line=node.lineno):
                    self.assertIsInstance(node, ast.ImportFrom, "a law imports from fastwsp's modules only")
                    self.assertIn(node.module, allowed, "not the home of a capability the law names")
                    self.assertLessEqual({a.name for a in node.names}, allowed[node.module],
                                         "not an entry of a capability the law names")

    def test_the_composition_exceptions_are_the_ones_the_rust_test_names_with_their_readings(self):
        rust = (RUST_TESTS / "registry.rs").read_text(encoding="utf-8")
        for name in ("GUARANTEE_HELD_BY", "COST_HELD_BY", "SCOPE_HELD_BY"):
            with self.subTest(list=name):
                self.assertEqual([tuple(e) for e in self.namespace[name]], held_by_list(rust, name))

    def test_its_test_finder_tells_a_test_from_a_helper(self):
        found = tests_in(RUST_TESTS / "registry.rs")
        self.assertIn("rests_on_has_no_loop", found)
        self.assertNotIn("composition", found)
        self.assertIn("test_the_stored_output_is_what_a_fresh_run_prints", tests_in(Path(__file__)))


if __name__ == "__main__":
    unittest.main()
