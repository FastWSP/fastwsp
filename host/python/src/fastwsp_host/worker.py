"""fastwsp_host.worker: a job started once in a worker process that stays, its functions called in turn.

The twin of `@fastwsp/host/worker`'s `startWorker`. Python's own unit of a worker is a process: a process gives back all
its memory when it ends, and ending it is the one way to stop a synchronous call. So `start_worker` starts a fresh
Python, which imports the core once (unless `core=False`) and the job, runs the job once on its input, and answers
calls to the functions it gives, one at a time, until it is ended. The caller stays async and never blocks: the
process's pipes are asyncio's.
"""

from __future__ import annotations

import asyncio
import collections
import json
import math
import pickle
import struct
import sys
from dataclasses import dataclass
from typing import Any, Callable, NamedTuple

__all__ = ["Answer", "Measure", "Memory", "Sample", "Seconds", "Worker", "WorkerEnded", "WorkerError", "start_worker"]

HEAD = struct.Struct(">Q")
BOOT = "import json, sys; sys.path[:] = json.loads(sys.argv[1]); from fastwsp_host._child import main; main()"


@dataclass(frozen=True)
class Sample:
    """The worker's memory at a moment: `t` seconds after its job began (a clock that runs on through every call), and
    `memory`, the process's peak resident memory in bytes, or None where Python cannot read it (Windows)."""

    t: float
    memory: int | None


@dataclass(frozen=True)
class Seconds:
    """Seconds: `load`, the core and the job imported (the start's measure only; None for a call's); `core`, inside
    `tools.core`; `other`, the rest; `total`, from start to end."""

    load: float | None
    core: float
    other: float
    total: float


@dataclass(frozen=True)
class Memory:
    """The process's peak resident memory in bytes when the start or the call began, when it ended, and the
    difference; None where it cannot be read. It never falls, so `end` is also the peak so far."""

    start: int | None
    end: int | None
    grew: int | None


@dataclass(frozen=True)
class Measure:
    """How the start or a call ran: the core's version (None with `core=False`), the seconds, the memory, and the
    samples taken during it (at most one every `every` seconds, with the first and the last)."""

    version: str | None
    seconds: Seconds
    memory: Memory
    samples: tuple[Sample, ...]


class Answer(NamedTuple):
    """A call's result and how it ran."""

    result: Any
    measure: Measure


class WorkerEnded(Exception):
    """The worker ended before the call was answered, or before it was made. `reason` says why: what `end` was given
    (None when nothing), the `asyncio.CancelledError` of a running call that was cancelled, or the error that ended the
    worker by itself."""

    def __init__(self, reason: object) -> None:
        super().__init__(f"the worker has ended: {reason!r}" if reason is not None else "the worker has ended")
        self.reason = reason


class WorkerError(Exception):
    """An exception of the worker's that cannot be rebuilt here (its class cannot be pickled or imported): `name` is its
    type's full name and `message` its text. Its traceback in the worker is a note."""

    def __init__(self, name: str, message: str) -> None:
        super().__init__(f"{name}: {message}")
        self.name = name
        self.message = message


def _error(packed: tuple) -> BaseException:
    payload, name, message, trace = packed
    error: BaseException | None = None
    if payload is not None:
        try:
            error = pickle.loads(payload)
        except Exception:
            error = None
    if not isinstance(error, BaseException):
        error = WorkerError(name, message)
    error.add_note(f"raised in the worker:\n{trace.rstrip()}")
    return error


def _measure(m: dict, samples: list[Sample]) -> Measure:
    return Measure(m["version"], Seconds(m["load"], m["core"], m["other"], m["total"]),
                   Memory(m["start"], m["end"], m["grew"]), tuple(samples))


