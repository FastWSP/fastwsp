// startWorker against the @fastwsp/fastwsp of the same commit, both installed from their packed tarballs, in Node: a
// module started in a worker thread that stays, its functions called one at a time in the order made, what it holds
// kept from call to call, each call measured; errors, a call withdrawn, a running call aborted, the Worker ended or
// ending by itself; and a Worker with no core, measuring the memory its job watches. Every Worker a test starts is
// ended, as a started worker thread keeps Node running.
//
// tools/host.sh packs both packages, unpacks them beside a copy of this folder's .mjs files and runs node --test.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground, version as coreVersion } from "@fastwsp/fastwsp";
import { runInWorker, startWorker } from "@fastwsp/host/worker";

const CALLS = new URL("./calls.mjs", import.meta.url);
const PAGE = 65536;
const module = (source) => `data:text/javascript,${encodeURIComponent(source)}`;
const sum = ({ core, store, other, total }) => Math.abs(core + store + other - total) < 1e-6;

test("a started module keeps what it holds from call to call, and each call is measured", async () => {
  const worker = await startWorker(CALLS);
  const other = await startWorker(CALLS);
  try {
    assert.deepEqual(worker.names, ["add", "bytes", "core", "digest", "echo", "exit", "grow", "length", "order", "send",
      "slow", "spin", "throws", "total", "unsendable"]);
    const { measure } = worker;
    assert.equal(measure.version, coreVersion);
    assert.ok(measure.ms.load > 0 && sum(measure.ms) && measure.memory.load > 0);
    assert.ok(Object.isFrozen(worker) && Object.isFrozen(worker.names) && Object.isFrozen(measure));
    assert.equal((await worker.call("add", 2)).result, 2);
    assert.equal((await worker.call("add", 3)).result, 5);
    assert.equal((await other.call("add", 1)).result, 1); // a Worker of its own
    const { result, measure: call } = await worker.call("digest");
    const block = ground.block.Block.fromI32([3], [1, 2, 3]);
    assert.equal(result, block.digest());
    assert.ok(call.ms.core > 0 && sum(call.ms));
    assert.ok(call.memory.start > 0 && call.memory.grew === call.memory.end - call.memory.start);
    assert.ok(call.samples.length >= 2 && call.samples.at(-1).memory === call.memory.end);
    assert.ok(Object.isFrozen(call) && Object.isFrozen(call.ms) && Object.isFrozen(call.samples));
    assert.equal((await worker.call("total")).result, 5);
  } finally {
    await worker.end();
    await other.end();
  }
});

test("calls run one at a time, in the order made", async () => {
  const worker = await startWorker(CALLS);
  try {
    const results = await Promise.all([
      worker.call("slow", { tag: "a", ms: 40 }),
      worker.call("slow", { tag: "b", ms: 1 }),
      worker.call("slow", { tag: "c", ms: 10 }),
    ]);
    assert.deepEqual(results.map((r) => r.result), ["a", "b", "c"]);
    assert.deepEqual((await worker.call("order")).result, ["a+", "a-", "b+", "b-", "c+", "c-"]);
    assert.ok(results[0].measure.ms.total >= 35 && results[0].measure.ms.other > 0);
  } finally {
    await worker.end();
  }
});

test("a call that throws rejects alone, and the Worker stays", async () => {
  const worker = await startWorker(CALLS);
  try {
    await assert.rejects(worker.call("throws"), { name: "TypeError", message: "the call's own" });
    await assert.rejects(worker.call("unsendable"), { name: "DataCloneError" }); // a result that cannot cross
    await assert.rejects(worker.call("echo", () => 1), { name: "DataCloneError" }); // arguments that cannot cross
    await assert.rejects(worker.call("nope"), { name: "TypeError", message: /no function "nope" to call; there are add, / });
    await assert.rejects(worker.call(5), TypeError);
    await assert.rejects(worker.call("add", 1, { transfer: "x" }), TypeError);
    await assert.rejects(worker.call("add", 1, { signal: {} }), TypeError);
    assert.equal((await worker.call("add", 4)).result, 4);
  } finally {
    await worker.end();
  }
});

