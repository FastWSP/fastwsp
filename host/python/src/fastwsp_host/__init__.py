"""fastwsp_host: fastwsp's protocol runs, driven from outside and asynchronously.

fastwsp's core never waits on anyone: a protocol run is `plan`, one session for each call, then `judge`, all
synchronous and call-free. This package is the part that waits. `run` starts the session of every call of a plan,
awaits each call's programmer (a model, a person, a search: any async function) for its answer, submits it, and judges
the plan, with at most `limit` calls at once. The outcomes reach `judge` in the plan's order, so the record is the one
a one-by-one run writes, whatever finished first.

`fastwsp_host.worker` runs a job in a worker process that stays: `start_worker`, the twin of `@fastwsp/host/worker`'s
`startWorker`. Importing this package imports nothing of the core, so a worker started with `core=False` holds none.
"""

from __future__ import annotations

import asyncio
from dataclasses import dataclass
from typing import Any, Awaitable, Callable

__all__ = ["Aim", "Call", "Run", "run"]
__version__ = "0.4.0"


@dataclass(frozen=True)
class Call:
    """One call of a plan, as the plan states it: its index in the plan, its repeat, its slot in the repeat, its position
    in the whole run, its arm, the view it is posed in, and the member it reads (or None)."""

    index: int
    repeat: int
    slot: int
    position: int
    arm: str
    view: str
    member: str | None


class Aim:
    """What a programmer holds of its call's session: the view and its digest, offers and their scores, and the calls
    spent and left. Not `submit`: the host submits the answer the programmer returns. Once the call has ended, every
    use is refused with `RuntimeError`, so a programmer that outlived its timeout spends nothing."""

    __slots__ = ("_session", "_index")

    def __init__(self, session: Any, index: int) -> None:
        self._session = session
        self._index = index

    def _open(self) -> Any:
        if self._session is None:
            raise RuntimeError(f"call {self._index} has ended")
        return self._session

    @property
    def view(self) -> bytes:
        return self._open().view

    @property
    def digest(self) -> str:
        return self._open().digest

    def offer(self, candidate: object) -> Any:
        return self._open().offer(candidate)

    def score(self, ticket: Any) -> Any:
        return self._open().score(ticket)

    @property
    def calls(self) -> int:
        return self._open().calls

    @property
    def remaining(self) -> int:
        return self._open().remaining

    def _end(self) -> Any:
        session, self._session = self._session, None
        return session


@dataclass(frozen=True)
class Run:
    """A run's judgement (`record`, the core's `Record`), its outcomes in the plan's order, and the calls whose programmer
    raised or overran its timeout, as `(index, what)`: each of them answered nothing."""

    record: Any
    outcomes: list[Any]
    failed: list[tuple[int, str]]


Programmer = Callable[[Call, Aim], Awaitable[object]]


async def run(plan: Any, programmer: Programmer, *, limit: int | None = None, timeout: float | None = None) -> Run:
    """Every call of `plan` (a `fastwsp.host.protocol.Plan`): its session started as the call starts, `await
    programmer(call, aim)` for its answer, the answer submitted; at most `limit` calls at once (None: every call at
    once); each programmer given at most `timeout` seconds (None: no limit). A programmer that raises an `Exception`,
    or overruns its timeout, answers nothing (None) and is named in `Run.failed`. A cancellation is not caught: the run's
    own, or a call's, ends the run with `asyncio.CancelledError` and no record. Then the plan is judged on the outcomes
    in its own order."""
    from fastwsp.host.protocol import judge

    if limit is not None and (isinstance(limit, bool) or not isinstance(limit, int) or limit < 1):
        raise ValueError(f"limit is {limit!r}; it is a whole number of at least 1, or None")
    if timeout is not None and (isinstance(timeout, bool) or not timeout > 0):
        raise ValueError(f"timeout is {timeout!r}; it is a positive number of seconds, or None")
    calls = [Call(i, *c) for i, c in enumerate(plan.calls)]
    gate = asyncio.Semaphore(limit if limit is not None else max(1, len(calls)))
    outcomes: list[Any] = [None] * len(calls)
    failed: list[tuple[int, str]] = []

    async def one(call: Call) -> None:
        async with gate:
            aim = Aim(plan.start(call.index), call.index)
            try:
                clock = asyncio.timeout(timeout)
                try:
                    async with clock:
                        answer = await programmer(call, aim)
                except Exception as e:  # a cancellation is a BaseException and passes through
                    answer = None
                    overran = isinstance(e, TimeoutError) and clock.expired()
                    failed.append((call.index, f"no answer within {timeout} s" if overran else f"{type(e).__name__}: {e}"))
                outcomes[call.index] = aim._end().submit(answer)
            finally:
                aim._end()

    async with asyncio.TaskGroup() as group:
        for call in calls:
            group.create_task(one(call))
    cancelled = [i for i, o in enumerate(outcomes) if o is None]
    if cancelled:  # a task group lets a cancelled child pass; the run has no record without it
        raise asyncio.CancelledError(f"call {cancelled[0]} was cancelled, so the plan has no record")
    failed.sort()
    return Run(judge(plan, outcomes), outcomes, failed)