def _target(job: object) -> str:
    if isinstance(job, str):
        module, colon, attr = job.partition(":")
        if colon and module and attr:
            return job
        raise TypeError(f"job {job!r} is a function's place, 'module:function', or the function itself")
    module, name = getattr(job, "__module__", None), getattr(job, "__qualname__", None)
    if not callable(job) or not module or not name or "<" in name:
        raise TypeError(f"job {job!r} is a function a module defines, or its place, 'module:function'")
    if module == "__main__":
        raise TypeError(f"job {name} is defined in __main__, which the worker does not run; define it in a module")
    return f"{module}:{name}"


class _Call:
    __slots__ = ("ident", "name", "data", "future", "samples")

    def __init__(self, ident: int, name: str, data: bytes, future: asyncio.Future) -> None:
        self.ident = ident
        self.name = name
        self.data = data
        self.future = future
        self.samples: list[Sample] = []


class Worker:
    """A job started in a worker process that stays. Made by `start_worker`; `async with` ends it on leaving."""

    def __init__(self, process: asyncio.subprocess.Process, on_sample: Callable | None, on_message: Callable | None):
        self._process = process
        self._on_sample = on_sample
        self._on_message = on_message
        self._loop = asyncio.get_running_loop()
        self._state = "starting"
        self._reason: object = None
        self._started: asyncio.Future = self._loop.create_future()
        self._ended: asyncio.Future = self._loop.create_future()
        self._waiting: collections.deque[_Call] = collections.deque()
        self._running: _Call | None = None
        self._ids = 0
        self._start_samples: list[Sample] = []
        self.names: tuple[str, ...] = ()
        self.measure: Measure | None = None
        self._reader = self._loop.create_task(self._read())

    def _write(self, frame: tuple) -> None:
        data = pickle.dumps(frame, pickle.HIGHEST_PROTOCOL)
        self._process.stdin.write(HEAD.pack(len(data)) + data)

    async def _read(self) -> None:
        out = self._process.stdout
        try:
            while True:
                (n,) = HEAD.unpack(await out.readexactly(HEAD.size))
                self._on(pickle.loads(await out.readexactly(n)))
        except asyncio.IncompleteReadError:
            pass
        except Exception as error:
            self._finish(error)
            return
        code = await self._process.wait()
        self._finish(RuntimeError(f"the worker ended by itself (exit code {code})"))

    def _on(self, frame: tuple) -> None:
        if self._state == "ended":
            return
        kind = frame[0]
        try:
            if kind == "sample":
                sample = Sample(frame[1], frame[2])
                if self._state == "starting":
                    self._start_samples.append(sample)
                elif self._running is not None:
                    self._running.samples.append(sample)
                if self._on_sample is not None:
                    self._on_sample(sample)
            elif kind == "message":
                message = pickle.loads(frame[1])
                if self._on_message is not None:
                    self._on_message(message)
            elif kind == "started" and self._state == "starting":
                self.names = tuple(frame[1])
                self.measure = _measure(frame[2], self._start_samples)
                self._state = "ready"
                self._started.set_result(None)
                self._next()
            elif kind in ("reply", "failed") and self._running is not None and self._running.ident == frame[1]:
                call, self._running = self._running, None
                if not call.future.done():
                    if kind == "reply":
                        try:
                            call.future.set_result(Answer(pickle.loads(frame[2]), _measure(frame[3], call.samples)))
                        except Exception as error:  # a result this side cannot read fails its call alone
                            call.future.set_exception(error)
                    else:
                        call.future.set_exception(_error(frame[2]))
                self._next()
            elif kind == "error":
                self._finish(_error(frame[1]))
        except Exception as error:  # a callback that raises, or a message that cannot be read, ends the worker
            self._finish(error)

    def _next(self) -> None:
        if self._state != "ready" or self._running is not None or not self._waiting:
            return
        self._running = self._waiting.popleft()
        self._write(("call", self._running.ident, self._running.name, self._running.data))

    def _finish(self, reason: object) -> None:
        if self._state == "ended":
            return
        starting = self._state == "starting"
        self._state = "ended"
        self._reason = reason
        if self._process.returncode is None:
            try:
                self._process.kill()
            except ProcessLookupError:
                pass
        if starting and not self._started.done():
            self._started.set_exception(reason if isinstance(reason, BaseException) else WorkerEnded(reason))
        for call in [self._running, *self._waiting]:
            if call is not None and not call.future.done():
                call.future.set_exception(WorkerEnded(reason))
        self._running = None
        self._waiting.clear()
        if not self._ended.done():
            self._ended.set_result(reason)

    async def call(self, name: str, args: object = None) -> Answer:
        """Calls the function `name` with `args` in the worker, and gives its `Answer`. Calls run one at a time, in the
        order made; one is sent only once the one before it is answered. A function that raises raises here, with
        its traceback in the worker as a note, and the worker stays. Cancelling a call not yet sent withdraws it;
        cancelling one that is running ends the worker, as nothing else stops a synchronous call, and every call still
        waiting raises `WorkerEnded`."""
        if self._state == "ended":
            raise WorkerEnded(self._reason)
        if not isinstance(name, str) or name not in self.names:
            raise TypeError(f"no function {name!r} to call; there are {', '.join(self.names)}")
        data = pickle.dumps(args, pickle.HIGHEST_PROTOCOL)  # arguments that cannot cross fail here, alone
        self._ids += 1
        call = _Call(self._ids, name, data, self._loop.create_future())
        self._waiting.append(call)
        self._next()
        try:
            return await call.future
        except asyncio.CancelledError as cancelled:
            if call in self._waiting:
                self._waiting.remove(call)
            elif self._running is call:
                self._finish(cancelled)
            raise

    async def end(self, reason: object = None) -> object:
        """Ends the worker at once, its process killed: every call not answered raises `WorkerEnded(reason)`, as does
        every later call. Waits for the process to be gone, and gives the reason it ended (the first, if it had
        ended already)."""
        self._finish(reason)
        await self._process.wait()
        await asyncio.shield(self._reader)
        return self._ended.result()

    @property
    def ended(self) -> asyncio.Future:
        """Settles, never raising, when the worker ends, with the reason: `end`'s, a running call's cancellation, or
        the error that ended the worker by itself."""
        return asyncio.shield(self._ended)

    async def __aenter__(self) -> "Worker":
        return self

    async def __aexit__(self, *exc: object) -> None:
        await self.end()


