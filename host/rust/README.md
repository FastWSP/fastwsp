# fastwsp-host

fastwsp driven from outside, in Rust: a job started once on a worker thread that stays, its calls answered in turn, each measured. The core, [`fastwsp`](https://crates.io/crates/fastwsp), is synchronous and makes no threads; this crate holds the thread. `start_worker` is the twin of `startWorker` in `@fastwsp/host/worker` and of `fastwsp_host.worker.start_worker` in Python. For a job that costs much to set up, or keeps what it built from one call to the next.

```rust
use fastwsp::ground::seed::Seed;
use fastwsp::law::table::{Keep, Role};
use fastwsp::make::data::{from_rule, ObservedFold, Points};
use fastwsp_host::worker::{start_worker, Options, Tools};

// The job runs once, on the worker's thread: what it gives is the state every call is given.
let worker = start_worker(
    |tools| {
        let table = tools.core(|| from_rule("D5", Some(Seed(20261204)))).unwrap();
        let Points::Classes(points) = table.points else { unreachable!() };
        let fold = ObservedFold::new(&table.domain, &table.classes, Keep::All).unwrap();
        (points, fold)
    },
    Options::new(),
)
.unwrap();

// A call is a closure over the state, run on the worker's thread.
let add = |times: usize| {
    move |(points, fold): &mut (Vec<_>, ObservedFold), tools: &Tools| {
        for _ in 0..times {
            tools.core(|| fold.add_all(points, Role::Aim)).unwrap();
        }
        fold.seen()
    }
};
let answer = worker.call(add(10)).unwrap();
assert_eq!(answer.result, 5_120); // and answer.measure says how the call ran
assert_eq!(worker.call(add(10)).unwrap().result, 10_240); // the fold stayed
worker.end(); // the fold is dropped on the worker's thread before end returns
```

- `start_worker(job, options)` starts a thread and runs `job(&tools)` on it once. What the job gives is the worker's state, which never leaves that thread, so it need not be `Send`. A job that panics fails the start with `StartError::Panic`; `try_start_worker` takes a job that gives a `Result`, and its error fails the start with `StartError::Job`.
- `worker.measure()` says how the job ran: the core's `version`; `time` (`core`, `other`, `total`); `memory` (`start`, `end`, `grew`); and `samples`.
- `worker.call(f)` runs `f(&mut state, &tools)` on the worker's thread and gives an `Answer { result, measure }`, the call's own time, memory and samples.
  - Calls run one at a time, in the order made. The `Worker` is `Send` and `Sync`, so calls may come from many threads at once.
  - A call that gives an error gives it as its result, and the worker stays. A call that panics ends the worker, as the state it leaves may be half changed: it, every call waiting, and every later call give `Ended::Panic` with the panic's message.
  - `worker.send(f)` queues a call without waiting and gives a `Pending`: `wait()`, `wait_timeout(d)` (which gives the call back if it has not been answered), `is_settled()`, and `withdraw()`, which takes a call still waiting out of the queue, so it never runs, and gives back one already running.
- `tools.core(f)` counts `f`'s time as the core's; `tools.sample()` takes a sample; `tools.ending()` says the worker is ending.
- `worker.end()` ends the worker. Every call still waiting, and every later call, gives `Ended::End`. It waits for the running call to end and the state to be dropped, then gives the reason the worker ended. `worker.ended()` gives it too, once the worker has ended. Dropping the `Worker` ends it without waiting, with `Ended::Dropped`.
- A thread is not a process: nothing stops a call while it runs, and the memory the state holds is the process's own. A long call can look at `tools.ending()` and return early. Where a call must be stoppable from outside, the worker is a process, which is the Python twin's form.
- `Options::new()` takes, as wanted:
  - `memory(reader)`, a function giving bytes, which samples and measures read on the worker's thread (a counting global allocator's bytes in use, for instance). Without one, memory is `None`.
  - `every(d)`, the least time between two samples, 25 ms by default. The first and last of the start and of each call are always taken.
  - `on_sample(f)`, called with each sample as it is taken.
  - `name(n)` and `stack_size(bytes)` for the thread.

`fastwsp` 0.6 is its one dependency. No unsafe code. Apache-2.0, by [Peter Styk](https://styk.tv).
