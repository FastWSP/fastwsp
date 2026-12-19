// Inside the Worker: the core loaded once, the job imported and run, and its time and the module's memory measured.
// The runner of each platform (runner.js in a browser, runner-node.js in Node) gives the means to load the core and
// read its memory, and a way to post to the page; everything else is here, the same on both.
//
// The first message says what the Worker is for. `run` (runInWorker): one job, one result, and the page ends the
// Worker. `start` (startWorker): the module's default export gives an object of functions, and the Worker stays,
// answering calls to them one at a time until the page ends it.
import { coreMinor, version as hostVersion } from "../version.js";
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

// Posts a message holding `result`, moving it when it is a whole buffer; one that cannot be moved (a WebAssembly
// memory's) is copied instead.
function posted(post, message, result) {
  const transfer = movable(result);
  try {
    post(message, transfer);
  } catch (error) {
    if (transfer.length === 0 || error?.name !== "DataCloneError") throw error;
    post(message, []);
  }
}

/** What the page is sent when the job, or loading it, throws. */
export function failure(error) {
  return { type: "error", name: String(error?.name ?? "Error"), message: String(error?.message ?? error) };
}

// The names an object answers to: its own functions and its classes' methods, never Object's own.
function callable(object) {
  const names = new Set();
  for (let o = object; o !== null && o !== Object.prototype; o = Object.getPrototypeOf(o)) {
    for (const name of Object.getOwnPropertyNames(o)) {
      if (name !== "constructor" && typeof Object.getOwnPropertyDescriptor(o, name).value === "function") names.add(name);
    }
  }
  return [...names].sort();
}

// Loads the core (none when `data.core` is false) and the job's module, and makes the job's tools, its clock, its
// sampling and its spans, each of which measures the time and memory from where it begins.
async function prepare(data, post, platform) {
  const started = now();
  let fastwsp = null;
  let coreMemory = null;
  if (data.core !== false) {
    fastwsp = await platform.core(data.core);
    if (!String(fastwsp?.version).startsWith(`${coreMinor}.`)) {
      throw new RangeError(`@fastwsp/host ${hostVersion} works with @fastwsp/fastwsp ${coreMinor}; this core is ${fastwsp?.version}`);
    }
    coreMemory = await platform.memory(data.core);
  }
  const job = (await import(data.job)).default;
  if (typeof job !== "function") {
    throw new TypeError(`${data.job} has no default export to run; a job module exports default async (input, tools) => result`);
  }
  const loadMs = now() - started;
  // The memory measured is the core's module's and every memory the job watches, added together; null when there
  // is none to read.
  const watched = new Set();
  const memory = () => {
    let bytes = coreMemory ? coreMemory() : null;
    for (const source of watched) bytes = (bytes ?? 0) + Number(typeof source === "function" ? source() : source.buffer.byteLength);
    return bytes;
  };
  const spent = { core: 0, store: 0 };
  const every = data.every;
  let begun = null;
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
    /** Adds a memory to what samples and measures read: a WebAssembly.Memory, or a function giving bytes. */
    watchMemory(source) {
      if (typeof source !== "function" && !(source instanceof WebAssembly.Memory)) {
        throw new TypeError("watchMemory takes a WebAssembly.Memory, or a function giving a number of bytes");
      }
      watched.add(source);
    },
  });
  // A span: the time and memory from here to when the function it gives is called. The first span starts the
  // clock the samples are timed by.
  const span = () => {
    begun ??= now();
    const t = now();
    const core = spent.core;
    const store = spent.store;
    const start = memory();
    sample(true);
    return () => {
      sample(true);
      const total = now() - t;
      const inCore = spent.core - core;
      const inStore = spent.store - store;
      const end = memory();
      return {
        ms: { core: inCore, store: inStore, other: Math.max(0, total - inCore - inStore), total },
        memory: { start, end, grew: start === null || end === null ? null : end - start },
      };
    };
  };
  // A measure of the job's start, as runInWorker gives it: its version, the load, and the memory from load.
  const whole = ({ ms, memory: m }) => ({
    version: fastwsp?.version ?? null,
    ms: { load: loadMs, ...ms },
    memory: { load: m.start, end: m.end, grew: m.grew },
  });
  return { job, tools, span, whole };
}

/** Runs `data.job` on `data.input`: `platform.core(url)` gives the core's namespace, `platform.memory(url)` a
 * function giving the module's memory in bytes (or null), `platform.subtle` Web Crypto for the store, and `post`
 * sends to the page. */
export async function work(data, post, platform) {
  const { job, tools, span, whole } = await prepare(data, post, platform);
  const stop = span();
  const result = await job(data.input, tools);
  posted(post, { type: "done", result, measure: whole(stop()) }, result);
}

/** Starts `data.job`: its default export, run on `data.input`, gives the object whose functions the page calls. The
 * page's later messages reach `listen`'s function: each `{ type: "call", id, name, args }` is answered in turn with
 * `{ type: "reply", id, result, measure }`, or `{ type: "failed", id, name, message }` when the function throws. */
export async function serve(data, post, platform, listen) {
  const { job, tools, span, whole } = await prepare(data, post, platform);
  const stop = span();
  const object = await job(data.input, tools);
  const names = typeof object === "object" && object !== null ? callable(object) : [];
  if (names.length === 0) {
    throw new TypeError(`${data.job}'s default export gives no functions to call; for startWorker it gives an object of them`);
  }
  post({ type: "started", names, measure: whole(stop()) });
  const answer = async ({ id, name, args }) => {
    try {
      if (!names.includes(name)) throw new TypeError(`no function ${JSON.stringify(name)} to call; there are ${names.join(", ")}`);
      const end = span();
      const result = await object[name](args, tools);
      posted(post, { type: "reply", id, result, measure: end() }, result);
    } catch (error) {
      post({ ...failure(error), type: "failed", id });
    }
  };
  // The page sends a call only once the one before it is answered; the chain keeps them in turn regardless.
  let chain = Promise.resolve();
  listen((message) => {
    if (message?.type === "call") chain = chain.then(() => answer(message));
  });
}

/** The Worker's handler of the page's messages: the first one starts a run or a started module, later ones are its
 * calls, held until the module has started. */
export function runner(post, platform) {
  let next = null;
  return (data) => {
    if (next !== null) {
      next(data);
      return;
    }
    const held = [];
    next = (message) => held.push(message);
    const listen = (fn) => {
      next = fn;
      for (const message of held.splice(0)) fn(message);
    };
    const task = data?.type === "start" ? serve(data, post, platform, listen) : work(data, post, platform);
    task.catch((error) => post(failure(error)));
  };
}
