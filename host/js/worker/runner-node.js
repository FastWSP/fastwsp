// The Worker's own module in Node: runInWorker starts a worker thread on this file and sends it one job. The core is
// the one at the URL given, or @fastwsp/fastwsp as Node resolves it from here; its module's memory is read through
// the glue beside it.
import { webcrypto } from "node:crypto";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { parentPort } from "node:worker_threads";
import { failure, work } from "./job.js";

const platform = {
  core: (url) => (url ? import(url) : import("@fastwsp/fastwsp")),
  async memory(url) {
    const glue = url
      ? new URL("../pkg/fastwsp.js", url).href
      : pathToFileURL(join(dirname(createRequire(import.meta.url).resolve("@fastwsp/fastwsp/package.json")), "pkg/fastwsp.js")).href;
    // The glue's init gives back the instance the entry already made; its memory is the module's own.
    const wasm = await (await import(glue)).default();
    return () => wasm.memory.buffer.byteLength;
  },
  subtle: webcrypto.subtle,
};

// The listener stays, so the thread waits to be ended by the page rather than ending by itself.
let started = false;
parentPort.on("message", async (data) => {
  if (started) return;
  started = true;
  try {
    await work(data, (message, transfer) => parentPort.postMessage(message, transfer), platform);
  } catch (error) {
    parentPort.postMessage(failure(error));
  }
});
