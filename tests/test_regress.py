"""The regression suite (tools/regress.py): it calls every name the package carries, it gives the same text on every
run, and its comparison finds what a release changed, takes what a change declared, and refuses a declaration that
names no change.
"""
import contextlib
import importlib.util
import io
import pathlib
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("regress", ROOT / "tools" / "regress.py")
regress = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(regress)


class Suite(unittest.TestCase):
    def test_every_name_the_package_carries_is_called_by_a_case(self):
        called = {n for _, names, _, _ in regress.CASES for n in names}
        self.assertEqual(sorted(regress.names() - called), [], "names no case calls")
        self.assertEqual(sorted(called - regress.names()), [], "names a case calls that the package does not carry")

    def test_cases_have_one_label_each(self):
        labels = [label for label, _, _, _ in regress.CASES]
        self.assertEqual(len(labels), len(set(labels)))

    def test_every_case_runs_and_gives_the_same_text_twice(self):
        first, second = regress.suite(), regress.suite()
        self.assertEqual(len(first), len(regress.CASES))
        self.assertEqual(first, second)
        for label, got in first:
            self.assertNotRegex(got, r"0x[0-9a-f]{6,}", label)

    def test_no_difference_is_declared_that_the_last_release_does_not_show(self):
        declared = regress.read_declared(ROOT / "tests" / "regress-declared.txt")
        labels = {label for label, _, _, _ in regress.CASES}
        self.assertEqual(sorted(set(declared) - labels), [], "declared cases the suite does not have")


class Compare(unittest.TestCase):
    OLD = {"a": "1", "b": "(2, 3)", "c": "\"x\""}

    def test_the_same_text_and_new_cases_pass(self):
        self.assertEqual(regress.compare(self.OLD, dict(self.OLD, d="4"), {}), [])

    def test_a_changed_or_dropped_case_is_a_fault(self):
        new = dict(self.OLD, b="(2, 4)")
        del new["c"]
        faults = regress.compare(self.OLD, new, {})
        self.assertEqual(len(faults), 2)
        self.assertTrue(faults[0].startswith("b: gave (2, 3)") and faults[0].endswith("now (2, 4)"), faults[0])
        self.assertEqual(faults[1], "c: no longer runs")

    def test_a_declared_change_passes_and_a_stale_declaration_is_a_fault(self):
        new = dict(self.OLD, b="(2, 4)")
        self.assertEqual(regress.compare(self.OLD, new, {"b": "the second count is fixed"}), [])
        self.assertEqual(regress.compare(self.OLD, self.OLD, {"b": "the second count is fixed"}),
                         ["b: declared, but gives what it gave"])
        self.assertEqual(regress.compare(self.OLD, self.OLD, {"z": "no such case"}),
                         ["z: declared, but gives what it gave"])

    def test_the_command_line_reads_both_files_and_fails_on_a_fault(self):
        with tempfile.TemporaryDirectory() as d:
            old, new, declared = (pathlib.Path(d) / n for n in ("old.txt", "new.txt", "declared.txt"))
            old.write_text("a 1\nb (2, 3)\n")
            new.write_text("a 1\nb (2, 4)\n")
            declared.write_text("# none\n")
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                self.assertEqual(regress.main(["--compare", str(old), str(new), "--declared", str(declared)]), 1)
                declared.write_text("b the second count is fixed\n")
                self.assertEqual(regress.main(["--compare", str(old), str(new), "--declared", str(declared)]), 0)
            self.assertEqual(said.getvalue().splitlines(),
                             ["b: gave (2, 3)", "   now (2, 4)", "regress: 2 cases in both, 0 new, 1 faults",
                              "regress: 2 cases in both, 0 new, 0 faults"])


if __name__ == "__main__":
    unittest.main()
