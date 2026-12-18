// On the page: one job sent to a fresh Worker, its samples and messages passed on, and the Worker ended when the job
// settles, is aborted or fails, so the module's memory, which never shrinks, goes back. `spawn` gives the platform's
// Worker as { post(message, transfer), listen(onMessage, onFailure), end() }.

export function href(what, base, name) {
  if (typeof what !== "string" && !(what instanceof URL)) throw new TypeError(`${name} is a module's URL, as a string or a URL`);
  return new URL(what, base).href;
}

// The core as the Worker is told it: a URL, undefined (by name), or false (none).
export function coreOf(core, base) {
  if (core === undefined || core === false) return core;
  if (typeof core !== "string" && !(core instanceof URL)) {
    throw new TypeError("core is the core's entry module's URL, as a string or a URL; or false, for none");
  }
  return new URL(core, base).href;
}

export function checked(options) {
  const { core, signal, every = 25, transfer = [], onSample, onMessage } = options ?? {};
  if (!(typeof every === "number" && every >= 0)) {
    throw new RangeError(`every is ${every}; it is a number of milliseconds, 0 or more (Infinity: the first and the last sample only)`);
  }
  if (signal !== undefined && !(signal instanceof AbortSignal)) throw new TypeError("signal is an AbortSignal, or undefined");
  if (!Array.isArray(transfer)) throw new TypeError("transfer is an array of the buffers to move with the input");
  for (const [name, fn] of [["onSample", onSample], ["onMessage", onMessage]]) {
    if (fn !== undefined && typeof fn !== "function") throw new TypeError(`${name} is a function, or undefined`);
  }
  return { core, signal, every, transfer, onSample, onMessage };
}

export async function drive(spawn, base, job, input, options) {
  const { core, signal, every, transfer, onSample, onMessage } = checked(options);
  const message = { type: "run", job: href(job, base, "job"), input, core: coreOf(core, base), every };
  signal?.throwIfAborted();
  const worker = spawn();
  return new Promise((resolve, reject) => {
    const samples = [];
    let settled = false;
    const settle = (fn, value) => {
      if (settled) return;
      settled = true;
      signal?.removeEventListener("abort", aborted);
      worker.end();
      fn(value);
    };
    const aborted = () => settle(reject, signal.reason);
    signal?.addEventListener("abort", aborted, { once: true });
    worker.listen((data) => {
      if (settled) return;
      try {
        if (data.type === "sample") {
          const sample = Object.freeze({ t: data.t, memory: data.memory });
          samples.push(sample);
          onSample?.(sample);
        } else if (data.type === "message") {
          onMessage?.(data.message);
        } else if (data.type === "done") {
          const measure = Object.freeze({ ...data.measure, ms: Object.freeze(data.measure.ms),
            memory: Object.freeze(data.measure.memory), samples: Object.freeze(samples) });
          settle(resolve, Object.freeze({ result: data.result, measure }));
        } else if (data.type === "error") {
          const error = new Error(data.message);
          error.name = data.name;
          settle(reject, error);
        }
      } catch (error) {
        settle(reject, error);
      }
    }, (error) => settle(reject, error));
    try {
      worker.post(message, transfer);
    } catch (error) {
      settle(reject, error);
    }
  });
}
