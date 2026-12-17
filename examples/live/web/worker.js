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

// The text run's corpus, from word lists the page holds: three topics, and words common to all.
const TOPICS = [
  ["sea", ["ships", "harbour", "sailing", "waves", "anchored", "captains", "crews", "tides", "fishing", "boats", "navigation", "storms"]],
  ["rail", ["trains", "stations", "railways", "tracks", "engines", "carriages", "platforms", "signalling", "passengers", "timetables", "freight", "tunnels"]],
  ["air", ["aircraft", "pilots", "runways", "flying", "airports", "landing", "engines", "clouds", "wings", "departures", "altitude", "controllers"]],
];
const COMMON = ["the", "a", "was", "were", "and", "then", "after", "before", "many", "every", "morning", "evening", "slowly",
  "quickly", "new", "old"];

// Document j is on topic j mod 3: four sentences of nine words, each word from its topic three times in ten, from
// another topic twice in ten, and otherwise common, drawn by a fixed generator, so every run writes the same corpus.
function corpus(n) {
  let state = 20261217;
  const next = (k) => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 16) % k;
  };
  return Array.from({ length: n }, (_, j) => {
    const topic = j % TOPICS.length;
    const sentence = () => {
      const words = Array.from({ length: 9 }, () => {
        const r = next(10);
        const list = r < 3 ? TOPICS[topic][1] : r < 5 ? TOPICS[(topic + 1 + next(2)) % 3][1] : COMMON;
        return list[next(list.length)];
      });
      const s = words.join(" ");
      return `${s[0].toUpperCase()}${s.slice(1)}.`;
    };
    return { topic, text: Array.from({ length: 4 }, sentence).join(" ") };
  });
}
const num = (v) => Math.round(v).toLocaleString("en");
const passes = (n) => `${n} pass${n === 1 ? "" : "es"}`;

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

  // Text to vectors, then processing. A corpus of documents on three topics is written here from word lists the page
  // holds, since fastwsp holds no language: the splitter and Porter's rules come from the repository's tests/ as values
  // too. Each document is split into words and each word stemmed; its stems are hashed into `slots` signed slots and
  // held as int8 vectors, which go to OPFS and are read back, and the others are ranked by the cosine of their vectors
  // to document 0's. The stems are also indexed in the corpus's vocabulary, the hashing trick's other path, where no
  // two terms share a place: every document is ranked by BM25 for a query of a few words, the top 10 kept in one call,
  // naive Bayes is counted from the even documents and judged on the odd ones, and the perceptron and the averaged
  // perceptron learn from the even documents, from Bayes's network and from zeros.
  async text({ documents = 600, slots = 256 }) {
    const { lex, vec, net, text } = fw.ground;
    const [splitter, rules] = await Promise.all(["lex-splitter.txt", "lex-porter-1980.txt"].map(async (name) => {
      const response = await fetch(`/texts/${name}`);
      if (!response.ok) throw new Error(`/texts/${name}: ${response.status}; restart examples/live/server.mjs`);
      return response.text();
    })).then(([s, r]) => core(() => [lex.Splitter.read(s), lex.SuffixRules.read(r)]));
    const docs = corpus(documents);
    // One row a step: what it gave, the time inside fastwsp, and the module's memory after it.
    const step = async (name, fn) => {
      const before = spent.core;
      const gave = await fn();
      sample(true);
      postMessage({ type: "row", row: { step: name, gave, ms: spent.core - before, memory: memory() } });
    };
    const top = (scores, k = 10) => scores.map((v, j) => [v, j]).filter(([v]) => v !== null)
      .sort((a, b) => (b[0] > a[0] ? 1 : b[0] < a[0] ? -1 : a[1] - b[1])).slice(0, k).map(([, j]) => j);
    const sameTopic = (js) => js.filter((j) => docs[j].topic === docs[0].topic).length;
    const largest = (xs) => xs.reduce((best, v, i) => (v > xs[best] ? i : best), 0);

    let stems;
    await step("split into words and stem each, by the splitter and Porter's rules", () => {
      stems = core(() => docs.map(({ text: t }) => splitter.words(t).map((w) => rules.stem(w))));
      items += stems.reduce((n, s) => n + s.length, 0);
      return `${num(items)} words, ${num(new Set(stems.flat()).size)} distinct stems`;
    });

    let vectors;
    await step(`hash the stems into ${slots} signed slots, one int8 vector a document`, () => {
      // The hashed counts go in as they come out, a few pairs a document, where fromI64 would take every slot of every
      // document as a 64-bit number into the module at once.
      const rows = core(() => stems.map((s) => lex.hashedCounts(s, slots)));
      vectors = core(() => (vec.Int8Vectors.fromSparse ? vec.Int8Vectors.fromSparse(slots, rows) : dense(rows)));
      return `${num(vectors.length)} vectors of ${num(vectors.dim)}, digest ${vectors.digest().slice(0, 16)}…`;
    });
    // A release from before fromSparse: every slot written out.
    function dense(rows) {
      const values = new BigInt64Array(rows.length * slots);
      rows.forEach((row, d) => { for (const [slot, c] of row) values[d * slots + Number(slot)] = BigInt(c); });
      return vec.Int8Vectors.fromI64(slots, values);
    }

    let again;
    await step("write the vectors to OPFS and read them back", async () => {
      const bytes = core(() => vectors.bytes());
      const handle = await open("vectors.bytes");
      const back = await disk(() => {
        handle.truncate(0);
        handle.write(bytes, { at: 0 });
        handle.flush();
        const buf = new Uint8Array(handle.getSize());
        handle.read(buf, { at: 0 });
        handle.close();
        return buf;
      });
      opfs += bytes.length;
      again = core(() => vec.Int8Vectors.read(back));
      const same = again.digest() === vectors.digest();
      vectors.free();
      if (!same) throw new Error("the vectors read back from OPFS are not the ones written");
      return `${num(bytes.length)} bytes, read back the same`;
    });

    await step("rank the others by the cosine of their vectors to document 0's", () => {
      // One call gives every cosine where the package has cosines; before it, one call a document.
      const cosines = core(() => (again.cosines
        ? again.cosines(0, again, 16).map((c, j) => (j === 0 || c === null ? null : BigInt(c)))
        : docs.map((_, j) => {
          if (j === 0) return null;
          try {
            return BigInt(again.cosine(0, again, j, 16));
          } catch {
            return null; // a vector of zeros has no cosine
          }
        })));
      return `${sameTopic(top(cosines))} of the top 10 on document 0's topic, "${TOPICS[docs[0].topic][0]}"`;
    });

    let terms;
    let vocabulary;
    const QUERY = "Ships in the harbour, sailing on the tides.";
    await step(`rank every document by BM25 for "${QUERY}", over the corpus's vocabulary`, () => {
      vocabulary = core(() => new lex.Vocabulary([...new Set(stems.flat())]));
      terms = core(() => stems.map((s) => s.map((w) => vocabulary.index(w))));
      const query = core(() => [...new Set(splitter.words(QUERY).map((w) => vocabulary.index(rules.stem(w))))])
        .filter((t) => t !== undefined);
      const collection = new fw.measure.rank.Collection();
      core(() => terms.forEach((t) => collection.add(t)));
      // One call ranks every document and keeps the top 10, each document crossing into the module only while it is
      // scored, where the package has rank; before it, one call a document and the sort in JavaScript.
      const ranked = collection.rank !== undefined;
      const best = ranked
        ? core(() => collection.rank(query, terms, "6/5", "3/4", 16, 10)).map(([j]) => j)
        : top(core(() => terms.map((t) => BigInt(collection.bm25(query, t, "6/5", "3/4", 16)))));
      collection.free();
      return `${best.filter((j) => docs[j].topic === 0).length} of the top 10 on "sea"${ranked ? ", ranked in one call" : ""}, for the ${query.length} of its terms in a vocabulary of ${vocabulary.length}`;
    });

    let bayes;
    const counts = (t) => {
      const x = new Array(vocabulary.length).fill(0);
      for (const k of t) x[k] += 1;
      return x;
    };
    const train = terms.flatMap((t, j) => (j % 2 ? [] : [[counts(t), docs[j].topic]]));
    const held = terms.flatMap((t, j) => (j % 2 ? [[counts(t), docs[j].topic]] : []));
    const right = (network) => num(core(() => held.filter(([x, y]) => net.decide(network, x) === y).length));
    await step("count naive Bayes from the even documents, judge it on the odd ones", () => {
      const fold = new fw.make.data.NaiveBayesFold(vocabulary.length, TOPICS.length);
      core(() => terms.forEach((t, j) => { if (j % 2 === 0) fold.add(t, docs[j].topic); }));
      const byScores = core(() => held.filter(([, y], i) => largest(fold.scores(terms[2 * i + 1], 16).map(BigInt)) === y).length);
      bayes = core(() => fold.network(16));
      fold.free();
      return `${num(byScores)} of ${num(held.length)} right by its scores, ${right(bayes)} by decide on its network`;
    });

    // The perceptron, then, where the package has it, the averaged perceptron: the same run, its network the mean of
    // the weights after every document of every pass (Collins 2002, section 2.5), exact.
    const { perceptron, averagedPerceptron } = fw.search.repair;
    const learn = async (from, start) => {
      await step(`the perceptron, five passes over the even documents from ${from}`, () => {
        const learned = core(() => perceptron(start, train, 5));
        const gave = `${num(learned.mistakes.length)} mistakes in ${passes(learned.passes)}${learned.converged ? ", converged" : ""}; ${right(learned.network)} of ${num(held.length)} right`;
        learned.free();
        return gave;
      });
      if (!averagedPerceptron) return;
      await step(`the averaged perceptron, the same five passes from ${from}`, () => {
        const learned = core(() => averagedPerceptron(start, train, 5));
        const gave = `the mean of the weights after each of ${num(train.length * 5)} documents seen; ${right(learned.network)} of ${num(held.length)} right`;
        learned.free();
        return gave;
      });
    };
    await learn("Bayes's network", bayes);
    const zeros = core(() => text.parse(`arch ${vocabulary.length}-${TOPICS.length} linear`));
    await learn("zeros", zeros);
    for (const value of [zeros, bayes, again, vocabulary, splitter, rules]) value.free();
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
