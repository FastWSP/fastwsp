// @fastwsp/host/worker against the @fastwsp/fastwsp of the same commit, both installed from their packed tarballs, in
// Node: a job runs in a worker thread of its own, gives its result and how it ran, and its Worker is ended, so each run
// starts from the module's memory at load; samples, messages, errors, aborts and bad options; and the store, over a
// directory in memory of the browser's private file system's shape. The browser's own Worker and files are run by
// hand from examples/worker.
//
// tools/host.sh packs both packages, unpacks them beside a copy of this folder's .mjs files and runs node --test.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { ground, make, measure as m, version as coreVersion } from "@fastwsp/fastwsp";
import { DigestMismatch, openStore, runInWorker, version } from "@fastwsp/host/worker";
import { MemoryDirectory } from "./directory.mjs";

const JOB = new URL("./job.mjs", import.meta.url);
const { Block } = ground.block;
const classesBlock = () => Block.fromI32([512], make.data.fromRule("D5", 20261204).points.map(([, y]) => y));

test("the version is the package's", () => {
  const pkg = JSON.parse(readFileSync(createRequire(import.meta.url).resolve("@fastwsp/host/package.json"), "utf8"));
  assert.equal(version, pkg.version);
});

test("a job runs in a Worker of its own and gives its result and how it ran", async () => {
  const block = classesBlock();
  const { result, measure } = await runInWorker(JOB, { case: "block" });
  assert.deepEqual(result, { digest: block.digest(), length: block.bytes().length });
  assert.equal(measure.version, coreVersion);
  const { ms, memory, samples } = measure;
  assert.ok(ms.load > 0 && ms.core > 0 && ms.total >= ms.core);
  assert.equal(ms.store, 0);
  assert.ok(Math.abs(ms.core + ms.store + ms.other - ms.total) < 1e-6);
  assert.ok(memory.load > 0 && memory.end >= memory.load);
  assert.equal(memory.grew, memory.end - memory.load);
  assert.equal(samples.at(-1).memory, memory.end);
  assert.ok(Object.isFrozen(measure) && Object.isFrozen(measure.ms) && Object.isFrozen(samples));
  // A relative job is read from the working directory.
  assert.equal((await runInWorker(relative(process.cwd(), fileURLToPath(JOB)), { case: "nested" })).result, 3);
});

test("a result that is a whole buffer moves out, and the input's buffers move in", async () => {
  const block = classesBlock();
  const { result } = await runInWorker(JOB, { case: "block", bytes: true });
  assert.ok(result instanceof Uint8Array);
  assert.equal(m.ledger.sha256(result), block.digest());
  const buffer = new Uint8Array([0, 1, 2, 9]).buffer;
  assert.deepEqual((await runInWorker(JOB, { case: "input", buffer }, { transfer: [buffer] })).result, [4, 9]);
  assert.equal(buffer.byteLength, 0); // moved: the page's copy is gone
});

test("each run starts from the module's memory at load, whatever the run before it grew", async () => {
  const grown = (await runInWorker(JOB, { case: "grow", n: 1 << 20 })).measure.memory;
  assert.ok(grown.grew >= 4 << 20, `grew ${grown.grew}`);
  const after = (await runInWorker(JOB, { case: "nothing" })).measure.memory;
  assert.equal(after.load, grown.load);
  assert.equal(after.grew, 0);
});

test("samples come at most every `every` ms, with the first and the last", async () => {
  const seen = [];
  const { measure } = await runInWorker(JOB, { case: "samples", n: 5 }, { every: 0, onSample: (s) => seen.push(s) });
  assert.equal(measure.samples.length, 7);
  assert.deepEqual(seen, [...measure.samples]);
  for (let i = 1; i < seen.length; i++) assert.ok(seen[i].t >= seen[i - 1].t);
  assert.equal(seen[0].memory, measure.memory.load);
  const sparse = await runInWorker(JOB, { case: "samples", n: 5 }, { every: Infinity });
  assert.equal(sparse.measure.samples.length, 2);
});

test("a job's messages reach onMessage in order, before its result", async () => {
  const messages = [1, "two", { three: [3] }];
  const got = [];
  const { result } = await runInWorker(JOB, { case: "send", messages }, { onMessage: (m) => got.push(m) });
  assert.equal(result, 3);
  assert.deepEqual(got, messages);
});

test("a job that throws rejects with its error's name and message", async () => {
  await assert.rejects(runInWorker(JOB, { case: "throw" }), { name: "RangeError", message: "the job's own" });
  let want;
  try {
    Block.read(new Uint8Array([1, 2, 3]));
  } catch (error) {
    want = error;
  }
  assert.ok(want);
  await assert.rejects(runInWorker(JOB, { case: "throw-core" }), { name: want.name, message: want.message });
  await assert.rejects(runInWorker("data:text/javascript,export const x = 1;"), { name: "TypeError", message: /no default export/ });
  await assert.rejects(runInWorker(new URL("./there-is-no-such-job.mjs", import.meta.url)), /no-such-job|Cannot find/);
});

test("a core of another minor is refused", async () => {
  const minor = coreVersion.split(".").slice(0, 2).join(".");
  await assert.rejects(runInWorker(JOB, { case: "nothing" }, { core: "data:text/javascript,export const version = '0.7.0';" }),
    { name: "RangeError", message: new RegExp(`works with @fastwsp/fastwsp ${minor.replace(".", "\\.")}; this core is 0\\.7\\.0`) });
});

