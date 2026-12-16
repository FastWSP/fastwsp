"""The memory run's table (tools/memory.py, LLD §9.6): runs side by side, Rust's and JavaScript's held to their limits."""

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
import memory  # noqa: E402

LIMITS = {("rust", "result"): 2000000, ("rust", "table-250"): 4000000, ("js", "load"): 1376256,
          ("js", "result"): 3000000, ("js", "table-250"): 6000000}
RUST = """memory rust 0.6.1 result peak 1000000 held 900000
memory rust 0.6.1 table-250 peak 3000000 held 2900000
"""
JS = """memory js 0.6.1 load peak 1245184
memory js 0.6.1 result peak 2000000
memory js 0.6.1 table-250 peak 5000000
"""
PYTHON = """memory python 0.5.2 load peak 800000
memory python 0.5.2 result peak 9000000
"""


class Table(unittest.TestCase):
    def table(self, *texts, limits=None, env=None):
        with tempfile.TemporaryDirectory() as d:
            paths = []
            for k, text in enumerate(texts):
                paths.append(os.path.join(d, f"run{k}.txt"))
                Path(paths[-1]).write_text(text, encoding="utf-8")
            out, err = io.StringIO(), io.StringIO()
            with mock.patch.object(memory, "budget", lambda: dict(LIMITS if limits is None else limits)), \
                    mock.patch.dict(os.environ, env or {}, clear=False), \
                    contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                ok = memory.table(paths)
            return ok, out.getvalue(), err.getvalue()

    def test_runs_are_set_side_by_side_with_each_judged_figure_as_a_share_of_its_limit(self):
        ok, out, err = self.table(RUST, PYTHON, JS)
        self.assertTrue(ok, err)
        self.assertIn("| case | rust 0.6.1 peak | rust 0.6.1 held | python 0.5.2 peak | js 0.6.1 peak |", out)
        self.assertIn("| load |  |  | 0.76 | 1.19 (90%) |", out)
        self.assertIn("| result | 0.95 (50%) | 0.86 | 8.58 | 1.91 (67%) |", out)
        self.assertIn("| table-250 | 2.86 (75%) | 2.77 |  | 4.77 (83%) |", out)

    def test_a_judged_figure_over_its_limit_fails_the_table(self):
        ok, _, err = self.table(RUST.replace("peak 3000000", "peak 4000001"), JS)
        self.assertFalse(ok)
        self.assertIn("memory: rust 0.6.1 table-250: 4000001 bytes, over its limit of 4000000", err)

    def test_only_the_last_run_of_a_judged_library_is_held_to_the_limits(self):
        old = JS.replace("js 0.6.1", "js 0.5.2").replace("peak 5000000", "peak 7000000")
        ok, out, err = self.table(old, JS)
        self.assertTrue(ok, err)
        self.assertIn("| table-250 | 6.68 | 4.77 (83%) |", out)
        ok, _, err = self.table(JS, old)
        self.assertFalse(ok)
        self.assertIn("memory: js 0.5.2 table-250: 7000000 bytes, over its limit of 6000000", err)

    def test_a_judged_case_without_a_limit_fails_the_table(self):
        ok, _, err = self.table(JS + "memory js 0.6.1 stream peak 1\n")
        self.assertFalse(ok)
        self.assertIn("memory: js 0.6.1 stream: tests/memory-budget.txt has no limit for it", err)

    def test_python_is_never_held_to_a_limit_and_more_memory_is_a_warning_in_github_actions_only(self):
        later = PYTHON.replace("python 0.5.2", "python 0.6.1").replace("peak 9000000", "peak 14000000")
        ok, out, err = self.table(PYTHON, later, env={"GITHUB_ACTIONS": "true"})
        self.assertTrue(ok, err)
        warnings = [line for line in out.splitlines() if line.startswith("::warning")]
        self.assertEqual(warnings, ["::warning title=memory::result: python 0.6.1 takes 13.35 MB, python 0.5.2 8.58 MB"])
        with mock.patch.dict(os.environ):
            os.environ.pop("GITHUB_ACTIONS", None)
            self.assertNotIn("::warning", self.table(PYTHON, later)[1])

    def test_every_case_the_runs_make_has_a_limit_in_the_budget(self):
        limits = memory.budget()
        for library in memory.JUDGED:
            for case in memory.CASES:
                if (library, case) != ("rust", "load"):
                    self.assertIn((library, case), limits)
        self.assertEqual({library for library, _ in limits}, set(memory.JUDGED))

    def test_a_file_without_memory_lines_is_refused(self):
        with self.assertRaises(SystemExit):
            self.table("nothing here\n")


if __name__ == "__main__":
    unittest.main()
