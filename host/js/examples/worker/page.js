// The page: it never loads the core; runInWorker does, in each run's own Worker, and startWorker in one that stays.
import { runInWorker, startWorker, version } from "/host/worker/index.js";

const CORE = new URL("/fastwsp/js/web.js", location.href);
const JOB = new URL("./job.js", import.meta.url);
const KEPT = new URL("./kept.js", import.meta.url);
const $ = (id) => document.getElementById(id);
const mb = (bytes) => (bytes === null ? "?" : `${(bytes / 2 ** 20).toFixed(2)} MB`);
const ms = (t) => `${t.toFixed(1)} ms`;
// Every outcome, for whoever drives the page.
globalThis.outcomes = [];

$("version").textContent = version;
const say = (line) => {
  $("out").textContent += `${line}\n`;
};

async function run() {
  const batches = Number($("batches").value);
  let messages = 0;
  try {
    const { result, measure } = await runInWorker(JOB, { batches }, { core: CORE, onMessage: () => { messages += 1; } });
    const { ms: t, memory } = measure;
    say(`run of ${batches} batches on fastwsp ${measure.version}: ${messages} messages, ${measure.samples.length} samples`);
    say(`  time: load ${ms(t.load)}, core ${ms(t.core)}, store ${ms(t.store)}, other ${ms(t.other)}, total ${ms(t.total)}`);
    say(`  module memory: ${mb(memory.load)} at load, ${mb(memory.end)} at the end`);
    say(`  blocks ${result.blocks.map((d) => d.slice(0, 12)).join(", ")}; fold ${result.fold.slice(0, 12)}, read back the same: ${result.same}`);
    say(`  stored: ${result.listed.length} values; kept from eviction: ${result.persisted}`);
    globalThis.outcomes.push({ batches, messages, result, measure });
  } catch (error) {
    say(`run failed: ${error.name}: ${error.message}`);
    globalThis.outcomes.push({ error: `${error.name}: ${error.message}` });
  }
}

async function spin() {
  const stop = new AbortController();
  const started = performance.now();
  setTimeout(() => stop.abort(new DOMException("stopped by the page", "AbortError")), 300);
  try {
    await runInWorker(JOB, { spin: true }, { core: CORE, signal: stop.signal });
    say("the job that never ends ended");
  } catch (error) {
    const after = performance.now() - started;
    say(`the job that never ends: ${error.name}: ${error.message}, after ${ms(after)}`);
    globalThis.outcomes.push({ aborted: `${error.name}: ${error.message}`, after });
  }
}

// The Worker that stays: started once, called again and again, ended by the page.
let kept = null;
const times = (t) => `core ${ms(t.core)}, store ${ms(t.store)}, other ${ms(t.other)}, total ${ms(t.total)}`;

async function begin() {
  if (kept !== null) {
    say("a Worker that stays is already started");
    return;
  }
  try {
    const worker = await startWorker(KEPT, undefined, { core: CORE });
    kept = worker;
    const { ms: t, memory } = worker.measure;
    say(`started a Worker that stays, on fastwsp ${worker.measure.version}; it answers ${worker.names.join(", ")}`);
    say(`  load ${ms(t.load)}, start ${ms(t.total)}; module memory ${mb(memory.load)} at load, ${mb(memory.end)} once started`);
    globalThis.outcomes.push({ started: worker.names, measure: worker.measure });
    worker.ended.then((why) => {
      say(`the Worker that stays ended: ${why?.name}: ${why?.message}`);
      globalThis.outcomes.push({ ended: `${why?.name}: ${why?.message}` });
      if (kept === worker) kept = null;
    });
  } catch (error) {
    say(`start failed: ${error.name}: ${error.message}`);
    globalThis.outcomes.push({ error: `${error.name}: ${error.message}` });
  }
}

async function call(name, args, options) {
  if (kept === null) {
    say("start a Worker that stays first");
    return null;
  }
  try {
    const answer = await kept.call(name, args, options);
    globalThis.outcomes.push({ call: name, args, ...answer });
    return answer;
  } catch (error) {
    say(`${name} failed: ${error.name}: ${error.message}`);
    globalThis.outcomes.push({ call: name, error: `${error.name}: ${error.message}` });
    return null;
  }
}

async function add() {
  const n = Number($("batches").value);
  const answer = await call("add", n);
  if (answer === null) return;
  const { result, measure } = answer;
  say(`add ${n} batches: ${result.batches} in all, ${result.seen} points seen; ${times(measure.ms)}`);
  say(`  module memory ${mb(measure.memory.start)} at the call's start, ${mb(measure.memory.end)} at its end`);
}

async function keep() {
  const answer = await call("keep");
  if (answer === null) return;
  const { result, measure } = answer;
  say(`stored the fold of ${result.batches} batches as ${result.digest.slice(0, 12)}, read back the same: ${result.same}; ${times(measure.ms)}`);
}

async function spinKept() {
  const stop = new AbortController();
  setTimeout(() => stop.abort(new DOMException("a call stopped by the page", "AbortError")), 300);
  await call("spin", undefined, { signal: stop.signal });
}

$("run").addEventListener("click", run);
$("start").addEventListener("click", begin);
$("add").addEventListener("click", add);
$("keep").addEventListener("click", keep);
$("spin-kept").addEventListener("click", spinKept);
$("end").addEventListener("click", () => kept?.end());
$("spin").addEventListener("click", spin);
$("persist").addEventListener("click", async () => {
  const granted = await navigator.storage.persist();
  say(`kept from eviction: ${granted}`);
});
