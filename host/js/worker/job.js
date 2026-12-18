// Inside the Worker: the core loaded once, the job imported and run, and its time and the module's memory measured.
// The runner of each platform (runner.js in a browser, runner-node.js in Node) gives the means to load the core and
// read its memory, and a way to post to the page; everything else is here, the same on both.
import { version as hostVersion } from "../version.js";
import { open } from "./store.js";

const now = () => performance.now();

// A result that is a whole buffer of its own is moved out, not copied. A view of part of a buffer is copied, as
// moving it would take the rest of the buffer too.
function movable(value) {
  if (value instanceof ArrayBuffer) return [value];
  if (ArrayBuffer.isView(value) && value.buffer instanceof ArrayBuffer && value.byteOffset === 0
    && value.byteLength === value.buffer.byteLength) return [value.buffer];
  return [];
}

/** What the page is sent when the job, or loading it, throws. */
export function failure(error) {
  return { type: "error", name: String(error?.name ?? "Error"), message: String(error?.message ?? error) };
}

/** Runs `data.job` on `data.input`: `platform.core(url)` gives the core's namespace, `platform.memory(url)` a
 * function giving the module's memory in bytes (or null), `platform.subtle` Web Crypto for the store, and `post`
 * sends to the page. */
export async function work(data, post, platform) {
  const started = now();
  const fastwsp = await platform.core(data.core);
  if (!/^0\.6\./.test(String(fastwsp?.version))) {
    throw new RangeError(`@fastwsp/host ${hostVersion} works with @fastwsp/fastwsp 0.6; this core is ${fastwsp?.version}`);
  }
  const memory = (await platform.memory(data.core)) ?? (() => null);
  const job = (await import(data.job)).default;
  if (typeof job !== "function") {
    throw new TypeError(`${data.job} has no default export to run; a job module exports default async (input, tools) => result`);
  }
  const loadMs = now() - started;
  const atLoad = memory();
  const spent = { core: 0, store: 0 };
  const every = data.every;
  let begun = 0;
  let last = -Infinity;
  let depth = 0;
  const sample = (force) => {
    const t = now() - begun;
    if (!force && t - last < every) return;
    last = t;
    post({ type: "sample", t, memory: memory() });
  };
  const tools = Object.freeze({
    fastwsp,
    /** Calls `fn` and counts its time as the core's; a call inside another counts once. */
    core(fn) {
      const t = now();
      depth += 1;
      try {
        return fn();
      } finally {
        depth -= 1;
        if (depth === 0) {
          spent.core += now() - t;
          sample(false);
        }
      }
    },
    /** A sample of the module's memory now, unless one was taken less than `every` ms ago. */
    sample() {
      sample(false);
    },
    /** Sends `message` to the page's `onMessage`, moving the buffers in `transfer`. */
    send(message, transfer = []) {
      post({ type: "message", message }, transfer);
    },
    /** Opens a store (see openStore), its time counted as the store's. */
    openStore(name, options) {
      return open(name, options, platform.subtle, spent);
    },
  });
  begun = now();
  sample(true);
  const result = await job(data.input, tools);
  const total = now() - begun;
  sample(true);
  const end = memory();
  const measure = {
    version: fastwsp.version,
    ms: { load: loadMs, core: spent.core, store: spent.store, other: Math.max(0, total - spent.core - spent.store), total },
    memory: { load: atLoad, end, grew: atLoad === null || end === null ? null : end - atLoad },
  };
  const done = { type: "done", result, measure };
  const transfer = movable(result);
  try {
    post(done, transfer);
  } catch (error) {
    // A buffer that cannot be moved (a WebAssembly memory's) is copied instead.
    if (transfer.length === 0 || error?.name !== "DataCloneError") throw error;
    post(done, []);
  }
}
