// On the page: a module started in a Worker that stays, its functions called one at a time, in the order called,
// until the page ends it. `spawn` gives the platform's Worker as { post(message, transfer), listen(onMessage,
// onFailure), end() }, as for drive.js.
//
// The page holds the calls not yet sent and sends one only once the one before it is answered, so a call not yet
// sent can be withdrawn and every call's measure is its own. A synchronous call can only be stopped by ending its
// Worker, so aborting a call that is running ends the Worker, and with it every call still waiting.
import { checked, coreOf, href } from "./drive.js";

const ended = () => new DOMException("the Worker was ended", "AbortError");

export async function start(spawn, base, job, input, options) {
  const { core, signal, every, transfer, onSample, onMessage } = checked(options);
  const message = { type: "start", job: href(job, base, "job"), input, core: coreOf(core, base), every };
  signal?.throwIfAborted();
  const worker = spawn();
  return new Promise((resolve, reject) => {
    let state = "starting";
    let reason;
    let resolveEnded;
    const over = new Promise((r) => {
      resolveEnded = r;
    });
    const startSamples = [];
    const waiting = [];
    let running = null;
    let ids = 0;
    let names = Object.freeze([]);

    // Ends the Worker, once: the start or every call not yet answered rejects with `why`, and `ended` gives it.
    const finish = (why) => {
      if (state === "ended") return;
      const starting = state === "starting";
      state = "ended";
      reason = why;
      signal?.removeEventListener("abort", aborted);
      worker.end();
      if (starting) reject(why);
      for (const call of [running, ...waiting.splice(0)]) if (call) call.settle(call.reject, why);
      running = null;
      resolveEnded(why);
    };
    const aborted = () => finish(signal.reason);
    signal?.addEventListener("abort", aborted, { once: true });

    const send = () => {
      if (state !== "ready" || running !== null || waiting.length === 0) return;
      running = waiting.shift();
      try {
        worker.post({ type: "call", id: running.id, name: running.name, args: running.args }, running.transfer);
      } catch (error) {
        const call = running;
        running = null;
        call.settle(call.reject, error);
        send();
      }
    };

    const call = (name, args, callOptions) => new Promise((resolveCall, rejectCall) => {
      const { transfer: moved = [], signal: stop } = callOptions ?? {};
      if (stop !== undefined && !(stop instanceof AbortSignal)) throw new TypeError("signal is an AbortSignal, or undefined");
      if (!Array.isArray(moved)) throw new TypeError("transfer is an array of the buffers to move with the arguments");
      if (state === "ended") throw reason;
      if (typeof name !== "string" || !names.includes(name)) {
        throw new TypeError(`no function ${JSON.stringify(name)} to call; there are ${names.join(", ")}`);
      }
      stop?.throwIfAborted();
      const entry = {
        id: (ids += 1), name, args, transfer: moved, samples: [], resolve: resolveCall, reject: rejectCall,
        settle(fn, value) {
          stop?.removeEventListener("abort", entry.abort);
          fn(value);
        },
        // Not yet sent: withdrawn. Running: the Worker is ended, as nothing else stops a synchronous call.
        abort() {
          const at = waiting.indexOf(entry);
          if (at >= 0) {
            waiting.splice(at, 1);
            entry.settle(rejectCall, stop.reason);
          } else if (running === entry) {
            finish(stop.reason);
          }
        },
      };
      stop?.addEventListener("abort", entry.abort, { once: true });
      waiting.push(entry);
      send();
    });

    const end = (why = ended()) => {
      finish(why);
      return over;
    };

    worker.listen((data) => {
      if (state === "ended") return;
      try {
        if (data.type === "sample") {
          const sample = Object.freeze({ t: data.t, memory: data.memory });
          if (state === "starting") startSamples.push(sample);
          else running?.samples.push(sample);
          onSample?.(sample);
        } else if (data.type === "message") {
          onMessage?.(data.message);
        } else if (data.type === "started" && state === "starting") {
          names = Object.freeze([...data.names]);
          const measure = Object.freeze({ ...data.measure, ms: Object.freeze(data.measure.ms),
            memory: Object.freeze(data.measure.memory), samples: Object.freeze(startSamples) });
          state = "ready";
          resolve(Object.freeze({ names, measure, call, end, ended: over }));
          send();
        } else if ((data.type === "reply" || data.type === "failed") && running?.id === data.id) {
          const entry = running;
          running = null;
          if (data.type === "reply") {
            const measure = Object.freeze({ ms: Object.freeze(data.measure.ms), memory: Object.freeze(data.measure.memory),
              samples: Object.freeze(entry.samples) });
            entry.settle(entry.resolve, Object.freeze({ result: data.result, measure }));
          } else {
            const error = new Error(data.message);
            error.name = data.name;
            entry.settle(entry.reject, error);
          }
          send();
        } else if (data.type === "error") {
          const error = new Error(data.message);
          error.name = data.name;
          finish(error);
        }
      } catch (error) {
        finish(error);
      }
    }, (error) => finish(error));
    try {
      worker.post(message, transfer);
    } catch (error) {
      finish(error);
    }
  });
}
