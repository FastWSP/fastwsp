// @fastwsp/host: fastwsp's protocol runs, driven from outside and asynchronously.
//
// fastwsp's core never waits on anyone: a protocol run is `plan`, one session for each call, then `judge`, all
// synchronous and call-free. This package is the part that waits. `run` starts the session of every call of a plan,
// awaits each call's programmer (a model, a person, a search: any async function) for its answer, submits it, and
// judges the plan, with at most `limit` calls at once. The outcomes reach `judge` in the plan's order, so the record
// is the one a one-by-one run writes, whatever finished first.
import { host } from "@fastwsp/fastwsp";

export { version } from "./version.js";

const end = Symbol("end");

/** What a programmer holds of its call's session: the view and its digest, offers and their scores, and the calls
 * spent and left. Not `submit`: the host submits the answer the programmer returns. Once the call has ended, every
 * use throws, so a programmer that outlived its timeout spends nothing. */
export class Aim {
  #session;
  #index;

  constructor(session, index) {
    this.#session = session;
    this.#index = index;
  }

  #open() {
    if (this.#session === null) throw new Error(`call ${this.#index} has ended`);
    return this.#session;
  }

  get view() {
    return this.#open().view;
  }

  get digest() {
    return this.#open().digest;
  }

  offer(candidate) {
    return this.#open().offer(candidate);
  }

  score(ticket) {
    return this.#open().score(ticket);
  }

  get calls() {
    return this.#open().calls;
  }

  get remaining() {
    return this.#open().remaining;
  }

  [end]() {
    const session = this.#session;
    this.#session = null;
    return session;
  }
}

function checked(limit, timeout, signal) {
  if (limit !== undefined && !(Number.isInteger(limit) && limit >= 1)) {
    throw new RangeError(`limit is ${limit}; it is a whole number of at least 1, or undefined`);
  }
  if (timeout !== undefined && !(typeof timeout === "number" && Number.isFinite(timeout) && timeout > 0)) {
    throw new RangeError(`timeout is ${timeout}; it is a positive number of milliseconds, or undefined`);
  }
  if (signal !== undefined && !(signal instanceof AbortSignal)) {
    throw new TypeError("signal is an AbortSignal, or undefined");
  }
}

// The programmer's answer, or a rejection when its call's signal aborts first: on its timeout or on the run's abort.
function answered(promise, signal) {
  return new Promise((resolve, reject) => {
    const aborted = () => reject(signal.reason);
    if (signal.aborted) return aborted();
    signal.addEventListener("abort", aborted, { once: true });
    promise.then(
      (value) => {
        signal.removeEventListener("abort", aborted);
        resolve(value);
      },
      (error) => {
        signal.removeEventListener("abort", aborted);
        reject(error);
      },
    );
  });
}

/** Every call of `plan` (a `host.protocol.Plan` of @fastwsp/fastwsp): its session started as the call starts,
 * `await programmer(call, aim, signal)` for its answer, the answer submitted; at most `limit` calls at once
 * (undefined: every call at once); each programmer given at most `timeout` milliseconds (undefined: no limit). The
 * `signal` a programmer receives aborts when its timeout passes or the run is aborted, so it can stop what it waits
 * on. A programmer that throws, or overruns its timeout, answers nothing (null) and is named in `failed`. The run's
 * own `signal`, when it aborts, ends the run with its reason and no record. Then the plan is judged on the outcomes
 * in its own order. */
export async function run(plan, programmer, { limit, timeout, signal } = {}) {
  checked(limit, timeout, signal);
  if (typeof programmer !== "function") throw new TypeError("programmer is a function (call, aim, signal) => answer");
  signal?.throwIfAborted();
  const calls = plan.calls.map(([repeat, slot, position, arm, view, member], index) =>
    Object.freeze({ index, repeat, slot, position, arm, view, member: member ?? null }));
  const outcomes = new Array(calls.length);
  const failed = [];
  let next = 0;

  const one = async (call) => {
    const aim = new Aim(plan.start(call.index), call.index);
    const own = new AbortController();
    const overran = new DOMException(`no answer within ${timeout} ms`, "TimeoutError");
    const timer = timeout === undefined ? undefined : setTimeout(() => own.abort(overran), timeout);
    const onAbort = () => own.abort(signal.reason);
    signal?.addEventListener("abort", onAbort, { once: true });
    try {
      let answer = null;
      try {
        answer = await answered(Promise.resolve().then(() => programmer(call, aim, own.signal)), own.signal);
      } catch (error) {
        if (signal?.aborted) throw signal.reason;
        failed.push([call.index, error === overran ? overran.message : `${error?.name ?? "Error"}: ${error?.message ?? error}`]);
      }
      outcomes[call.index] = aim[end]().submit(answer);
    } finally {
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      aim[end]();
    }
  };

  const worker = async () => {
    while (next < calls.length) {
      signal?.throwIfAborted();
      await one(calls[next++]);
    }
  };
  await Promise.all(Array.from({ length: Math.min(limit ?? calls.length, calls.length) }, worker));
  failed.sort((a, b) => a[0] - b[0]);
  return Object.freeze({ record: host.protocol.judge(plan, outcomes), outcomes, failed });
}
