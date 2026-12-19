"""fastwsp_host.run against the core of the same commit: a plan run at once, in any order of completion, writes the
record of the one-by-one run; at most `limit` programmers run at once; a programmer that raises or overruns its
timeout answers nothing and is named; an aim is closed once its call ends; a cancellation is not caught."""

import asyncio
import pathlib
import tomllib
import unittest

from fastwsp.ground.text import render
from fastwsp.host.protocol import judge, plan
from fastwsp.host.task import Task
from fastwsp.make.data import from_rule
from fastwsp.measure.stat import SuccessRule

import fastwsp_host
from fastwsp_host import Aim, Call, Run, run

SEED = 20261204
ARCH = "arch 3-6-3-3 relu relu linear"
NAMES = (["fuel", "load", "dist"], ["wait", "refuel", "deliver"])


class Runs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        table = from_rule("D5", SEED)
        cls.task = Task.write(table, NAMES, ARCH, 57, 0)
        cls.rule = SuccessRule("P1", size_limit=57)
        cls.right = render(table.reference)
        cls.answers = {"right": cls.right, "zero": ARCH}

    def test_the_version_is_the_package_s(self):
        meta = tomllib.loads((pathlib.Path(__file__).resolve().parents[1] / "pyproject.toml").read_text(encoding="utf-8"))
        self.assertEqual(fastwsp_host.__version__, meta["project"]["version"])

    def plan(self, repeats=2):
        return plan(self.task, self.rule, self.rule.digest(), ["right", "zero"], repeats, SEED, 5)

    def one_by_one(self, p):
        outcomes = [p.start(i).submit(self.answers[c[3]]) for i, c in enumerate(p.calls)]
        return judge(p, outcomes)

    def test_a_run_at_once_writes_the_record_of_one_by_one_whatever_finishes_first(self):
        p = self.plan(4)
        want = self.one_by_one(p)
        n = len(p.calls)

        async def programmer(call, aim):
            self.assertIsInstance(call, Call)
            self.assertIsInstance(aim, Aim)
            self.assertTrue(aim.view.startswith(b"task ") and aim.calls == 0)
            await asyncio.sleep(0.002 * (n - call.index))  # the last call finishes first
            return self.answers[call.arm]

        for limit in (None, 1, 2, 3):
            got = asyncio.run(run(p, programmer, limit=limit))
            self.assertIsInstance(got, Run)
            self.assertEqual((got.record.bytes(), got.failed), (want.bytes(), []))
            self.assertEqual([o.verdict for o in got.outcomes], [o.verdict for o in self.one_by_one_outcomes(p)])
        p = self.plan(2)
        self.assertEqual([c[:4] for c in p.calls], [(0, 0, 5, "zero"), (0, 1, 6, "right"), (1, 0, 7, "right"), (1, 1, 8, "zero")])
        got = asyncio.run(run(p, programmer, limit=2))
        # The digest the core's own tests give this plan, in Rust and in JavaScript.
        self.assertEqual(got.record.digest(), "b1733cd85fc6932c25dda95bf50c550f58f9506d31011fde0a85be844c1734e8")

    def one_by_one_outcomes(self, p):
        return [p.start(i).submit(self.answers[c[3]]) for i, c in enumerate(p.calls)]

    def test_at_most_limit_programmers_run_at_once(self):
        p = self.plan(4)
        for limit in (1, 2, 3):
            running, most = [0], [0]

            async def programmer(call, aim):
                running[0] += 1
                most[0] = max(most[0], running[0])
                await asyncio.sleep(0.001)
                running[0] -= 1
                return self.answers[call.arm]

            asyncio.run(run(p, programmer, limit=limit))
            self.assertEqual(most[0], limit)

    def test_a_programmer_that_raises_or_overruns_answers_nothing_and_is_named(self):
        p = self.plan()

        async def programmer(call, aim):
            if call.index == 1:
                raise ValueError("no model")
            if call.index == 2:
                await asyncio.sleep(10)
            if call.index == 3:
                raise TimeoutError("its own")
            return self.answers[call.arm]

        got = asyncio.run(run(p, programmer, timeout=0.05))
        self.assertEqual(got.failed, [(1, "ValueError: no model"), (2, "no answer within 0.05 s"), (3, "TimeoutError: its own")])
        nothing = [p.start(i).submit(None) for i in range(4)]
        self.assertEqual([o.verdict for o in got.outcomes[1:]], [o.verdict for o in nothing[1:]])
        self.assertEqual(got.outcomes[0].verdict, self.one_by_one_outcomes(p)[0].verdict)

    def test_an_aim_is_closed_once_its_call_ends(self):
        p = self.plan()
        kept = []

        async def programmer(call, aim):
            kept.append(aim)
            return self.answers[call.arm]

        asyncio.run(run(p, programmer))
        for aim in kept:
            with self.assertRaisesRegex(RuntimeError, "has ended"):
                aim.view
            with self.assertRaisesRegex(RuntimeError, "has ended"):
                aim.offer(self.right)

    def test_a_cancellation_is_not_caught(self):
        p = self.plan()
        kept = []

        async def slow(call, aim):
            kept.append(aim)
            await asyncio.sleep(10)

        async def cancel_the_run():
            task = asyncio.ensure_future(run(p, slow, limit=2))
            await asyncio.sleep(0.01)
            task.cancel()
            await task

        with self.assertRaises(asyncio.CancelledError):
            asyncio.run(cancel_the_run())
        self.assertEqual(len(kept), 2)
        for aim in kept:
            with self.assertRaisesRegex(RuntimeError, "has ended"):
                aim.view

        async def cancelled(call, aim):
            if call.index == 1:
                raise asyncio.CancelledError
            return self.answers[call.arm]

        with self.assertRaisesRegex(asyncio.CancelledError, "call 1 was cancelled"):
            asyncio.run(run(p, cancelled))

    def test_a_limit_or_a_timeout_that_is_no_number_is_refused(self):
        p = self.plan()

        async def programmer(call, aim):
            return None

        for bad in ({"limit": 0}, {"limit": True}, {"limit": 1.5}, {"timeout": 0}, {"timeout": -1}, {"timeout": True}):
            with self.assertRaises(ValueError):
                asyncio.run(run(p, programmer, **bad))


if __name__ == "__main__":
    unittest.main()
