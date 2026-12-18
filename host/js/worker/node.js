// @fastwsp/host/worker in Node: the same runInWorker, on a worker thread, and the same store over any directory
// handle of the private file system's shape (Node has no private file system of its own).
import { webcrypto } from "node:crypto";
import { pathToFileURL } from "node:url";
import { Worker } from "node:worker_threads";
import { drive } from "./drive.js";
import { open } from "./store.js";

export { version } from "../version.js";
export { DigestMismatch } from "./store.js";

function spawn() {
  const worker = new Worker(new URL("./runner-node.js", import.meta.url), { name: "@fastwsp/host" });
  return {
    post: (message, transfer) => worker.postMessage(message, transfer),
    listen(onMessage, onFailure) {
      worker.on("message", onMessage);
      worker.on("error", onFailure);
      worker.on("messageerror", () => onFailure(new DOMException("a message from the Worker could not be read", "DataCloneError")));
      worker.on("exit", (code) => onFailure(new Error(`the Worker ended (exit code ${code}) before its job did`)));
    },
    end: () => void worker.terminate(),
  };
}

/** Runs the default export of the module `job` on `input` in a fresh worker thread; see index.d.ts. A relative `job`
 * is read from the working directory. */
export async function runInWorker(job, input, options) {
  return drive(spawn, pathToFileURL(`${process.cwd()}/`).href, job, input, options);
}

/** Opens the store `name`, a folder of `directory`, a directory handle of the private file system's shape. */
export async function openStore(name, options) {
  return open(name, options, webcrypto.subtle);
}
