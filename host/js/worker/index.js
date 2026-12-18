// @fastwsp/host/worker in a browser: fastwsp run in a Worker of its own, measured, and its values kept by digest.
//
// The page never loads the core: runInWorker starts a dedicated module Worker, which loads it once, runs a job module
// the page names, and is ended when the job settles, so the module's memory, which never shrinks, is given back.
// startWorker starts one that stays, its module's functions called from the page one at a time until the page ends
// it. Inside, the job holds the core and the means to time it, to send to the page, and to open a store: values kept
// as their bytes in the origin's private file system, each file named by its value's digest and checked on every read.
import { drive } from "./drive.js";
import { start } from "./start.js";
import { open } from "./store.js";

export { version } from "../version.js";
export { DigestMismatch } from "./store.js";

function spawn() {
  const worker = new Worker(new URL("./runner.js", import.meta.url), { type: "module", name: "@fastwsp/host" });
  return {
    post: (message, transfer) => worker.postMessage(message, transfer),
    listen(onMessage, onFailure) {
      worker.onmessage = ({ data }) => onMessage(data);
      worker.onerror = (event) => {
        event.preventDefault?.();
        onFailure(new Error(event.message || "the Worker could not start or load its module"));
      };
      worker.onmessageerror = () => onFailure(new DOMException("a message from the Worker could not be read", "DataCloneError"));
    },
    end: () => worker.terminate(),
  };
}

/** Runs the default export of the module `job`, `async (input, tools) => result`, on `input`, in a fresh Worker that
 * is ended when it settles; gives `{ result, measure }`. See index.d.ts. */
export async function runInWorker(job, input, options) {
  return drive(spawn, globalThis.location?.href, job, input, options);
}

/** Starts the module `job` in a Worker that stays: its default export, `async (input, tools) => object`, gives the
 * functions the page calls with `call(name, args)`, one at a time, until `end()`. See index.d.ts. */
export async function startWorker(job, input, options) {
  return start(spawn, globalThis.location?.href, job, input, options);
}

/** Opens the store `name` (a folder) in the origin's private file system, or in `directory`; in a dedicated Worker,
 * where files have createSyncAccessHandle. A job opens one through its tools, which count its time. */
export async function openStore(name, options) {
  return open(name, options, () => globalThis.crypto?.subtle);
}