test("buffers move in with a call's arguments, and a whole buffer moves out", async () => {
  const worker = await startWorker(CALLS);
  try {
    const { result } = await worker.call("bytes", 16);
    assert.ok(result instanceof Uint8Array);
    assert.deepEqual([...result], new Array(16).fill(7));
    const buffer = new Uint8Array([0, 9, 2]).buffer;
    assert.deepEqual((await worker.call("length", buffer, { transfer: [buffer] })).result, [3, 9]);
    assert.equal(buffer.byteLength, 0); // moved: the page's copy is gone
  } finally {
    await worker.end();
  }
});

test("the memory a call grows stays with the Worker, and the next call begins from it", async () => {
  const worker = await startWorker(CALLS, { pages: 1 });
  try {
    const started = worker.measure.memory;
    assert.equal(started.grew, PAGE); // the job's own memory, watched from its start
    const first = (await worker.call("grow", 2)).measure.memory;
    assert.equal(first.start, started.end);
    assert.equal(first.grew, 2 * PAGE);
    const second = (await worker.call("total")).measure.memory;
    assert.equal(second.start, first.end);
    assert.equal(second.grew, 0);
  } finally {
    await worker.end();
  }
});

test("aborting a call not yet sent withdraws it; aborting a running one ends the Worker", async () => {
  const worker = await startWorker(CALLS);
  const withdrawn = new AbortController();
  const slow = worker.call("slow", { tag: "a", ms: 30 });
  const add = worker.call("add", 1, { signal: withdrawn.signal });
  withdrawn.abort(new Error("not now"));
  await assert.rejects(add, /not now/);
  assert.equal((await slow).result, "a");
  assert.equal((await worker.call("total")).result, 0); // the withdrawn call never ran
  await assert.rejects(worker.call("add", 1, { signal: withdrawn.signal }), /not now/); // already aborted

  const stop = new AbortController();
  const started = Date.now();
  const spin = worker.call("spin", undefined, { signal: stop.signal });
  const after = worker.call("add", 1);
  setTimeout(() => stop.abort(new Error("enough")), 50);
  await assert.rejects(spin, /enough/);
  await assert.rejects(after, /enough/);
  assert.ok(Date.now() - started < 10_000);
  assert.match(String(await worker.ended), /enough/);
  await assert.rejects(worker.call("total"), /enough/);
});

test("end ends the Worker at once: calls not answered reject, as do later ones", async () => {
  const worker = await startWorker(CALLS);
  const slow = worker.call("slow", { tag: "a", ms: 5_000 });
  const add = worker.call("add", 1);
  const ended = worker.end();
  assert.equal(ended, worker.ended);
  await assert.rejects(slow, { name: "AbortError" });
  await assert.rejects(add, { name: "AbortError" });
  assert.equal((await ended).name, "AbortError");
  await assert.rejects(worker.call("total"), { name: "AbortError" });
  assert.equal(await worker.end(new Error("again")), await ended); // the first reason stays

  const reason = new Error("mine");
  const other = await startWorker(CALLS);
  assert.equal(await other.end(reason), reason);
});

test("the start's signal ends the Worker as end does, and one already aborted starts none", async () => {
  const stop = new AbortController();
  const worker = await startWorker(CALLS, undefined, { signal: stop.signal });
  const slow = worker.call("slow", { tag: "a", ms: 5_000 });
  stop.abort(new Error("page closed"));
  await assert.rejects(slow, /page closed/);
  assert.match(String(await worker.ended), /page closed/);
  await assert.rejects(startWorker(CALLS, undefined, { signal: stop.signal }), /page closed/);
});

