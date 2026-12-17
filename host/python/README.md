# fastwsp-host

fastwsp's protocol runs, driven asynchronously. The core, [`fastwsp`](https://pypi.org/project/fastwsp/), never waits on anyone: a protocol run is `plan`, one session for each call, then `judge`, all synchronous and call-free. This package is the part that waits. `run` starts the session of every call of a plan, awaits each call's programmer (a model, a person, a search: any async function) for its answer, submits it, and judges the plan, with at most `limit` calls at once. The outcomes reach `judge` in the plan's order, so the record is the one a one-by-one run writes, whatever finished first.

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
p = plan(task, rule, rule.digest, ["right", "zero"], 2, 20261204, 5)

answers = {"right": render(table.reference), "zero": "arch 3-6-3-3 relu relu linear"}

async def programmer(call, aim):
    return answers[call.arm]

done = asyncio.run(run(p, programmer, limit=2, timeout=60))
print(done.record.digest(), done.failed)
```

- `run(plan, programmer, *, limit=None, timeout=None)`: `await programmer(call, aim)` gives the call's answer. `call` is the plan's call: `index`, `repeat`, `slot`, `position`, `arm`, `view`, `member`. `aim` is the session without `submit`: `view`, `digest`, `offer`, `score`, `calls`, `remaining`; it raises `RuntimeError` once the call has ended. `timeout` is in seconds.
- A programmer that raises an `Exception` or overruns its timeout answers nothing (`None`) and is named in `Run.failed` as `(index, what)`.
- A cancellation is not caught: the run's own, or a call's, ends the run with `asyncio.CancelledError` and no record.

Python 3.11 or later; `fastwsp` 0.6 is its one dependency. Apache-2.0, by Peter Styk (https://styk.tv).
