"""The timing run's table (tools/timing.py, LLD §9.5): runs side by side, failing only where their sums differ."""

import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import timing  # noqa: E402

OLD = """timing python 0.4.11 binary exact 40.00 float 30.00 sum -847420
timing python 0.4.11 fractions exact 700.00 float 30.00 sum -3690475982371/41674500
"""


class Table(unittest.TestCase):
    def table(self, *texts, env=None):
        with tempfile.TemporaryDirectory() as d:
            paths = []
            for k, text in enumerate(texts):
                paths.append(os.path.join(d, f"run{k}.txt"))
                Path(paths[-1]).write_text(text, encoding="utf-8")
            out, err = io.StringIO(), io.StringIO()
            with mock.patch.dict(os.environ, env or {}, clear=False), \
                    contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                ok = timing.table(paths)
            return ok, out.getvalue(), err.getvalue()

    def test_runs_with_the_same_sums_are_set_side_by_side_with_their_multiples(self):
        new = OLD.replace("40.00", "20.00").replace("python 0.4.11", "python 0.4.12")
        ok, out, err = self.table(OLD, new)
        self.assertTrue(ok, err)
        self.assertIn("| kind | python 0.4.11 exact | python 0.4.11 float | python 0.4.11 scaled | python 0.4.12 exact "
                      "| python 0.4.12 float | python 0.4.12 scaled |", out)
        self.assertIn("| binary | 40.00 | 30.00 |  | 20.00 (×0.50) | 30.00 (×1.00) |  |", out)

    def test_a_scaled_time_is_set_beside_a_run_without_one_and_against_the_first_run_that_has_it(self):
        new = OLD.replace("float 30.00", "float 30.00 scaled 5.00").replace("python 0.4.11", "python 0.4.14")
        later = new.replace("scaled 5.00", "scaled 10.00").replace("python 0.4.14", "python 0.4.15")
        ok, out, err = self.table(OLD, new, later)
        self.assertTrue(ok, err)
        self.assertIn("| binary | 40.00 | 30.00 |  | 40.00 (×1.00) | 30.00 (×1.00) | 5.00 | 40.00 (×1.00) | "
                      "30.00 (×1.00) | 10.00 (×2.00) |", out)
        ok, out, err = self.table(new, OLD)
        self.assertTrue(ok, err)
        self.assertIn("| fractions | 700.00 | 30.00 | 5.00 | 700.00 (×1.00) | 30.00 (×1.00) |  |", out)

    def test_a_kind_whose_sums_differ_fails_the_table(self):
        new = OLD.replace("sum -847420", "sum -847421").replace("python 0.4.11", "python 0.4.12")
        ok, _, err = self.table(OLD, new)
        self.assertFalse(ok)
        self.assertIn("binary: python 0.4.12 gives the sum -847421, python 0.4.11 -847420", err)

    def test_a_kind_a_run_left_out_fails_the_table(self):
        new = OLD.splitlines(keepends=True)[0].replace("0.4.11", "0.4.12")
        ok, _, err = self.table(OLD, new)
        self.assertFalse(ok)
        self.assertIn("fractions: python 0.4.12 did not run it", err)

    def test_a_slower_run_of_the_same_library_is_a_warning_in_github_actions_only(self):
        new = OLD.replace("700.00", "1100.00").replace("python 0.4.11", "python 0.4.12")
        rust = OLD.replace("python 0.4.11", "rust 0.4.12").replace("40.00", "400.00")
        ok, out, _ = self.table(OLD, new, rust, env={"GITHUB_ACTIONS": "true"})
        self.assertTrue(ok)
        warnings = [line for line in out.splitlines() if line.startswith("::warning")]
        self.assertEqual(warnings, ["::warning title=timing::fractions exact: python 0.4.12 takes 1100.00 µs a point, "
                                    "python 0.4.11 700.00"])
        with mock.patch.dict(os.environ):
            os.environ.pop("GITHUB_ACTIONS", None)
            self.assertNotIn("::warning", self.table(OLD, new)[1])

    def test_a_file_without_timing_lines_is_refused(self):
        with self.assertRaises(SystemExit):
            self.table("nothing here\n")


if __name__ == "__main__":
    unittest.main()
