"""The worker process of `fastwsp_host.worker.start_worker`: its job started once, then its functions called in turn.

The parent starts `python -c` with the bootstrap in worker.py, which sets the parent's import path and calls `main`.
The parent's messages come in on stdin and the worker's go out on stdout, each a frame: eight bytes of length, then a
pickle. The job's own prints would break the frames, so stdout is moved to stderr and stdin to the null device before
the job is imported. Every value of the job (its input, the arguments, the results and messages, an exception) is
pickled on its own inside the frame, so one the other side cannot read fails alone.

This module imports nothing of the core unless the start asks for it, and nothing of fastwsp_host's own `run`.
"""

from __future__ import annotations

import asyncio
import importlib
import inspect
import os
import pickle
import struct
import sys
import time
import traceback
import types
from collections.abc import Mapping

# The core minor this host works with; a core of another minor is refused. tools/bump.py moves it with the core.
CORE_MINOR = "0.9"
HEAD = struct.Struct(">Q")


def peak() -> int | None:
    """The process's peak resident memory in bytes, which never falls; None where Python cannot read it (Windows)."""
    try:
        import resource
    except ImportError:
        return None
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return rss if sys.platform == "darwin" else rss * 1024


def packed(error: BaseException) -> tuple:
    """An exception as it crosses: itself pickled where it can be, its type's name, its message and its traceback."""
    try:
        payload = pickle.dumps(error, pickle.HIGHEST_PROTOCOL)
    except Exception:
        payload = None
    name = f"{type(error).__module__}.{type(error).__qualname__}"
    return payload, name, str(error), "".join(traceback.format_exception(error))


def names_of(obj: object) -> list[str]:
    """What a started job answers to: a mapping's callable values by key, or an object's callable attributes (its own
    and its class's methods, or a module's functions), never a name that begins with an underscore, and never a
    property. A built-in value (a number, a string, a list, None) answers to nothing, whatever methods its type has."""
    if isinstance(obj, Mapping):
        found = [k for k, v in obj.items() if isinstance(k, str) and not k.startswith("_") and callable(v)]
    elif type(obj).__module__ == "builtins" and not isinstance(obj, types.ModuleType):
        found = []
    else:
        found = []
        for name in dir(obj):
            if name.startswith("_"):
                continue
            try:
                value = inspect.getattr_static(obj, name)
            except AttributeError:
                continue
            if callable(value) or isinstance(value, (staticmethod, classmethod)):
                found.append(name)
    return sorted(found)


class Tools:
    """What a job holds beside its input: the core (or None), the clock of the core's calls, samples and messages."""

    __slots__ = ("fastwsp", "_worker")

    def __init__(self, fastwsp: object, worker: "Worker") -> None:
        self.fastwsp = fastwsp
        self._worker = worker

    def core(self, fn):
        """Calls `fn()` and counts its time as the core's; a call inside another counts once."""
        return self._worker.timed(fn)

    def sample(self) -> None:
        """A sample of the memory now, unless one was taken less than `every` seconds ago."""
        self._worker.sample(False)

    def send(self, message: object) -> None:
        """Sends `message` to the parent's `on_message`; it is pickled at once, so one that cannot be raises here."""
        self._worker.post(("message", pickle.dumps(message, pickle.HIGHEST_PROTOCOL)))


