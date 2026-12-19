# Changelog of the host packages

What each release of the host line (`host-v*`: `@fastwsp/host` on npm, `fastwsp-host` on PyPI and on crates.io)
changes for code that uses it, newest first. The core's own changes are in the repository's CHANGELOG.md.

## Unreleased

- The host packages move with the core to its 0.8 line, which its 0.8.0 begins. `@fastwsp/host` takes
  `@fastwsp/fastwsp` 0.8 as its peer, `fastwsp-host` on PyPI and on crates.io depends on `fastwsp` 0.8, and the
  JavaScript Worker and the Python worker process refuse a core of 0.6, as they refuse any other line. The line is one
  constant in each language (`coreMinor` in `version.js`, `CORE_MINOR` beside the Python worker's check), and the
  core's `tools/bump.py` moves it, with the manifests and the READMEs, when the core begins a new line.
- The examples call a success rule's `digest()`, a method from the core's 0.8.0.
- Rust: `Options::memory`'s documentation says that a call's end counts the samples it has taken, whose number follows
  the call's time, and that `every(Duration::MAX)` keeps them to two. The crate's memory test takes only those two: it
  failed now and then when a slow first call took one sample more than the second.

## 0.5.0

- `fastwsp-host`, a Rust crate: `fastwsp_host::worker::start_worker(job, options)`, the twin of `startWorker` and of
  Python's `start_worker`, with a thread as its worker. The job runs once on the thread, and what it gives is the
  state, which never leaves it, so it need not be `Send`. `worker.call(f)` runs the closure `f(&mut state, &tools)`
  there and gives `Answer { result, measure }`, the call's own time (`core`, `other`, `total`), memory and samples;
  calls run one at a time in the order made, from any number of threads. `worker.send(f)` queues a call and gives a
  `Pending` to wait for, with a timeout or not, or to withdraw while it waits. A call that panics ends the worker, and
  every call not answered gives `Ended::Panic`. `worker.end()` fails the calls waiting, waits for the running one and
  drops the state; dropping the worker ends it without waiting. Nothing stops a running call on a thread:
  `tools.ending()` lets a long one return early. Memory is what `Options::memory`'s reader gives. `try_start_worker`
  takes a job that can fail.
- Python's `start_worker`: a measure's `memory.start` and `memory.end` are the readings of its first and last samples,
  taken once. Each was read again just after its sample, so it could be a page above it.
- `@fastwsp/host` moves to 0.5.0 with the line, unchanged.

## 0.4.0

- `fastwsp_host.worker.start_worker(job, input, *, core, every, on_sample, on_message)`, in Python: the twin of
  `startWorker`, a job started once in a worker process that stays. `job` is a function a module defines, or
  `"module:function"`; what it gives (a mapping of functions, or an object with methods) holds the functions
  `await worker.call(name, args)` calls, one at a time in the order made, each giving `Answer(result, measure)` with
  the call's own seconds, memory (the process's peak resident memory) and samples. A function that raises raises at the
  call and the worker stays. Cancelling a call not yet sent withdraws it; cancelling one that is running kills the
  worker. `await worker.end(reason)` kills it and waits; `worker.ended` gives the reason it ended; `async with` ends it.
  `core=False` imports no core. The job's prints go to stderr.
- `import fastwsp_host` no longer imports the core; `run` imports it when called.
- `@fastwsp/host` moves to 0.4.0 with the line, unchanged.

## 0.3.0

- `startWorker(job, input, options)`, in `@fastwsp/host/worker`: a module started once in a Worker that stays. Its
  default export, `async (input, tools) => object`, gives the functions the page calls with `call(name, args, {
  transfer, signal })`, one at a time in the order made, each giving `{ result, measure }` with the call's own time,
  memory and samples. A function that throws rejects its call and the Worker stays. Aborting a call not yet sent
  withdraws it; aborting one that is running ends the Worker. `end(reason)` ends it at once, and `ended` gives the
  reason it ended.
- `core: false`, for `runInWorker` and `startWorker`: no core is loaded, for a job whose own module holds what it
  needs; `tools.fastwsp` and `measure.version` are then `null`.
- `tools.watchMemory(memory)`: a `WebAssembly.Memory`, or a function giving bytes, added to the memory samples and
  measures read.
- `fastwsp-host` moves to 0.3.0 with the line, unchanged.

## 0.2.0

- `@fastwsp/host/worker`, in JavaScript: `runInWorker(job, input, options)` runs a job module's default export in a
  fresh Worker (a worker thread in Node) that loads the core once and is ended when the job settles, so each run starts
  from the module's memory at load. It gives `{ result, measure }`: the time to load, in the core, in stores and
  elsewhere, and the module's memory at load and at the end, with samples. Aborting its `signal` ends the Worker at
  once.
- `openStore(name, { directory })`: values kept as their bytes in the origin's private file system, each file named by
  the value's digest. `get` refuses bytes whose SHA-256 is not the digest (`DigestMismatch`); `put` checks the quota
  first; each file's use holds a Web Lock where the browser has them.
- `fastwsp-host` moves to 0.2.0 with the line, unchanged.

## 0.1.0

- `run(plan, programmer, limit, timeout)`, in Python and JavaScript: a protocol plan's calls answered by async
  programmers, at most `limit` at once, and the plan judged in its own order.
