// examples/live/web/worker.js: one run of the live example, in a Worker of its own.
//
// The page starts a fresh Worker for each run and closes it afterwards. A WebAssembly memory grows and never shrinks,
// so closing the Worker is the only way to give its memory back. Every fastwsp call here is synchronous; the Worker
// reports between calls, and only OPFS (the browser's private file system) is awaited. Messages to the page:
//   {type: "ready", version, loadMs, memory}               the package loaded and its module instantiated
//   {type: "sample", t, memory, items, opfs, spent}        while it runs, at most every 25 ms, and after each step
//   {type: "row", row}                                    one row of the run's results
//   {type: "done", t, memory, peak, items, opfs, spent}    the run finished
//   {type: "error", message}
const started = performance.now();
const fw = await import("/fastwsp/js/web.js");
// The glue's init gives back the instance web.js already made; its memory is the module's own.
const wasm = await (await import("/fastwsp/pkg/fastwsp.js")).default();
const memory = () => wasm.memory.buffer.byteLength;
const loadMs = performance.now() - started;

let clock = 0;
let last = -Infinity;
let peak = 0;
let items = 0;
let opfs = 0;
const spent = { core: 0, opfs: 0 };
const now = () => performance.now() - clock;

// Time spent inside fastwsp, and time spent writing to OPFS; the rest of a run is JavaScript.
function core(fn) {
  const t = performance.now();
  try {
    return fn();
  } finally {
    spent.core += performance.now() - t;
  }
}
async function disk(fn) {
  const t = performance.now();
  try {
    return await fn();
  } finally {
    spent.opfs += performance.now() - t;
  }
}

function sample(force = false) {
  peak = Math.max(peak, memory());
  const t = now();
  if (!force && t - last < 25) return;
  last = t;
  postMessage({ type: "sample", t, memory: memory(), items, opfs, spent: { ...spent } });
}

async function open(name) {
  return disk(async () => {
    const root = await navigator.storage.getDirectory();
    const dir = await root.getDirectoryHandle("fastwsp-live", { create: true });
    const file = await dir.getFileHandle(name, { create: true });
    return file.createSyncAccessHandle();
  });
}