class Worker:
    def __init__(self, inp, out) -> None:
        self.inp = inp
        self.out = out
        self.every = 0.0
        self.spent = 0.0
        self.depth = 0
        self.begun: float | None = None
        self.last = -float("inf")
        self.loop = asyncio.new_event_loop()

    def post(self, frame: tuple) -> None:
        data = pickle.dumps(frame, pickle.HIGHEST_PROTOCOL)
        self.out.write(HEAD.pack(len(data)))
        self.out.write(data)
        self.out.flush()

    def receive(self) -> tuple | None:
        head = self.inp.read(HEAD.size)
        if len(head) < HEAD.size:
            return None
        (n,) = HEAD.unpack(head)
        data = self.inp.read(n)
        if len(data) < n:
            return None
        return pickle.loads(data)

    def sample(self, force: bool) -> int | None:
        """Takes a sample unless one was taken less than `every` ago and `force` is false; the memory it read."""
        t = time.perf_counter() - self.begun
        if not force and t - self.last < self.every:
            return None
        self.last = t
        memory = peak()
        self.post(("sample", t, memory))
        return memory

    def timed(self, fn):
        t = time.perf_counter()
        self.depth += 1
        try:
            return fn()
        finally:
            self.depth -= 1
            if self.depth == 0:
                self.spent += time.perf_counter() - t
                self.sample(False)

    def settle(self, value):
        """A value, or what it resolves to when it is awaitable: a job and its functions may be sync or async."""
        return self.loop.run_until_complete(value) if inspect.isawaitable(value) else value

    def span(self):
        """The time and memory from here to when the function it gives is called; the first span starts the clock."""
        if self.begun is None:
            self.begun = time.perf_counter()
        t = time.perf_counter()
        core = self.spent
        # One read for the first sample and the start, and one for the last and the end, so each pair is the same.
        start = self.sample(True)

        def stop() -> dict:
            end = self.sample(True)
            total = time.perf_counter() - t
            inside = self.spent - core
            grew = None if start is None or end is None else end - start
            return {"core": inside, "other": max(0.0, total - inside), "total": total, "start": start, "end": end,
                    "grew": grew}

        return stop

    def run(self) -> None:
        first = self.receive()
        if first is None:
            return
        _, target, data, core, self.every = first
        try:
            started = time.perf_counter()
            fastwsp = None
            if core:
                import fastwsp
                from fastwsp_host import __version__ as host

                if not str(getattr(fastwsp, "__version__", "")).startswith(f"{CORE_MINOR}."):
                    raise ValueError(f"fastwsp-host {host} works with fastwsp {CORE_MINOR}; this core is "
                                     f"{getattr(fastwsp, '__version__', None)}")
            module, _, attr = target.partition(":")
            job = importlib.import_module(module)
            for part in attr.split("."):
                job = getattr(job, part)
            if not callable(job):
                raise TypeError(f"{target} is not a function; a job is a function of (input, tools)")
            load = time.perf_counter() - started
            version = getattr(fastwsp, "__version__", None) if fastwsp is not None else None
            tools = Tools(fastwsp, self)
            stop = self.span()
            obj = self.settle(job(pickle.loads(data), tools))
            names = names_of(obj)
            if not names:
                raise TypeError(f"{target} gives no functions to call; for start_worker it gives an object of them "
                                "(a mapping of functions, or an object with methods)")
            self.post(("started", names, {"version": version, "load": load, **stop()}))
        except Exception as error:
            self.post(("error", packed(error)))
            return
        while (frame := self.receive()) is not None:
            _, ident, name, data = frame
            try:
                if name not in names:
                    raise TypeError(f"no function {name!r} to call; there are {', '.join(names)}")
                fn = obj[name] if isinstance(obj, Mapping) else getattr(obj, name)
                stop = self.span()
                result = self.settle(fn(pickle.loads(data), tools))
                payload = pickle.dumps(result, pickle.HIGHEST_PROTOCOL)
                self.post(("reply", ident, payload, {"version": version, "load": None, **stop()}))
            except Exception as error:
                self.post(("failed", ident, packed(error)))


def main() -> None:
    # The frames get stdin and stdout's own descriptors; the job's prints go to stderr, and its reads find nothing.
    inp_fd, out_fd = os.dup(0), os.dup(1)
    if sys.platform == "win32":
        import msvcrt

        for fd in (inp_fd, out_fd):
            msvcrt.setmode(fd, os.O_BINARY)
    null = os.open(os.devnull, os.O_RDONLY)
    os.dup2(null, 0)
    os.close(null)
    os.dup2(2, 1)
    # Its prints go out a line at a time, as stderr's do, so ending the process loses none already printed.
    sys.stdout.reconfigure(line_buffering=True)
    with os.fdopen(inp_fd, "rb") as inp, os.fdopen(out_fd, "wb") as out:
        Worker(inp, out).run()