test("a Worker that ends by itself ends every call with the reason", async () => {
  const worker = await startWorker(CALLS);
  const exit = worker.call("exit", 3);
  const after = worker.call("add", 1);
  await assert.rejects(exit, /exit code 3/);
  await assert.rejects(after, /exit code 3/);
  assert.match(String(await worker.ended), /exit code 3/);
});

test("a module whose start throws, gives no functions or has no default export is refused", async () => {
  await assert.rejects(startWorker(CALLS, { throw: true }), { name: "RangeError", message: "the start's own" });
  await assert.rejects(startWorker(CALLS, { none: true }), { name: "TypeError", message: /gives no functions to call/ });
  await assert.rejects(startWorker(module("export const x = 1;")), { name: "TypeError", message: /no default export/ });
  const minor = coreVersion.split(".").slice(0, 2).join(".");
  await assert.rejects(startWorker(CALLS, undefined, { core: module("export const version = '0.7.0';") }),
    { name: "RangeError", message: new RegExp(`works with @fastwsp/fastwsp ${minor.replace(".", "\\.")}; this core is 0\\.7\\.0`) });
  for (const core of [5, true, {}]) await assert.rejects(startWorker(CALLS, undefined, { core }), TypeError);
  for (const every of [-1, "25"]) await assert.rejects(startWorker(CALLS, undefined, { every }), RangeError);
  await assert.rejects(startWorker(42), TypeError);
});

test("a class's methods are called, and what it holds is its own", async () => {
  const worker = await startWorker(module(`
    class Counter {
      constructor(from) { this.n = from; }
      add(k) { this.n += k; return this.n; }
      get double() { return 2 * this.n; }
    }
    export default (input) => new Counter(input);`), 10);
  try {
    assert.deepEqual(worker.names, ["add"]);
    assert.equal((await worker.call("add", 5)).result, 15);
    assert.equal((await worker.call("add", 1)).result, 16);
  } finally {
    await worker.end();
  }
});

test("messages reach onMessage, and samples onSample, each kept with the call it was taken in", async () => {
  const got = [];
  const samples = [];
  const worker = await startWorker(CALLS, undefined, { every: 0, onMessage: (m) => got.push(m), onSample: (s) => samples.push(s) });
  try {
    const messages = [1, "two", { three: [3] }];
    const { result, measure } = await worker.call("send", messages);
    assert.equal(result, 3);
    assert.deepEqual(got, messages);
    assert.deepEqual([...worker.measure.samples, ...measure.samples], samples);
    for (let i = 1; i < samples.length; i++) assert.ok(samples[i].t >= samples[i - 1].t);
  } finally {
    await worker.end();
  }
});

test("with no core, tools.fastwsp is null and the memory measured is what the job watches", async () => {
  const worker = await startWorker(CALLS, { pages: 2 }, { core: false });
  try {
    assert.equal(worker.measure.version, null);
    assert.deepEqual(worker.measure.memory, { load: null, end: 2 * PAGE, grew: null });
    assert.equal((await worker.call("core")).result, null);
    assert.deepEqual((await worker.call("grow", 1)).measure.memory, { start: 2 * PAGE, end: 3 * PAGE, grew: PAGE });
  } finally {
    await worker.end();
  }
  const job = module(`export default (input, tools) => {
    const memory = new WebAssembly.Memory({ initial: 3 });
    tools.watchMemory(memory);
    tools.watchMemory(memory); // once is enough
    tools.watchMemory(() => 5);
    try { tools.watchMemory(7); } catch (e) { return [tools.fastwsp, e.name]; }
  };`);
  const { result, measure } = await runInWorker(job, undefined, { core: false });
  assert.deepEqual(result, [null, "TypeError"]);
  assert.equal(measure.version, null);
  assert.deepEqual(measure.memory, { load: null, end: 3 * PAGE + 5, grew: null });
  await assert.rejects(runInWorker(job, undefined, { core: 5 }), TypeError);
});