test("aborting ends the Worker at once, even inside a synchronous loop", async () => {
  const stop = new AbortController();
  const started = Date.now();
  let samples = 0;
  // The second sample comes from inside the loop, at least 25 ms after the first.
  const onSample = () => {
    samples += 1;
    if (samples === 2) stop.abort(new Error("enough"));
  };
  await assert.rejects(runInWorker(JOB, { case: "spin" }, { onSample, signal: stop.signal }), /enough/);
  assert.equal(samples, 2);
  assert.ok(Date.now() - started < 10_000);
  await assert.rejects(runInWorker(JOB, { case: "nothing" }, { signal: stop.signal }), /enough/);
});

test("options that are not ones are refused", async () => {
  for (const every of [-1, "25", NaN]) await assert.rejects(runInWorker(JOB, {}, { every }), RangeError);
  for (const bad of [{ signal: {} }, { transfer: "x" }, { onSample: 1 }, { onMessage: "f" }]) {
    await assert.rejects(runInWorker(JOB, {}, bad), TypeError);
  }
  await assert.rejects(runInWorker(42), TypeError);
});

test("a job's store time is counted as the store's", async () => {
  const block = classesBlock();
  const { result, measure } = await runInWorker(JOB, { case: "store" });
  assert.deepEqual(result, { digest: block.digest(), same: true, listed: [block.digest()] });
  assert.ok(measure.ms.store > 0);
});

test("a value is stored by its digest and read back checked", async () => {
  const dir = new MemoryDirectory();
  const store = await openStore("values", { directory: dir });
  assert.equal(store.name, "values");
  const block = classesBlock();
  const digest = await store.put(block);
  assert.equal(digest, block.digest());
  assert.equal(dir.log.writes, 1);
  assert.equal(await store.put(block), digest);
  assert.equal(dir.log.writes, 1); // there already: nothing written
  assert.ok(await store.has(digest));
  assert.deepEqual(await store.list(), [digest]);
  assert.deepEqual(await store.get(digest), block.bytes());
  assert.equal((await store.get(digest, Block)).digest(), digest);
  assert.equal((await store.get(digest, (bytes) => Block.read(bytes))).digest(), digest);
  // A value read from its text is read by a function of the bytes.
  const { Vocabulary } = ground.lex;
  const words = new Vocabulary(["harbour", "rail", "wings"]);
  const named = await store.put(words);
  const back = await store.get(named, (bytes) => Vocabulary.read(new TextDecoder().decode(bytes)));
  assert.equal(back.digest(), words.digest());
  assert.deepEqual(await store.list(), [digest, named].sort());
  assert.equal(await store.delete(digest), true);
  assert.equal(await store.delete(digest), false);
  assert.equal(await store.has(digest), false);
  await assert.rejects(store.get(digest), { name: "NotFoundError" });
});

test("a file cut short is written again, and bytes that are not the digest's are refused", async () => {
  const dir = new MemoryDirectory();
  const store = await openStore("values", { directory: dir });
  const block = classesBlock();
  const digest = await store.put(block);
  const file = await (await dir.getDirectoryHandle("values")).getFileHandle(digest);
  file.bytes = file.bytes.slice(0, 10);
  await assert.rejects(store.get(digest, Block), (error) => error instanceof DigestMismatch && error.digest === digest
    && error.got === m.ledger.sha256(file.bytes));
  await store.put(block);
  assert.equal(dir.log.writes, 2);
  assert.equal((await store.get(digest, Block)).digest(), digest);
  file.bytes[40] ^= 1; // the same length, another byte
  await store.put(block);
  assert.equal(dir.log.writes, 2);
  await assert.rejects(store.get(digest), DigestMismatch);
});

test("the quota is checked before a write, and a lock is held for each file, where the browser has them", async () => {
  const original = Object.getOwnPropertyDescriptor(globalThis, "navigator");
  const locks = [];
  let quota = 0;
  const browser = {
    locks: { request: async (name, fn) => { locks.push(name); return fn(); } },
    storage: { estimate: async () => ({ usage: 100, quota }), persisted: async () => true },
  };
  Object.defineProperty(globalThis, "navigator", { value: browser, configurable: true, writable: true });
  try {
    const dir = new MemoryDirectory();
    const store = await openStore("values", { directory: dir });
    const block = classesBlock();
    const size = block.bytes().length;
    quota = 100 + size - 1;
    await assert.rejects(store.put(block), { name: "QuotaExceededError" });
    assert.equal(dir.log.writes, 0);
    assert.equal(await store.has(block.digest()), false);
    quota = 100 + size;
    const digest = await store.put(block);
    await store.get(digest);
    assert.deepEqual(locks, Array(3).fill(`@fastwsp/host store values/${digest}`));
    assert.equal(await store.persisted(), true);
  } finally {
    if (original) Object.defineProperty(globalThis, "navigator", original);
    else delete globalThis.navigator;
  }
  const store = await openStore("values", { directory: new MemoryDirectory() });
  assert.equal(await store.persisted(), null);
});

test("a digest, a name, a directory or a value that is not one is refused", async () => {
  const directory = new MemoryDirectory();
  const store = await openStore(undefined, { directory });
  assert.equal(store.name, "fastwsp");
  for (const bad of ["abc", "A".repeat(64), 42]) await assert.rejects(store.get(bad), RangeError);
  await assert.rejects(store.put({}), TypeError);
  await assert.rejects(store.put({ bytes: () => [1], digest: () => "0".repeat(64) }), TypeError);
  await assert.rejects(store.get("0".repeat(64), 5), TypeError);
  for (const name of ["", "a/b", "..", 7]) await assert.rejects(openStore(name, { directory }), TypeError);
  await assert.rejects(openStore("x", { directory: {} }), TypeError);
  await assert.rejects(openStore("x"), /no origin private file system/);
});
