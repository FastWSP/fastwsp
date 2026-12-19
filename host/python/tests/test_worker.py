"""fastwsp_host.worker.start_worker against the core of the same commit: a job started in a worker process that stays, its
functions called one at a time in the order made, what it holds kept from call to call, each call measured; errors, a
call withdrawn, a running call cancelled, the worker ended or ending by itself; a worker with no core; and the job's
prints kept out of the frames. Every worker a test starts is ended."""

import asyncio
import os
import pathlib
import pickle
import re
import sys
import tempfile
import time
import unittest

import fastwsp
from fastwsp.ground.block import Block

from fastwsp_host.worker import Answer, Measure, Sample, WorkerEnded, start_worker

import calls

MIB = 1 << 20
MEMORY = sys.platform != "win32"  # Python reads a process's peak memory everywhere but Windows


class StartWorker(unittest.IsolatedAsyncioTestCase):
    async def test_a_started_job_keeps_what_it_holds_and_each_call_is_measured(self):
        async with await start_worker(calls.start) as worker, await start_worker("calls:start") as other:
            self.assertEqual(worker.names, ("add", "core", "digest", "echo", "exit", "grow", "loaded", "order",
                                            "prints", "send", "slow", "spin", "throws", "total", "unsendable"))
            m = worker.measure
            self.assertIsInstance(m, Measure)
            self.assertEqual(m.version, fastwsp.__version__)
            self.assertGreater(m.seconds.load, 0)
            if MEMORY:
                self.assertGreater(m.memory.start, 0)
            self.assertEqual((await worker.call("add", 2)).result, 2)
            self.assertEqual((await worker.call("add", 3)).result, 5)
            self.assertEqual((await other.call("add", 1)).result, 1)  # a process of its own
            answer = await worker.call("digest")
            self.assertIsInstance(answer, Answer)
            result, call = answer
            self.assertEqual(result, Block.from_i32([3], [1, 2, 3]).digest())
            self.assertGreater(call.seconds.core, 0)
            self.assertIsNone(call.seconds.load)
            s = call.seconds
            self.assertAlmostEqual(s.core + s.other, s.total)
            self.assertGreaterEqual(len(call.samples), 2)
            self.assertEqual(call.samples[0].memory, call.memory.start)  # one read for each pair
            self.assertEqual(call.samples[-1].memory, call.memory.end)
            self.assertEqual((await worker.call("total")).result, 5)

    async def test_calls_run_one_at_a_time_in_the_order_made(self):
        async with await start_worker(calls.start) as worker:
            answers = await asyncio.gather(worker.call("slow", {"tag": "a", "s": 0.04}),
                                           worker.call("slow", {"tag": "b", "s": 0.001}),
                                           worker.call("slow", {"tag": "c", "s": 0.01}))
            self.assertEqual([a.result for a in answers], ["a", "b", "c"])
            self.assertEqual((await worker.call("order")).result, ["a+", "a-", "b+", "b-", "c+", "c-"])
            self.assertGreaterEqual(answers[0].measure.seconds.total, 0.02)  # Windows's timers fire up to ~15 ms early

    async def test_a_call_that_raises_raises_alone_and_the_worker_stays(self):
        async with await start_worker(calls.start) as worker:
            with self.assertRaises(TypeError) as raised:
                await worker.call("throws")
            self.assertEqual(str(raised.exception), "the call's own")
            self.assertIn("raised in the worker", "".join(raised.exception.__notes__))
            with self.assertRaises((pickle.PicklingError, AttributeError, TypeError)):
                await worker.call("unsendable")  # a result that cannot cross
            with self.assertRaises((pickle.PicklingError, AttributeError, TypeError)):
                await worker.call("echo", lambda: 1)  # arguments that cannot cross
            with self.assertRaisesRegex(TypeError, r"no function 'nope' to call; there are add, "):
                await worker.call("nope")
            with self.assertRaises(TypeError):
                await worker.call(5)
            self.assertEqual((await worker.call("add", 4)).result, 4)

    async def test_the_memory_a_call_grows_stays_and_the_next_call_begins_from_it(self):
        if not MEMORY:
            self.skipTest("no peak memory on Windows")
        async with await start_worker(calls.start) as worker:
            first = (await worker.call("grow", 64)).measure.memory
            self.assertGreaterEqual(first.grew, 48 * MIB)
            self.assertEqual(first.grew, first.end - first.start)
            second = (await worker.call("total")).measure.memory
            # The peak never falls, so the next call begins from it. Peak memory moves a page at a time, and the work
            # between and inside calls (a frame read, a result pickled) may touch a new page or two, but never more.
            self.assertGreaterEqual(second.start, first.end)
            self.assertLess(second.start - first.end, MIB)
            self.assertGreaterEqual(second.grew, 0)
            self.assertLess(second.grew, MIB)

    async def test_cancelling_a_call_not_sent_withdraws_it_and_a_running_one_ends_the_worker(self):
        worker = await start_worker(calls.start)
        slow = asyncio.ensure_future(worker.call("slow", {"tag": "a", "s": 0.05}))
        add = asyncio.ensure_future(worker.call("add", 1))
        await asyncio.sleep(0)
        add.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await add
        self.assertEqual((await slow).result, "a")
        self.assertEqual((await worker.call("total")).result, 0)  # the withdrawn call never ran

        started = time.monotonic()
        spin = asyncio.ensure_future(worker.call("spin"))
        after = asyncio.ensure_future(worker.call("add", 1))
        await asyncio.sleep(0.2)
        spin.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await spin
        with self.assertRaises(WorkerEnded) as raised:
            await after
        self.assertIsInstance(raised.exception.reason, asyncio.CancelledError)
        self.assertIsInstance(await worker.ended, asyncio.CancelledError)
        self.assertLess(time.monotonic() - started, 10)
        with self.assertRaises(WorkerEnded):
            await worker.call("total")
        await worker.end()

    async def test_end_ends_the_worker_at_once_and_calls_not_answered_raise(self):
        worker = await start_worker(calls.start)
        slow = asyncio.ensure_future(worker.call("slow", {"tag": "a", "s": 5}))
        add = asyncio.ensure_future(worker.call("add", 1))
        await asyncio.sleep(0.05)
        started = time.monotonic()
        self.assertIsNone(await worker.end())
        self.assertLess(time.monotonic() - started, 5)
        for call in (slow, add):
            with self.assertRaises(WorkerEnded) as raised:
                await call
            self.assertIsNone(raised.exception.reason)
        with self.assertRaises(WorkerEnded):
            await worker.call("total")
        self.assertIsNone(await worker.end("again"))  # the first reason stays
        other = await start_worker(calls.start)
        self.assertEqual(await other.end("mine"), "mine")
        self.assertEqual(await other.ended, "mine")

    async def test_a_worker_that_ends_by_itself_ends_every_call_with_the_reason(self):
        worker = await start_worker(calls.start)
        exit = asyncio.ensure_future(worker.call("exit", 3))
        after = asyncio.ensure_future(worker.call("add", 1))
        for call in (exit, after):
            with self.assertRaisesRegex(WorkerEnded, r"exit code 3"):
                await call
        self.assertRegex(str(await worker.ended), r"exit code 3")
        await worker.end()

    async def test_a_job_that_raises_gives_no_functions_or_is_not_one_is_refused(self):
        with self.assertRaisesRegex(ValueError, r"^the start's own$"):
            await start_worker(calls.start, {"throw": True})
        with self.assertRaisesRegex(TypeError, r"gives no functions to call"):
            await start_worker(calls.start, {"none": True})
        with self.assertRaisesRegex(TypeError, r"gives no functions to call"):
            await start_worker(calls.nothing)
        with self.assertRaises(ModuleNotFoundError):
            await start_worker("there_is_no_such_module:start")
        with self.assertRaises(AttributeError):
            await start_worker("calls:there_is_no_such_job")
        for job in ("calls", ":start", lambda i, t: {}, 42):
            with self.assertRaises(TypeError):
                await start_worker(job)
        local = lambda: None  # noqa: E731
        local.__module__, local.__qualname__ = "__main__", "local"
        with self.assertRaisesRegex(TypeError, r"defined in __main__"):
            await start_worker(local)
        for bad in ({"core": 1}, {"on_sample": 1}, {"on_message": "f"}):
            with self.assertRaises(TypeError):
                await start_worker(calls.start, **bad)
        for every in (-1, float("nan")):
            with self.assertRaises(ValueError):
                await start_worker(calls.start, every=every)
        with self.assertRaises((pickle.PicklingError, AttributeError, TypeError)):
            await start_worker(calls.start, lambda: 1)  # an input that cannot cross

    async def test_a_core_of_another_minor_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            (pathlib.Path(folder) / "fastwsp.py").write_text("__version__ = '0.7.0'\n", encoding="utf-8")
            sys.path.insert(0, folder)
            try:
                minor = ".".join(fastwsp.__version__.split(".")[:2])
                with self.assertRaisesRegex(ValueError, rf"works with fastwsp {re.escape(minor)}; this core is 0\.7\.0"):
                    await start_worker(calls.start)
            finally:
                sys.path.remove(folder)

    async def test_a_class_and_an_async_start_are_jobs_too(self):
        async with await start_worker(calls.Counter, 10) as counter:
            self.assertEqual(counter.names, ("add", "twice"))
            self.assertEqual((await counter.call("add", 5)).result, 15)
            self.assertEqual((await counter.call("add", 1)).result, 16)
            self.assertEqual((await counter.call("twice", 4)).result, 8)
        async with await start_worker("calls:start_later") as later:
            self.assertEqual((await later.call("ping")).result, "pong")

    async def test_messages_and_samples_each_kept_with_the_call_they_were_taken_in(self):
        got, samples = [], []
        async with await start_worker(calls.start, every=0, on_message=got.append, on_sample=samples.append) as worker:
            messages = [1, "two", {"three": [3]}]
            answer = await worker.call("send", messages)
            self.assertEqual(answer.result, 3)
            self.assertEqual(got, messages)
            self.assertEqual([*worker.measure.samples, *answer.measure.samples], samples)
            self.assertTrue(all(isinstance(s, Sample) for s in samples))
            self.assertEqual(sorted(s.t for s in samples), [s.t for s in samples])

    async def test_with_no_core_the_worker_imports_none(self):
        async with await start_worker(calls.start, core=False) as worker:
            self.assertIsNone(worker.measure.version)
            self.assertIsNone((await worker.call("core")).result)
            self.assertFalse((await worker.call("loaded")).result)
            if MEMORY:
                self.assertGreater(worker.measure.memory.end, 0)
        async with await start_worker(calls.start) as worker:
            self.assertTrue((await worker.call("loaded")).result)

    async def test_the_job_s_prints_go_to_stderr_and_do_not_break_the_frames(self):
        # The worker's stderr is this process's, so it is pointed at a file while the worker starts and runs.
        sys.stderr.flush()
        saved = os.dup(2)
        with tempfile.TemporaryFile() as err:
            os.dup2(err.fileno(), 2)
            try:
                async with await start_worker(calls.start) as worker:
                    self.assertEqual((await worker.call("prints")).result, "still framed")
                    self.assertEqual((await worker.call("add", 1)).result, 1)
            finally:
                os.dup2(saved, 2)
                os.close(saved)
            # On Windows a child is handed the parent's standard handle, which moving descriptor 2 need not move.
            if sys.platform != "win32":
                err.seek(0)
                self.assertIn(b"a print of the job's own, which goes to stderr", err.read())


if __name__ == "__main__":
    unittest.main()