async def start_worker(job: str | Callable, input: object = None, *, core: bool = True, every: float = 0.025,
                       on_sample: Callable[[Sample], object] | None = None,
                       on_message: Callable[[object], object] | None = None) -> Worker:
    """Starts `job` in a fresh worker process that stays until `end()`. `job` is a function a module defines, or its
    place, `"module:function"`; the worker imports it by that name, with the caller's import path. It is run once,
    as `job(input, tools)`, and may be async; what it gives holds the functions `call` takes: a mapping of functions,
    or an object with methods (none whose name begins with an underscore). `tools` holds `fastwsp` (the core, or None
    with `core=False`), `core(fn)`, `sample()` and `send(message)`. A job that raises, or gives no functions, raises
    here with its exception. `every` is the fewest seconds between two samples."""
    if not isinstance(core, bool):
        raise TypeError(f"core is {core!r}; it is True (the worker imports fastwsp) or False (none)")
    if isinstance(every, bool) or not isinstance(every, (int, float)) or math.isnan(every) or every < 0:
        raise ValueError(f"every is {every!r}; it is a number of seconds, 0 or more (math.inf: the first and the last)")
    for label, fn in (("on_sample", on_sample), ("on_message", on_message)):
        if fn is not None and not callable(fn):
            raise TypeError(f"{label} is a function, or None")
    target = _target(job)
    data = pickle.dumps(input, pickle.HIGHEST_PROTOCOL)  # an input that cannot cross fails before a process starts
    process = await asyncio.create_subprocess_exec(sys.executable, "-c", BOOT, json.dumps(sys.path),
                                                   stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE)
    worker = Worker(process, on_sample, on_message)
    try:
        worker._write(("start", target, data, core, float(every)))
        await worker._started
    except BaseException as error:
        worker._finish(error)
        await worker._process.wait()
        raise
    return worker
