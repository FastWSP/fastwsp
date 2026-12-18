// The page: it never loads the core; runInWorker does, in each run's own Worker.
import { runInWorker, version } from "/host/worker/index.js";

const CORE = new URL("/fastwsp/js/web.js", location.href);
const JOB = new URL("./job.js", import.meta.url);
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

$("run").addEventListener("click", run);
$("spin").addEventListener("click", spin);
$("persist").addEventListener("click", async () => {
  const granted = await navigator.storage.persist();
  say(`kept from eviction: ${granted}`);
});
