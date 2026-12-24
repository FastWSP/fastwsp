# @fastwsp/host

fastwsp driven from outside. The core, [`@fastwsp/fastwsp`](https://www.npmjs.com/package/@fastwsp/fastwsp), never waits on anyone and never touches a file: it takes values and gives values, synchronously. This package is the part that waits, and the part that runs it where a page or a server needs it.

- **`run`**, from `@fastwsp/host`: a protocol plan's calls answered by async programmers, at most `limit` at once, and the plan judged in its own order.
- **`runInWorker`, `startWorker` and `openStore`**, from `@fastwsp/host/worker`: fastwsp in a Worker of its own, for one job or kept for many calls, measured, and its values kept in the browser's private file system by their digests.

## A protocol plan, run asynchronously

```js
import { host, make, measure } from "@fastwsp/fastwsp";
import { run } from "@fastwsp/host";

const table = make.data.fromRule("D5", 20261204);
const names = [["fuel", "load", "dist"], ["wait", "refuel", "deliver"]];
const task = host.task.Task.write(table, names, "arch 3-6-3-3 relu relu linear", 57, 0);
const rule = new measure.stat.SuccessRule("P1", { "size-limit": 57 });
const plan = host.protocol.plan(task, rule, rule.digest(), ["right", "zero"], 2, 20261204, 5);

const answers = { right: String(table.reference), zero: "arch 3-6-3-3 relu relu linear" };
const { record, failed } = await run(plan, async (call, aim, signal) => answers[call.arm], { limit: 2, timeout: 60_000 });
console.log(record.digest(), failed);
```

- `run(plan, programmer, { limit, timeout, signal })`: `programmer(call, aim, signal)` gives the call's answer, or a promise of it. `call` is the plan's call: `index`, `repeat`, `slot`, `position`, `arm`, `view`, `member`. `aim` is the session without `submit`: `view`, `digest`, `offer`, `score`, `calls`, `remaining`; it throws once the call has ended. `signal` aborts when the call's `timeout` (milliseconds) passes or the run is aborted.
- A programmer that throws or overruns its timeout answers nothing (`null`) and is named in `failed` as `[index, what]`.
- Aborting the run's own `signal` ends the run with its reason and no record.

The record is the one a one-by-one run writes, whatever finished first: the outcomes reach `judge` in the plan's order.

## In a Worker of its own: `@fastwsp/host/worker`

A WebAssembly memory grows and never shrinks, so the way to give it back is to end the Worker that holds it. `runInWorker` starts a fresh Worker for each job, loads the core in it once, runs the job, and ends the Worker when the job settles. The page never loads the core at all.

```js
// job.js: runs in the Worker
export default async function job(input, tools) {
  const { fastwsp, core } = tools;
  const { Block } = fastwsp.ground.block;
  const store = await tools.openStore("mine");
  const block = core(() => Block.fromI32([input.length], input));
  const digest = await store.put(block);           // the file is named by block.digest()
  const back = await store.get(digest, Block);     // read back, its SHA-256 checked first
  return { digest, same: back.digest() === digest };
}
```

```js
// the page
import { runInWorker } from "@fastwsp/host/worker";

const { result, measure } = await runInWorker(new URL("./job.js", import.meta.url), [1, 2, 3], {
  core: new URL("/fastwsp/js/web.js", location.href), // the core's entry, served as is
  signal: AbortSignal.timeout(60_000),
  onSample: ({ t, memory }) => console.log(t, memory),
});
console.log(result, measure.ms, measure.memory);
```

- `runInWorker(job, input, { core, signal, every, transfer, onSample, onMessage })` runs the default export of the module `job`, `async (input, tools) => result`, and gives `{ result, measure }`.
  - `core` is the URL of the core's entry module, `js/web.js` in the package as served; left out, the Worker imports `@fastwsp/fastwsp` by name, as a bundler resolves it. The module's memory is measured when `core` is given (and always in Node); otherwise it is `null`.
  - Aborting `signal` ends the Worker at once, even inside a synchronous call, and the run rejects with its reason. A job that throws rejects with an error of the same name and message.
  - The buffers in `transfer` move into the Worker with `input` rather than being copied. A result that is an `ArrayBuffer`, or a typed array that is its whole buffer, moves out. Values of the core stay in the Worker: return their `bytes()`.
- The job's `tools`: `fastwsp`, the Worker's one core; `core(fn)`, which counts `fn`'s time as the core's; `sample()`; `send(message, transfer)`, to the page's `onMessage`; `openStore(name)`, whose time counts as the store's; and `watchMemory(memory)`, for a job's own module (below).
- `measure`: `version`, the core's; `ms`, the time to `load` the core and the job, then `core`, `store`, `other` and `total`; `memory`, the module's bytes at `load`, at the `end` (also its peak, as it never shrinks) and the bytes it `grew`; `samples`, at most one every `every` milliseconds (25 by default), with the first and the last.
- `openStore(name, { directory })`, in a dedicated Worker, opens a folder of the origin's private file system (or of `directory`):
  - `put(value)` writes `value.bytes()` to the file named by `value.digest()` and gives the digest. A file already of that length is left as it is. Where the browser gives a quota, it is checked first, and nothing is written past it (`QuotaExceededError`).
  - `get(digest)` gives the bytes, refused with `DigestMismatch` unless their SHA-256 is the digest; `get(digest, Type)` gives `Type.read` of them, and `get(digest, fn)` gives `fn(bytes)`. A value read from its text, as a `Vocabulary`, is read by `(bytes) => Vocabulary.read(new TextDecoder().decode(bytes))`.
  - `has`, `delete` and `list` work by digest. `persisted()` says whether the browser keeps the origin's storage from eviction; the page asks for that with `navigator.storage.persist()`.
  - Where the browser has Web Locks, each use of a file holds a lock named for it, so a second Worker or tab waits rather than failing.

## A Worker that stays: `startWorker`

`runInWorker` gives each job a fresh Worker. When a module costs much to load, or keeps what it built from one call to the next, `startWorker` starts it once in a Worker that stays, and the page calls its functions until it ends the Worker.

```js
// fold.js: started once, in the Worker; what it holds lives from call to call
export default async function start(input, tools) {
  const { fastwsp, core } = tools;
  const table = core(() => fastwsp.make.data.fromRule("D5", input.seed));
  const fold = new fastwsp.make.data.ObservedFold(table.domain, table.classes);
  return {
    add(times) {
      for (let i = 0; i < times; i++) core(() => fold.addAll(table.points, "aim"));
      return fold.seen;
    },
    digest: () => fold.digest(),
  };
}
```

```js
// the page
import { startWorker } from "@fastwsp/host/worker";

const worker = await startWorker(new URL("./fold.js", import.meta.url), { seed: 20261204 }, {
  core: new URL("/fastwsp/js/web.js", location.href),
});
console.log(worker.names);                                // ["add", "digest"]
const { result, measure } = await worker.call("add", 10); // 5120 points seen, and how the call ran
const again = await worker.call("add", 10);               // 10240: the fold stayed
await worker.end();
```

- `startWorker(job, input, options)` takes `runInWorker`'s options. It runs the module's default export once, `async (input, tools) => object`, in a fresh Worker, and gives `{ names, measure, call, end, ended }`.
  - `names` are the object's functions, its own and its class's methods, sorted. A module whose default export throws, or gives no functions, is refused with an error of its name and message.
  - `measure` says how the Worker started, as `runInWorker`'s does, the default export counting as the job.
- `call(name, args, { transfer, signal })` gives `{ result, measure }`.
  - Calls run one at a time, in the order made; the page sends one only once the one before it is answered. A function that throws rejects its call with an error of its name and message, and the Worker stays.
  - The buffers in `transfer` move into the Worker with `args`, and a result moves out as `runInWorker`'s does.
  - `measure` holds the call's own time (`core`, `store`, `other`, `total`), the memory at its `start` and `end` and what it `grew`, and the samples taken during it. The memory a call grows stays with the Worker, so the next call begins from it.
  - Aborting `signal` withdraws a call not yet sent. A call already running can only be stopped by ending its Worker, so aborting it ends the Worker, and every call still waiting rejects with the same reason.
- `end(reason)` ends the Worker at once. Every call not answered rejects with `reason` (an `AbortError` when left out), as does every later call. Aborting the start's `signal` does the same.
- `ended` settles, and never rejects, when the Worker ends. It gives the reason: `end`'s, a `signal`'s, or the error that ended the Worker by itself.

Python has its twin in `fastwsp-host`: `fastwsp_host.worker.start_worker`, a job in a worker process that stays. So has Rust, in the `fastwsp-host` crate: `fastwsp_host::worker::start_worker`, a job on a worker thread that stays.

## A job without the core

With `core: false`, `runInWorker` and `startWorker` load no core, for a job whose own module already holds what it needs, such as a Rust crate built for the web with fastwsp linked in. `tools.fastwsp` is then `null` and `measure.version` is `null`. The memory measured is the one the job watches: `tools.watchMemory(memory)` takes a `WebAssembly.Memory`, such as a wasm-bindgen module's `memory` export, or a function giving a number of bytes. Samples and measures read the core's memory and every memory watched, added together.

In Node, `runInWorker` and `startWorker` use worker threads, and a started worker thread keeps Node running until it is ended. `openStore` needs a `directory` of the same shape, as Node has no private file system of its own.

The package has no dependencies; `@fastwsp/fastwsp` 0.9 is its peer, and the Worker refuses a core of another minor. Apache-2.0, by Peter Styk (https://styk.tv).