const RUNS = {
  // The timing run's workload (LLD §9.5): five networks of widths 16-64-64-16, each with its own kind of weight, over
  // 1,000 points, exact, in floats and scaled to whole weights. Each time is the best pass, in microseconds a point.
  forward({ passes = 3 }) {
    const { Network, forward, scaled } = fw.ground.net;
    const { Rational } = fw.ground.num;
    const WIDTHS = [16, 64, 64, 16];
    const POINTS = 1000;
    const KINDS = [
      ["binary", [-1, 1], [1]],
      ["ternary", [-1, 0, 1], [1]],
      ["sparse-whole", [...Array(12).fill(0), -3, -2, -1, 1, 2, 3], [1]],
      ["dyadic", null, null],
      ["fractions", [-5, -4, -3, -2, -1, 1, 2, 3, 4, 5], [7, 9, 10]],
    ];
    const xs = Array.from({ length: POINTS }, (_, p) =>
      Array.from({ length: WIDTHS[0] }, (_, i) => (7 * p + 3 * i + p * i) % 6));
    const best = (pass) => {
      let b = Infinity;
      for (let k = 0; k < passes; k++) {
        const t = performance.now();
        core(pass);
        b = Math.min(b, ((performance.now() - t) * 1e3) / POINTS);
        items += POINTS;
        sample();
      }
      return b;
    };
    // A sum of every exact output. Each partial sum is a value in the module's memory, which JavaScript's collector
    // does not see, so each one is freed as soon as the next exists.
    const total = (outputs) => {
      let sum = new Rational(0);
      for (const x of xs) {
        for (const v of outputs(x)) {
          const next = sum.add(v);
          sum.free();
          sum = next;
        }
      }
      return sum;
    };
    for (const [kind, nums, dens] of KINDS) {
      const net = core(() => Network.random(WIDTHS, 1, nums, dens));
      const sum = core(() => total((x) => forward(net, x)));
      const exact = best(() => { for (const x of xs) forward(net, x, "exact"); });
      const float = best(() => { for (const x of xs) forward(net, x, "float"); });
      const whole = core(() => scaled(net, Array.from({ length: WIDTHS[0] }, () => [0, 1, 2, 3, 4, 5])));
      const same = core(() => total((x) => whole.forward(x)));
      const fast = best(() => { for (const x of xs) whole.forward(x); });
      postMessage({ type: "row", row: { kind, exact, float, scaled: fast, agrees: same.equals(sum) } });
      for (const value of [sum, same, whole, net]) value.free();
      sample(true);
    }
  },

  // A fold over a stream: the 512 points of table D5, added again and again in batches. As `blocks`, the points are
  // written to OPFS once as two blocks, the inputs and the classes, and each batch reads them back from OPFS and adds
  // them with addBlock; as `lists`, each batch adds the points as arrays with addAll. The fold's state goes to OPFS
  // every `every` batches as its own bytes, and at the end it is read back from OPFS and must be the same fold.
  async stream({ batches = 2000, every = 100, keep = "all", as = "blocks" }) {
    const { ObservedFold } = fw.make.data;
    const { Block } = fw.ground.block;
    const table = core(() => fw.make.data.fromRule("D5", 20261204));
    const points = table.points;
    const fold = new ObservedFold(table.domain, table.classes, keep);
    const handle = await open("fold.bytes");
    let writes = 0;
    // The two blocks' files, written once, and a buffer each to read them back into, reused for every batch.
    const files = [];
    if (as === "blocks") {
      const made = core(() => [Block.fromRationals([points.length, table.domain.length], points.flatMap(([x]) => x)),
        Block.fromI32([points.length], points.map(([, y]) => y))]);
      for (const [k, block] of made.entries()) {
        const bytes = core(() => block.bytes());
        const file = await open(`points-${k}.block`);
        await disk(() => {
          file.truncate(0);
          file.write(bytes, { at: 0 });
          file.flush();
        });
        opfs += bytes.length;
        files.push({ file, buffer: new Uint8Array(bytes.length) });
        block.free();
      }
    }
    const batch = async () => {
      if (as !== "blocks") {
        core(() => fold.addAll(points, "aim"));
        return;
      }
      for (const { file, buffer } of files) await disk(() => file.read(buffer, { at: 0 }));
      const [xs, ys] = files.map(({ buffer }) => core(() => Block.read(buffer)));
      core(() => fold.addBlock(xs, ys, "aim"));
      xs.free();
      ys.free();
    };
    for (let b = 1; b <= batches; b++) {
      await batch();
      items += points.length;
      if (b % every === 0 || b === batches) {
        const bytes = core(() => fold.bytes());
        await disk(() => {
          handle.truncate(0);
          handle.write(bytes, { at: 0 });
          handle.flush();
        });
        opfs += bytes.length;
        writes += 1;
      }
      sample();
    }
    const back = await disk(() => {
      const buf = new Uint8Array(handle.getSize());
      handle.read(buf, { at: 0 });
      handle.close();
      return buf;
    });
    for (const { file } of files) file.close();
    const read = core(() => ObservedFold.read(back));
    const lookup = core(() => fold.result());
    postMessage({
      type: "row",
      row: {
        as, seen: fold.seen, kept: fold.kept, keep: fold.keep, writes, size: back.length,
        rules: lookup.rules.length, digest: fold.digest(), readBack: read.digest() === fold.digest(),
      },
    });
    for (const value of [lookup, read, fold, table]) value.free();
  },

  // One observed table of n distinct inputs, built from one point an input over a 64 x 64 domain. The page runs each
  // size in a fresh Worker, so the module's memory after it is what that one table costs.
  table({ n = 1000 }) {
    const side = 64;
    const values = Array.from({ length: side }, (_, i) => i);
    const domain = [values, values];
    const points = Array.from({ length: Math.min(n, side * side) }, (_, i) => [[i % side, Math.floor(i / side)], i % 3]);
    const before = memory();
    const t = performance.now();
    const observed = core(() => fw.make.data.fromPoints(domain, ["a", "b", "c"], points));
    const ms = performance.now() - t;
    observed.free();
    items += points.length;
    sample(true);
    postMessage({ type: "row", row: { n: points.length, ms, memory: memory(), grew: memory() - before } });
  },
};

onmessage = async ({ data }) => {
  clock = performance.now();
  peak = memory();
  try {
    sample(true);
    await RUNS[data.run](data.options ?? {});
    sample(true);
    postMessage({ type: "done", t: now(), memory: memory(), peak, items, opfs, spent: { ...spent } });
  } catch (e) {
    postMessage({ type: "error", message: String(e?.message ?? e) });
  }
};
postMessage({ type: "ready", version: fw.version, loadMs, memory: memory() });
