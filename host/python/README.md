# fastwsp-host

fastwsp's protocol runs, driven asynchronously, and a job run in a worker process that stays. The core, [`fastwsp`](https://pypi.org/project/fastwsp/), never waits on anyone: a protocol run is `plan`, one session for each call, then `judge`, all synchronous and call-free. This package is the part that waits. `run` starts the session of every call of a plan, awaits each call's programmer (a model, a person, a search: any async function) for its answer, submits it, and judges the plan, with at most `limit` calls at once. The outcomes reach `judge` in the plan's order, so the record is the one a one-by-one run writes, whatever finished first.

```python
import asyncio

from fastwsp.ground.text import render
from fastwsp.host.protocol import plan
from fastwsp.host.task import Task
from fastwsp.make.data import from_rule
from fastwsp.measure.stat import SuccessRule
from fastwsp_host import run

table = from_rule("D5", 20261204)
names = (["fuel", "load", "dist"], ["wait", "refuel", "deliver"])
task = Task.write(table, names, "arch 3-6-3-3 relu relu linear", 57, 0)
rule = SuccessRule("P1", size_limit=57)
p = plan(task, rule, rule.digest(), ["right", "zero"], 2, 20261204, 5)

answers = {"right": render(table.reference), "zero": "arch 3-6-3-3 relu relu linear"}

async def programmer(call, aim):
    return answers[call.arm]

done = asyncio.run(run(p, programmer, limit=2, timeout=60))
print(done.record.digest(), done.failed)
```

- `run(plan, programmer, *, limit=None, timeout=None)`: `await programmer(call, aim)` gives the call's answer. `call` is the plan's call: `index`, `repeat`, `slot`, `position`, `arm`, `view`, `member`. `aim` is the session without `submit`: `view`, `digest`, `offer`, `score`, `calls`, `remaining`; it raises `RuntimeError` once the call has ended. `timeout` is in seconds.
- A programmer that raises an `Exception` or overruns its timeout answers nothing (`None`) and is named in `Run.failed` as `(index, what)`.
- A cancellation is not caught: the run's own, or a call's, ends the run with `asyncio.CancelledError` and no record.

## A worker that stays: `fastwsp_host.worker`

`start_worker` starts a job once in a worker process that stays, and calls its functions until it is ended: for a job that costs much to load, or keeps what it built from one call to the next. It is the twin of `startWorker` in `@fastwsp/host/worker`, and of `fastwsp_host::worker::start_worker` in the Rust crate `fastwsp-host`, whose worker is a thread. A process gives back all its memory when it ends, and ending it is the one way to stop a synchronous call.

```python
# fold.py: a module the worker imports by name; what start gives lives from call to call
from fastwsp.make.data import ObservedFold, from_rule


def start(input, tools):
    table = tools.core(lambda: from_rule("D5", input["seed"]))
    fold = ObservedFold(table.domain, table.classes)

    def add(times, tools):
        for _ in range(times):
            tools.core(lambda: fold.add_all(table.points, "aim"))
        return fold.seen

    return {"add": add, "digest": lambda _, tools: fold.digest()}
```

```python
import asyncio

from fastwsp_host.worker import start_worker


async def main():
    async with await start_worker("fold:start", {"seed": 20261204}) as worker:
        print(worker.names)                                 # ('add', 'digest')
        result, measure = await worker.call("add", 10)      # 5120 points seen, and how the call ran
        again = await worker.call("add", 10)                # 10240: the fold stayed


asyncio.run(main())
```

- `start_worker(job, input=None, *, core=True, every=0.025, on_sample=None, on_message=None)` starts a fresh Python, which imports the core once and then `job`.
  - `job` is a function a module defines, or its place, `"module:function"`. The worker imports it by that name, with the caller's import path, so a function of the script being run (`__main__`) is refused.
  - The job runs once, as `job(input, tools)`, sync or async. What it gives holds the functions to call: a mapping of functions, or an object with methods, such as a class's instance; a class is a job too. Names that begin with an underscore, and properties, are left out. `worker.names` lists the rest, sorted.
  - A job that raises, or gives no functions, raises from `start_worker` with its own exception.
  - `tools` holds `fastwsp` (the core, or `None` with `core=False`), `core(fn)`, which counts `fn`'s time as the core's, `sample()`, and `send(message)`, which reaches `on_message`.
  - `worker.measure` says how it started: the core's `version`; `seconds` (`load`, `core`, `other`, `total`); `memory` (`start`, `end`, `grew`); and `samples`.
- `await worker.call(name, args)` gives an `Answer(result, measure)`, and each function is called as `fn(args, tools)`, sync or async.
  - Calls run one at a time, in the order made. A function that raises raises here, with its traceback in the worker as a note, and the worker stays.
  - The arguments, results and messages cross pickled. One that cannot be pickled fails its call alone. An exception whose class cannot cross is raised as `WorkerError`, with its name and message.
  - The memory is the worker process's peak resident memory in bytes, `None` on Windows. It never falls, so the memory a call grows stays with the worker, and the next call begins from it.
  - Cancelling a call not yet sent withdraws it. Cancelling one that is running kills the worker, as nothing else stops a synchronous call, and every call still waiting raises `WorkerEnded`.
- `await worker.end(reason=None)` kills the worker and waits until it is gone. Every call not answered raises `WorkerEnded(reason)`, as does every later call. `async with` ends it on leaving.
- `await worker.ended` gives the reason the worker ended, and never raises: `end`'s reason, a running call's cancellation, or the error when it ended by itself.
- The job's prints go to stderr, so they never mix with the worker's messages.

Python 3.11 or later; `fastwsp` 0.6 is its one dependency. Apache-2.0, by Peter Styk (https://styk.tv).
