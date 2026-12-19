// @fastwsp/host against the @fastwsp/fastwsp of the same commit, both installed from their packed tarballs: a plan run
// at once, in any order of completion, writes the record of the one-by-one run; at most `limit` programmers run at
// once; a programmer that throws or overruns its timeout answers nothing and is named; an aim is closed once its call
// ends; aborting the run ends it with no record.
//
// tools/host.sh packs both packages, unpacks them beside a copy of this file and runs: node --test run.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test } from "node:test";
import { host, make, measure } from "@fastwsp/fastwsp";
import { Aim, run, version } from "@fastwsp/host";

const SEED = 20261204;
const ARCH = "arch 3-6-3-3 relu relu linear";
const NAMES = [["fuel", "load", "dist"], ["wait", "refuel", "deliver"]];
const table = make.data.fromRule("D5", SEED);
const task = host.task.Task.write(table, NAMES, ARCH, 57, 0);
const rule = new measure.stat.SuccessRule("P1", { "size-limit": 57 });
const answers = { right: String(table.reference), zero: ARCH };
const plan = (repeats = 2) => host.protocol.plan(task, rule, rule.digest(), ["right", "zero"], repeats, SEED, 5);
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const oneByOne = (p) => p.calls.map(([, , , arm], i) => p.start(i).submit(answers[arm]));
const verdicts = (outcomes) => outcomes.map((o) => JSON.stringify(o.verdict));

test("the version is the package's", () => {
  const pkg = JSON.parse(readFileSync(createRequire(import.meta.url).resolve("@fastwsp/host/package.json"), "utf8"));
  assert.equal(version, pkg.version);
});

test("a run at once writes the record of one by one, whatever finishes first", async () => {
  const p = plan(4);
  const want = host.protocol.judge(p, oneByOne(p));
  const n = p.calls.length;
  const programmer = async (call, aim, signal) => {
    assert.ok(aim instanceof Aim && signal instanceof AbortSignal && !signal.aborted);
    assert.equal(new TextDecoder().decode(aim.view.slice(0, 5)), "task ");
    assert.equal(aim.calls, 0);
    await wait(2 * (n - call.index)); // the last call finishes first
    return answers[call.arm];
  };
  for (const limit of [undefined, 1, 2, 3]) {
    const got = await run(p, programmer, { limit });
    assert.deepEqual([got.record.bytes(), got.failed], [want.bytes(), []]);
    assert.deepEqual(verdicts(got.outcomes), verdicts(oneByOne(p)));
  }
  const two = plan(2);
  assert.deepEqual(two.calls.map((c) => c.slice(0, 4)), [[0, 0, 5, "zero"], [0, 1, 6, "right"], [1, 0, 7, "right"], [1, 1, 8, "zero"]]);
  // The digest the core's own tests give this plan, in Rust and in Python.
  const got = await run(two, programmer, { limit: 2 });
  assert.equal(got.record.digest(), "b1733cd85fc6932c25dda95bf50c550f58f9506d31011fde0a85be844c1734e8");
  // A programmer that answers at once, without a promise, answers as well.
  assert.equal((await run(two, (call) => answers[call.arm])).record.digest(), got.record.digest());
});

test("at most limit programmers run at once", async () => {
  const p = plan(4);
  for (const limit of [1, 2, 3]) {
    let running = 0;
    let most = 0;
    await run(p, async (call) => {
      most = Math.max(most, ++running);
      await wait(1);
      running -= 1;
      return answers[call.arm];
    }, { limit });
    assert.equal(most, limit);
  }
});

test("a programmer that throws or overruns its timeout answers nothing and is named", async () => {
  const p = plan();
  let stopped = null;
  const programmer = async (call, aim, signal) => {
    if (call.index === 1) throw new RangeError("no model");
    if (call.index === 2) {
      await new Promise((resolve) => signal.addEventListener("abort", resolve, { once: true }));
      stopped = signal.reason.name;
      return answers.right; // too late: its call has ended
    }
    if (call.index === 3) throw new DOMException("its own", "TimeoutError");
    return answers[call.arm];
  };
  const got = await run(p, programmer, { timeout: 50 });
  assert.deepEqual(got.failed, [[1, "RangeError: no model"], [2, "no answer within 50 ms"], [3, "TimeoutError: its own"]]);
  assert.equal(stopped, "TimeoutError");
  const nothing = p.calls.map((_, i) => p.start(i).submit(null));
  assert.deepEqual(verdicts(got.outcomes).slice(1), verdicts(nothing).slice(1));
  assert.deepEqual(verdicts(got.outcomes)[0], verdicts(oneByOne(p))[0]);
});

test("an aim is closed once its call ends", async () => {
  const kept = [];
  await run(plan(), (call, aim) => {
    kept.push(aim);
    return answers[call.arm];
  });
  for (const aim of kept) {
    assert.throws(() => aim.view, /has ended/);
    assert.throws(() => aim.offer(answers.right), /has ended/);
  }
});

test("aborting the run ends it with its reason and no record", async () => {
  const kept = [];
  const stop = new AbortController();
  const running = run(plan(), async (call, aim, signal) => {
    kept.push(aim);
    await new Promise((resolve) => signal.addEventListener("abort", resolve, { once: true }));
  }, { limit: 2, signal: stop.signal });
  await wait(10);
  stop.abort(new Error("stopped"));
  await assert.rejects(running, /stopped/);
  assert.equal(kept.length, 2);
  for (const aim of kept) assert.throws(() => aim.view, /has ended/);
  await assert.rejects(run(plan(), () => null, { signal: stop.signal }), /stopped/);
});

test("a limit, a timeout or a signal that is not one is refused", async () => {
  for (const bad of [{ limit: 0 }, { limit: 1.5 }, { limit: "2" }, { timeout: 0 }, { timeout: -1 }, { timeout: Infinity }]) {
    await assert.rejects(run(plan(), () => null, bad), RangeError);
  }
  await assert.rejects(run(plan(), () => null, { signal: {} }), TypeError);
  await assert.rejects(run(plan(), "not a function"), TypeError);
});
