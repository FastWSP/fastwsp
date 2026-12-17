# @fastwsp/host

fastwsp's protocol runs, driven asynchronously. The core, [`@fastwsp/fastwsp`](https://www.npmjs.com/package/@fastwsp/fastwsp), never waits on anyone: a protocol run is `plan`, one session for each call, then `judge`, all synchronous. This package is the part that waits. `run` starts the session of every call of a plan, awaits each call's programmer (a model, a person, a search: any async function) for its answer, submits it, and judges the plan, with at most `limit` calls at once. The outcomes reach `judge` in the plan's order, so the record is the one a one-by-one run writes, whatever finished first.

```js
import { host, make, measure } from "@fastwsp/fastwsp";
import { run } from "@fastwsp/host";

const table = make.data.fromRule("D5", 20261204);
const names = [["fuel", "load", "dist"], ["wait", "refuel", "deliver"]];
const task = host.task.Task.write(table, names, "arch 3-6-3-3 relu relu linear", 57, 0);
const rule = new measure.stat.SuccessRule("P1", { "size-limit": 57 });
const plan = host.protocol.plan(task, rule, rule.digest, ["right", "zero"], 2, 20261204, 5);

const answers = { right: String(table.reference), zero: "arch 3-6-3-3 relu relu linear" };
const { record, failed } = await run(plan, async (call, aim, signal) => answers[call.arm], { limit: 2, timeout: 60_000 });
console.log(record.digest(), failed);
```

- `run(plan, programmer, { limit, timeout, signal })`: `programmer(call, aim, signal)` gives the call's answer, or a promise of it. `call` is the plan's call: `index`, `repeat`, `slot`, `position`, `arm`, `view`, `member`. `aim` is the session without `submit`: `view`, `digest`, `offer`, `score`, `calls`, `remaining`; it throws once the call has ended. `signal` aborts when the call's `timeout` (milliseconds) passes or the run is aborted.
- A programmer that throws or overruns its timeout answers nothing (`null`) and is named in `failed` as `[index, what]`.
- Aborting the run's own `signal` ends the run with its reason and no record.

The package has no dependencies; `@fastwsp/fastwsp` 0.6 is its peer. Apache-2.0, by Peter Styk (https://styk.tv).
