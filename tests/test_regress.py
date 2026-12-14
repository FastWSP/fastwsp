"""The regression suite (tools/regress.py): it calls every name the package carries, the registry and the refusals
included, it gives the same text on every run, and its comparison finds what a release changed, takes what a change
declared, and refuses a declaration that names no change. A name the last release carried and the new one does not is
a fault unless a minor release declares it; a patch release removes nothing.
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

    def test_the_names_include_the_registry_and_the_refusals(self):
        names = regress.names()
        self.assertLessEqual({"registry.capabilities", "registry.strata", "registry.bands", "registry.conformance",
                              "capabilities", "Refused", "OutsideDomain"}, names)
        self.assertNotIn("__version__", names)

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
        cases = {label for label in declared if not label.startswith("-")}
        self.assertEqual(sorted(cases - labels), [], "declared cases the suite does not have")
        gone = {label[1:] for label in declared if label.startswith("-")}
        self.assertEqual(sorted(gone & regress.names()), [], "declared removals of names the package still carries")


class Removed(unittest.TestCase):
    OLD = {"law.sym.permute", "law.sym.flip", "Refused"}

    def test_an_added_name_passes_and_a_removed_one_is_a_fault(self):
        self.assertEqual(regress.removed(self.OLD, self.OLD | {"law.sym.rescale"}, "0.4.0", "0.4.1", {}), [])
        self.assertEqual(regress.removed(self.OLD, self.OLD - {"law.sym.flip"}, "0.4.0", "0.5.0", {}),
                         ["law.sym.flip: removed, and not declared"])

    def test_a_minor_release_may_remove_a_name_it_declares(self):
        declared = {"-law.sym.flip": "the flip is a rescale by -1"}
        self.assertEqual(regress.removed(self.OLD, self.OLD - {"law.sym.flip"}, "0.4.0", "0.5.0", declared), [])

    def test_a_patch_release_removes_nothing_even_when_declared(self):
        declared = {"-law.sym.flip": "the flip is a rescale by -1"}
        self.assertEqual(regress.removed(self.OLD, self.OLD - {"law.sym.flip"}, "0.4.0", "0.4.1", declared),
                         ["law.sym.flip: removed in a patch release, 0.4.0 to 0.4.1"])

    def test_from_1_0_0_only_a_major_release_removes_a_name(self):
        declared = {"-law.sym.flip": "the flip is a rescale by -1"}
        gone = self.OLD - {"law.sym.flip"}
        self.assertEqual(regress.removed(self.OLD, gone, "0.5.0", "1.0.0-rc.1", declared), [])
        self.assertEqual(regress.removed(self.OLD, gone, "1.4.2", "2.0.0", declared), [])
        for old, new in [("1.0.0-rc.1", "1.0.0"), ("1.0.0-rc.1", "1.0.0-rc.2"), ("1.0.0", "1.1.0"), ("1.0.0", "1.0.1")]:
            self.assertEqual(regress.removed(self.OLD, gone, old, new, declared),
                             [f"law.sym.flip: removed in a release that is not a major one, {old} to {new}"])

    def test_a_declared_removal_that_removes_nothing_is_a_fault(self):
        self.assertEqual(regress.removed(self.OLD, self.OLD, "0.4.0", "0.5.0", {"-law.sym.flip": "gone"}),
                         ["law.sym.flip: declared removed, but still carried"])

    def test_the_names_file_carries_the_version_and_reads_back(self):
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            self.assertEqual(regress.main(["--names"]), 0)
        with tempfile.TemporaryDirectory() as d:
            path = pathlib.Path(d) / "names.txt"
            path.write_text(said.getvalue())
            version, names = regress.read_names(path)
        import fastwsp
        self.assertEqual(version, fastwsp.__version__)
        self.assertEqual(names, regress.names())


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

    def test_a_declared_removal_is_not_read_as_a_case(self):
        self.assertEqual(regress.compare(self.OLD, self.OLD, {"-law.sym.flip": "gone"}), [])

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

    def test_the_command_line_checks_removals_from_two_names_files(self):
        with tempfile.TemporaryDirectory() as d:
            old, new, declared = (pathlib.Path(d) / n for n in ("old.txt", "new.txt", "declared.txt"))
            old.write_text("# fastwsp 0.4.0\nRefused\nlaw.sym.flip\n")
            new.write_text("# fastwsp 0.5.0\nRefused\n")
            declared.write_text("# none\n")
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                self.assertEqual(regress.main(["--removed", str(old), str(new), "--declared", str(declared)]), 1)
                declared.write_text("-law.sym.flip the flip is a rescale by -1\n")
                self.assertEqual(regress.main(["--removed", str(old), str(new), "--declared", str(declared)]), 0)
            self.assertEqual(said.getvalue().splitlines(),
                             ["law.sym.flip: removed, and not declared",
                              "regress: 0.4.0 to 0.5.0, 2 names before, 1 after, 1 removed, 1 faults",
                              "regress: 0.4.0 to 0.5.0, 2 names before, 1 after, 1 removed, 0 faults"])


if __name__ == "__main__":
    unittest.main()
