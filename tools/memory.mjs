// tools/memory.mjs: the memory run in JavaScript, against the npm package @fastwsp/fastwsp (LLD §9.6).
//
//   node memory.mjs
//
// The cases are the ones lib/rust/tests/memory.rs and tools/memory.py run, and so is the line a case:
// `memory js <version> <case> peak <bytes>`, the growth of the WebAssembly module's memory over the case. Each case
// runs in a fresh Worker, so each starts from the module's memory at load, and that memory, which never shrinks, is
// given back when the Worker ends. `load` is the module's memory at load itself. Inputs are made before the case
// begins, in JavaScript's own heap; what the case takes includes them as they cross into the module. A package that
// does not have what a case uses, as a release from before blocks, gives no line for it. tools/npm.sh
// runs it beside the package it has installed, so that it imports the package by its name.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";

const CASES = ["load", "forward", "stream", "stream-block", "result", "table-250", "table-1000", "tiling", "bm25", "rank",
  "bayes", "lex", "vectors", "vectors-int16", "two-way", "permutation", "learning", "averaged", "rows", "pagerank", "bits", "gain",
  "ranking", "mcnemar", "punkt", "likelihood", "punkt-token", "align", "span", "strict", "collection-bytes", "scan-names", "scan-matcher", "pick", "tally-pairs", "tally-heavy", "wide-64", "wide-4096", "token", "claims", "horn", "score-confusion", "components", "sample", "fact-store", "fact-merge", "match", "bayes-prefix",
  "pattern-growth", "pattern-shared",
  "claim-record", "in-force", "exposure",
  "many-coders", "block-test",
  "tally-association", "meeting", "seed-choice", "pairing", "cheapest", "concept", "align-runs", "strong",
  "score-pairs", "wide-sqrt-4096", "wide-nearest-4096", "wide-matrix-64", "wide-matrix-cap", "num-exp",
  "pick-divisors"];
// The lex case's text, as lib/rust/tests/memory.rs makes it: 100 paragraphs of 20 sentences of twelve words.
const WORDS = ["connection", "connected", "running", "generalization", "relational", "hopefully", "agreed", "caresses",
  "ponies", "cats", "feed", "motoring", "singing", "conditional", "rational", "valency", "digitizer", "radically",
  "differently", "analogous", "vietnamization", "predication", "operator", "feudalism", "decisiveness", "hopefulness",
  "callousness", "formality", "sensitivity", "sensibility", "triplicate", "formative", "formalize", "electricity",
  "electrical", "hopeful", "goodness", "revival", "allowance", "inference", "airliner", "gyroscopic", "adjustable",
  "defensible", "irritant", "replacement", "adjustment", "dependent"];
const sentenceWords = (j) => Array.from({ length: 12 }, (_, i) => WORDS[(j * 7 + i * 13) % 48]);
const sentence = (j) => {
  const s = sentenceWords(j).join(" ");
  return s[0].toUpperCase() + s.slice(1) + ".";
};
const lexText = () => Array.from({ length: 100 }, (_, p) =>
  Array.from({ length: 20 }, (_, q) => sentence(p * 20 + q)).join(" ")).join("\n\n");

if (isMainThread) {
  for (const name of CASES) {
    const line = await new Promise((resolve, reject) => {
      const worker = new Worker(new URL(import.meta.url), { workerData: name });
      worker.once("message", resolve);
      worker.once("error", reject);
    });
    if (line) console.log(line);
  }
} else {
  const fastwsp = await import("@fastwsp/fastwsp");
  const dir = dirname(createRequire(import.meta.url).resolve("@fastwsp/fastwsp/package.json"));
  // The glue's init gives back the instance the package already made; its memory is the module's own.
  const wasm = await (await import(pathToFileURL(join(dir, "pkg/fastwsp.js")).href)).default();
  const memory = () => wasm.memory.buffer.byteLength;
  const { ground, make, version } = fastwsp;
  const name = workerData;
  let before = memory();
  let held;
  let line = true;
  if (name === "load") {
    before = 0;
  } else if (name === "forward") {
    const WIDTHS = [16, 64, 64, 16];
    const KINDS = [[[-1, 1], [1]], [[-1, 0, 1], [1]], [[...Array(12).fill(0), -3, -2, -1, 1, 2, 3], [1]], [null, null],
      [[-5, -4, -3, -2, -1, 1, 2, 3, 4, 5], [7, 9, 10]]];
    const xs = Array.from({ length: 1000 }, (_, p) =>
      Array.from({ length: WIDTHS[0] }, (_, i) => (7 * p + 3 * i + p * i) % 6));
    const box = Array.from({ length: WIDTHS[0] }, () => [0, 1, 2, 3, 4, 5]);
    before = memory();
    for (const [nums, dens] of KINDS) {
      const net = ground.net.Network.random(WIDTHS, 1, nums, dens);
      for (const mode of ["exact", "float"]) for (const x of xs) ground.net.forward(net, x, mode);
      const whole = ground.net.scaled(net, box);
      for (const x of xs) whole.forward(x);
      whole.free();
      net.free();
    }
  } else if (name === "stream" || name === "result") {
    const table = make.data.fromRule("D5", 20261204);
    const points = table.points;
    before = memory();
    const fold = new make.data.ObservedFold(table.domain, table.classes);
    for (let i = 0; i < 1000; i++) fold.addAll(points, "aim");
    if (name === "result") {
      before = memory();
      held = fold.result();
    }
  } else if (name === "stream-block") {
    if (ground.block) {
      const table = make.data.fromRule("D5", 20261204);
      const points = table.points;
      const xs = ground.block.Block.fromRationals([points.length, table.domain.length], points.flatMap(([x]) => x));
      const ys = ground.block.Block.fromI32([points.length], points.map(([, y]) => y));
      before = memory();
      const fold = new make.data.ObservedFold(table.domain, table.classes);
      for (let i = 0; i < 1000; i++) fold.addBlock(xs, ys, "aim");
    } else {
      line = false; // a release from before blocks
    }
  } else if (name.startsWith("table-")) {
    const n = Number(name.slice("table-".length));
    const values = Array.from({ length: 64 }, (_, i) => i);
    const points = Array.from({ length: n }, (_, i) => [[i % 64, Math.floor(i / 64)], i % 3]);
    before = memory();
    held = make.data.fromPoints([values, values], ["a", "b", "c"], points);
  } else if (name === "tiling") {
    if (ground.lex?.blockScores) {
      const tokens = Array.from({ length: 100000 }, (_, i) => (i % 5 ? (i * 7919) % 997 : null));
      before = memory();
      held = ground.lex.tile(ground.lex.blockScores(tokens, 20, 10, 16), 2, 1, "conservative", 3);
    } else {
      line = false; // a release from before TextTiling
    }
  } else if (name === "bm25") {
    if (fastwsp.measure.rank?.Collection) {
      const documents = Array.from({ length: 1000 }, (_, j) =>
        Array.from({ length: 100 }, (_, i) => (j * 7919 + i * 104729) % 997));
      before = memory();
      held = new fastwsp.measure.rank.Collection();
      for (const d of documents) held.add(d);
      held.scores = documents.map((d) => held.bm25([1, 17, 300, 512, 996], d, "6/5", "3/4", 16));
    } else {
      line = false; // a release from before BM25
    }
  } else if (name === "rank") {
    if (fastwsp.measure.rank?.Collection?.prototype.rank) {
      const documents = Array.from({ length: 1000 }, (_, j) =>
        Array.from({ length: 100 }, (_, i) => (j * 7919 + i * 104729) % 997));
      held = new fastwsp.measure.rank.Collection();
      for (const d of documents) held.add(d);
      before = memory();
      held.top = held.rank([1, 17, 300, 512, 996], documents, "6/5", "3/4", 16, 10);
    } else {
      line = false; // a release from before BM25's rank
    }
  } else if (name === "bayes") {
    if (make.data.NaiveBayesFold) {
      const documents = Array.from({ length: 1000 }, (_, j) =>
        Array.from({ length: 100 }, (_, i) => (j * 7919 + i * 104729) % 997));
      before = memory();
      held = new make.data.NaiveBayesFold(997, 4);
      documents.forEach((d, j) => held.add(d, j % 4));
      held.scored = documents.map((d) => held.scores(d, 16));
      held.net = held.network(16);
    } else {
      line = false; // a release from before naive Bayes
    }
  } else if (name === "lex") {
    if (ground.lex?.hashedCounts) {
      const here = (file) => readFileSync(new URL(file, import.meta.url), "utf8");
      const splitter = ground.lex.Splitter.read(here("lex-splitter.txt"));
      const rules = ground.lex.SuffixRules.read(here("lex-porter-1980.txt"));
      const text = lexText();
      before = memory();
      held = splitter.split(text);
      const stems = splitter.words(text).map((w) => rules.stem(w));
      held.counts = ground.lex.hashedCounts(stems, 1 << 16);
    } else {
      line = false; // a release from before the lex values
    }
  } else if (name === "vectors") {
    if (ground.vec?.Int8Vectors?.prototype?.cosines) {
      const rules = ground.lex.SuffixRules.read(readFileSync(new URL("lex-porter-1980.txt", import.meta.url), "utf8"));
      const documents = Array.from({ length: 2000 }, (_, j) => sentenceWords(j).map((w) => rules.stem(w)));
      before = memory();
      const rows = documents.map((d) => ground.lex.hashedCounts(d, 4096));
      held = ground.vec.Int8Vectors.fromSparse(4096, rows);
      held.ranked = held.cosines(0, held, 16);
      held.named = held.digest();
    } else {
      line = false; // a release from before cosines
    }
  } else if (name === "vectors-int16") {
    if (ground.vec?.Int16Vectors) {
      const rules = ground.lex.SuffixRules.read(readFileSync(new URL("lex-porter-1980.txt", import.meta.url), "utf8"));
      const documents = Array.from({ length: 2000 }, (_, j) => sentenceWords(j).map((w) => rules.stem(w)));
      before = memory();
      const rows = documents.map((d) => ground.lex.hashedCounts(d, 4096));
      held = ground.vec.Int16Vectors.fromSparse(4096, rows);
      held.ranked = held.cosines(0, held, 16);
      held.named = held.digest();
    } else {
      line = false; // a release from before the int16 vectors
    }
  } else if (name === "two-way") {
    if (fastwsp.measure.stat?.TwoWayFold) {
      const rows = Array.from({ length: 2000 }, (_, i) => Array.from({ length: 100 }, (_, j) => (i * 7919 + j * 104729) % 997));
      before = memory();
      held = new fastwsp.measure.stat.TwoWayFold(100);
      for (const row of rows) held.addRow(row);
      held.net = held.result();
    } else {
      line = false; // a release from before the two-way analysis
    }
  } else if (name === "permutation") {
    if (fastwsp.measure.stat?.Permutations) {
      before = memory();
      held = new fastwsp.measure.stat.Permutations(Array(10).fill(100), 999, 7, "memory");
      const statistics = Array.from({ length: held.count }, (_, k) =>
        held.arrangement(k).reduce((sum, u, i) => sum + i * u, 0));
      held.net = held.pValue(Array.from({ length: 1000 }, (_, i) => i * i).reduce((a, b) => a + b), statistics);
    } else {
      line = false; // a release from before the permutation test
    }
  } else if (name === "learning") {
    if (fastwsp.search.repair?.perceptron) {
      const counted = Array.from({ length: 1000 }, (_, i) =>
        [Array.from({ length: 64 }, (_, j) => (i * 7919 + j * 104729) % 5), (i * 31) % 4]);
      const bits = Array.from({ length: 1000 }, (_, i) => {
        const x = Array.from({ length: 64 }, (_, j) => Number((i * 7919 + j * 104729) % 7 < 3));
        return [x, x[0] | x[5]];
      });
      const start = ground.text.parse("arch 64-4 linear");
      before = memory();
      held = fastwsp.search.repair.perceptron(start, counted, 5);
      held.net = fastwsp.search.repair.winnow(bits, 2, 32, "demote", 5);
    } else {
      line = false; // a release from before the learners
    }
  } else if (name === "averaged") {
    if (fastwsp.search.repair?.averagedPerceptron) {
      const counted = Array.from({ length: 1000 }, (_, i) =>
        [Array.from({ length: 64 }, (_, j) => (i * 7919 + j * 104729) % 5), (i * 31) % 4]);
      const start = ground.text.parse("arch 64-4 linear");
      before = memory();
      held = fastwsp.search.repair.averagedPerceptron(start, counted, 5);
    } else {
      line = false; // a release from before the averaged perceptron
    }
  } else if (name === "rows" || name === "pagerank") {
    if (ground.graph?.Rows) {
      const [from, to, counts] = [new Uint32Array(100000), new Uint32Array(100000), new Uint32Array(100000)];
      for (let u = 0, e = 0; u < 2000; u++) {
        for (let i = 0; i < 50; i++, e++) [from[e], to[e], counts[e]] = [u, (u * 7919 + i * 104729) % 2000, 1 + ((u + i) % 5)];
      }
      if (name === "rows") {
        before = memory();
        held = new ground.graph.Rows(2000, from, to, counts);
      } else {
        const rows = new ground.graph.Rows(2000, from, to, counts);
        before = memory();
        held = fastwsp.measure.rank.pagerank(rows, [[0, 1]], "17/20", 10, 1000);
        held.rows = rows;
      }
    } else {
      line = false; // a release from before the graph
    }
  } else if (name === "bits" || name === "gain") {
    if (ground.bits?.Bits) {
      const { Bits } = ground.bits;
      const lists = Array.from({ length: 500 }, (_, s) => {
        const a = Math.floor(s / 10);
        const members = [];
        for (let m = 0; m < 10000; m++) if ((m * 7919 + a * 104729 + m * a) % 10007 % 10 === s % 10) members.push(m);
        return Uint32Array.from(members);
      });
      if (name === "bits") {
        before = memory();
        held = { sets: lists.map((l) => new Bits(10000, l)) };
      } else {
        const sets = lists.map((l) => new Bits(10000, l));
        const { ChoiceFold, splitGain } = fastwsp.measure.stat;
        before = memory();
        const alive = Bits.full(10000);
        for (let q = 0; q < 3; q++) {
          const fold = new ChoiceFold();
          for (let a = 0; a < 50; a++) {
            const gain = splitGain(Array.from({ length: 10 }, (_, v) => alive.intersectionCount(sets[10 * a + v])));
            fold.add(gain);
            gain.free();
          }
          const choice = fold.choice;
          alive.intersectWith(sets[10 * choice.best[0]]);
          choice.free();
          fold.free();
        }
        held = { sets, alive };
      }
    } else {
      line = false; // a release from before bit sets
    }
  } else if (name === "ranking") {
    if (fastwsp.measure.rank?.averagePrecision) {
      const { averagePrecision, discountedCumulatedGain, normalizedDiscountedCumulatedGain } = fastwsp.measure.rank;
      const level = [0, 0, 0, 0, 0, 0, 0, 1, 2, 3];
      const gains = Uint32Array.from({ length: 10000 }, (_, i) => level[(i * 7919) % 101 % 10]);
      const recallBase = Uint32Array.from([...gains, ...new Array(1000).fill(1)]);
      const relevant = recallBase.filter((g) => g > 0).length;
      before = memory();
      held = { ap: averagePrecision(gains, relevant), dcg: discountedCumulatedGain(gains, 2),
        ndcg: normalizedDiscountedCumulatedGain(gains, recallBase, 2) };
    } else {
      line = false; // a release from before the ranking measures
    }
  } else if (name === "mcnemar") {
    if (fastwsp.measure.stat?.mcnemar) {
      const { mcnemar } = fastwsp.measure.stat;
      before = memory();
      mcnemar(6, 16).free();
      held = mcnemar(2 ** 20, 2 ** 20 + 1024);
    } else {
      line = false; // a release from before the McNemar test
    }
  } else if (name === "punkt") {
    if (ground.lex?.PunktFold) {
      const splitter = ground.lex.Splitter.read(readFileSync(new URL("lex-splitter.txt", import.meta.url), "utf8"));
      const text = Array.from({ length: 100000 }, (_, i) => `t${(i * 7919) % 5000}${i % 7 === 0 ? "." : ""}`).join(" ");
      before = memory();
      held = new ground.lex.PunktFold(splitter);
      held.add(text);
      const types = held.result();
      if (types.tokens !== 100000 || types.types.length !== 5000) throw new Error("memory: punkt counted another text");
    } else {
      line = false; // a release from before Punkt's type stage
    }
  } else if (name === "likelihood") {
    if (ground.lex?.pairLikelihood) {
      before = memory();
      for (let i = 0; i < 10000; i++) {
        if (held) held.free();
        held = ground.lex.pairLikelihood(i % 97, 97 + i, 97 + (i % 89), 1000000);
      }
      if (held.counts.join(" ") !== "8 10096 120 989904") throw new Error("memory: likelihood counted another pair");
    } else {
      line = false; // a release from before the log-likelihood ratio
    }
  } else if (name === "punkt-token") {
    if (ground.lex?.PunktContextFold) {
      const splitter = ground.lex.Splitter.read(readFileSync(new URL("lex-splitter.txt", import.meta.url), "utf8"));
      const text = Array.from({ length: 100000 }, (_, i) =>
        (i % 11 === 5 ? `${i % 13}` : `${i % 7 === 1 ? "T" : "t"}${(i * 7919) % 5000}`) + (i % 7 === 0 ? "." : "")).join(" ");
      before = memory();
      const fold = new ground.lex.PunktContextFold(splitter, []);
      fold.add(text);
      held = fold.result();
      fold.free();
      const marks = held.marks(text);
      if (held.tokens !== 100000 || marks.length !== 14286) throw new Error("memory: punkt-token marked another text");
    } else {
      line = false; // a release from before Punkt's token stage
    }
  } else if (name === "align") {
    if (ground.align?.editScript) {
      const first = Array.from({ length: 1000 }, (_, i) => `t${i % 97}`);
      const second = Array.from({ length: 1000 }, (_, i) => `t${(i * 7) % 89}`);
      before = memory();
      const edit = ground.align.editScript(first, second, 2n ** 64n - 1n);
      const cost = edit.cost;
      edit.free();
      held = ground.align.diffScript(first, second, 2n ** 64n - 1n);
      if (cost !== 985 || held.cost !== 1640 || held.kept !== 180) throw new Error("memory: align aligned other sequences");
    } else {
      line = false; // a release from before the alignment of two token sequences
    }
  } else if (name === "span") {
    if (ground.span?.UnitIndex) {
      const text = "aé€😀z".repeat(95325) + "a";
      const spans = Array.from({ length: 50000 }, (_, i) => [{ start: 20 * i, end: 20 * i + 10, label: i % 7 },
        { start: 20 * i + 2, end: 20 * i + 5, label: 7 + (i % 3) }]).flat();
      before = memory();
      const index = new ground.span.UnitIndex(text, 64);
      const runs = ground.span.cover(1000000, spans);
      held = ground.span.nest(spans);
      const forest = held.forest;
      if (index.marks !== 16384 || runs.count !== 200000 || forest.length !== 100000) throw new Error("memory: span built another answer");
      held.alive = { free: () => [index, runs, forest].forEach((v) => v.free()) };
    } else {
      line = false; // a release from before spans
    }
  } else if (name === "strict") {
    if (ground.lp?.feasible) {
      const rows = Array.from({ length: 64 }, (_, r) =>
        [Array.from({ length: 8 }, (_, j) => ((r * (j + 1) * 7919) % 7) - 3), 4 + (r % 5)]);
      const marks = Array.from({ length: 64 }, (_, r) => r % 3 === 0);
      before = memory();
      const answer = ground.lp.feasible(rows, marks);
      if (answer[0] !== "point" || answer[2] !== "1" || ground.lp.verifyFeasible(rows, marks, answer).length !== 0) {
        throw new Error("memory: strict decided another system");
      }
    } else {
      line = false; // a release from before rows with strict ones
    }
  } else if (name === "collection-bytes") {
    if (fastwsp.measure.rank?.collectionRead) {
      const written = new fastwsp.measure.rank.Collection();
      written.add(Array.from({ length: 65536 }, (_, i) => i));
      before = memory();
      const bytes = fastwsp.measure.rank.collectionBytes(written);
      held = fastwsp.measure.rank.collectionRead(bytes);
      written.free();
      if (held.terms !== 65536 || held.documents !== 1) throw new Error("memory: collection-bytes read another collection");
    } else {
      line = false; // a release from before a collection's bytes
    }
  } else if (name === "scan-names" || name === "scan-matcher") {
    if (ground.scan?.Names) {
      const { Matcher, Names } = ground.scan;
      const encoder = new TextEncoder();
      const words = Array.from({ length: 20000 }, (_, i) => `n${(i * 7919 + 104729) % 1000003}`);
      const names = words.map((w) => encoder.encode(w));
      if (name === "scan-names") {
        before = memory();
        held = new Names(names, 1 << 24);
        if (held.len() !== 20000) throw new Error("memory: scan-names made another table");
      } else {
        const table = new Names(names, 1 << 24);
        const text = encoder.encode(words.join(" "));
        before = memory();
        held = new Matcher(table, encoder.encode("n0123456789"));
        if (held.find(text, 2 ** 32 - 1).length !== 20000) throw new Error("memory: scan-matcher found other hits");
      }
    } else {
      line = false; // a release from before the table of names
    }
  } else if (name === "pick") {
    if (ground.pick?.apportion) {
      const scores = Array.from({ length: 100000 }, (_, i) => `${i % 97}/7`);
      const claims = Array.from({ length: 10000 }, (_, i) => 1 + (i % 89));
      before = memory();
      const rule = new ground.pick.Rule(1);
      const decision = ground.pick.decide(scores, rule);
      held = { sets: ["hamilton", "jefferson", "webster"].map((method) => ground.pick.apportion(claims, 100000, method)) };
      if (decision.tied.length !== 8241 || held.sets[2].seats !== 100000) throw new Error("memory: pick decided other scores");
      rule.free();
      decision.free();
    } else {
      line = false; // a release from before choosing and sharing out
    }
  } else if (name === "tally-pairs" || name === "tally-heavy") {
    if (ground.tally?.PairFold) {
      const names = name === "tally-pairs" ? 64 : 1000;
      const tokens = Array.from({ length: 100000 }, (_, i) =>
        `w${Math.floor((((i * 2654435761) % 4294967296) * names) / 4294967296)}`);
      before = memory();
      held = name === "tally-pairs" ? new ground.tally.PairFold(5, 8192) : new ground.tally.HeavyFold(64);
      for (let at = 0; at < 100000; at += 1000) held.push(tokens.slice(at, at + 1000));
      const taken = name === "tally-pairs" ? held.tokens() : held.seen();
      if (taken !== 100000) throw new Error("memory: the tally took another text");
    } else {
      line = false; // a release from before the tallies
    }
  } else if (name === "wide-64" || name === "wide-4096") {
    if (ground.wide?.WideRational) {
      const limbs = Number(name.slice(5));
      const unit = new ground.wide.WideRational(1n, 1n, limbs);
      let root = new ground.wide.WideRational(1n, (1n << 64n) - 59n, limbs);
      let half = root.denominator;
      while (half.limbs < limbs / 2) {
        const square = root.mul(root);
        root.free();
        half.free();
        root = square;
        half = root.denominator;
      }
      before = memory();
      const whole = half.mul(half);
      const division = whole.divRem(half);
      const [quotient, remainder, divisor] = [division.quotient, division.remainder, whole.gcd(half)];
      const small = root.mul(root);
      const below = small.denominator;
      const rest = unit.sub(small);
      const sum = rest.add(small);
      held = { sets: [unit, root, half, whole, division, quotient, remainder, divisor, small, below, rest, sum] };
      if (!quotient.equals(half) || remainder.signum !== 0 || !divisor.equals(half) || !below.equals(whole)
        || !sum.equals(unit)) {
        throw new Error("memory: wide summed to another number");
      }
    } else {
      line = false; // a release from before wide numbers
    }
  } else if (name === "token") {
    if (ground.token?.words) {
      const splitter = ground.lex.Splitter.read(readFileSync(new URL("lex-splitter.txt", import.meta.url), "utf8"));
      const text = "Ab cd ef gh ij. ".repeat(65536);
      before = memory();
      held = ground.token.words(splitter, text);
      const parted = ground.token.sentences(splitter, text);
      if (held.count !== 655360 || parted.count !== 131072) throw new Error("memory: token cut another text");
      held.alive = { free: () => [splitter, parted].forEach((v) => v.free()) };
    } else {
      line = false; // a release from before tokens as offsets
    }
  } else if (name === "claims") {
    if (ground.logic?.clauses) {
      const lines = Array.from({ length: 50 }, (_, j) => `real x${j}\n`);
      for (let i = 0; i < 2000; i++) {
        const [a, b, c, d, e, f] = [7, 11, 13, 17, 19, 23].map((m) => (i * m + m) % 50);
        const k = i % 9;
        lines.push(`c${i}: not (x${a} <= ${k} and x${b} > ${k}) or (x${c} = ${k} implies x${d} != ${k}) or not x${e} + x${f} < ${k}\n`);
      }
      const text = lines.join("");
      before = memory();
      const found = ground.logic.clauses(text);
      if (ground.logic.digest(text).length !== 64 || found[4].length !== 2000 || found[1].length !== 1340) {
        throw new Error("memory: claims read another text");
      }
    } else {
      line = false; // a release from before formulas over linear comparisons
    }
  } else if (name === "horn") {
    if (fastwsp.know?.infer?.hornClosure) {
      const chain = Array.from({ length: 65536 }, (_, i) => [i === 0 ? [] : [i - 1], i]);
      before = memory();
      const rules = new fastwsp.know.infer.HornRules(65536, chain);
      held = { sets: [rules, fastwsp.know.infer.hornClosure(rules)] };
      if (held.sets[1].count() !== 65536) throw new Error("memory: horn closed other rules");
    } else {
      line = false; // a release from before what follows from rules
    }
  } else if (name === "score-confusion") {
    if (fastwsp.measure.score?.Confusion) {
      before = memory();
      held = new fastwsp.measure.score.Confusion(1024);
      for (let i = 0; i < 100000; i++) held.add((i * 7919) % 1024, i % 1024);
      const mean = held.meanF1();
      if (held.items !== 100000 || mean.classes !== 1024) throw new Error("memory: score-confusion counted other items");
      mean.free();
    } else {
      line = false; // a release from before the table of true against given classes
    }
  } else if (name === "components") {
    if (ground.graph?.components) {
      const [from, to, counts] = [new Uint32Array(100000), new Uint32Array(100000), new Uint32Array(100000).fill(1)];
      for (let v = 0; v < 100000; v++) [from[v], to[v]] = [v, (v + 1) % 100000];
      const rows = new ground.graph.Rows(100000, from, to, counts);
      before = memory();
      held = ground.graph.components(rows);
      held.rows = rows;
      if (held.count() !== 1) throw new Error("memory: components parted another graph");
    } else {
      line = false; // a release from before the connected parts
    }
  } else if (name === "sample") {
    if (fastwsp.measure.sample?.quantile) {
      const values = Array.from({ length: 100000 }, (_, i) => `${i}/3`);
      before = memory();
      const limits = fastwsp.measure.sample.proportion(150, 300, "1/20", 16, 128);
      held = fastwsp.measure.sample.quantile(values, "3/4", 8);
      const reached = limits.bits;
      limits.free();
      if (reached !== 16 || held.value !== "899995/36") throw new Error("memory: sample measured another sample");
    } else {
      line = false; // a release from before the sample quantile
    }
  } else if (name === "fact-store" || name === "fact-merge") {
    if (ground.fact?.Store) {
      const { Store, merge } = ground.fact;
      const encoder = new TextEncoder();
      const words = new ground.scan.Names(Array.from({ length: 1000 }, (_, i) => encoder.encode(`n${i}`)), 1 << 24);
      const said = (i, source, denied) => ({ subject: Math.floor(i / 100), relation: Math.floor(i / 10) % 10,
        kind: "whole", value: String(i % 10), denied, source, sureness: "1" });
      const facts = Array.from({ length: 100000 }, (_, i) => said(i, 0, false));
      if (name === "fact-store") {
        before = memory();
        held = new Store(words, [1], 2 ** 22);
        for (const f of facts) held.insert(f);
        if (held.len() !== 100000) throw new Error("memory: fact-store held other statements");
      } else {
        const first = new Store(words, [1], 2 ** 22);
        const second = new Store(words, [1], 2 ** 22);
        for (const f of facts) first.insert(f);
        for (let i = 0; i < 100000; i++) second.insert(said(i, 1, i % 2 === 1));
        before = memory();
        const joined = merge(first, second);
        const counts = ["agrees", "denied", "two_values"].map((f) => joined.count(f));
        const page = joined.findings("two_values", 0, 2 ** 16);
        if (joined.len() !== 200000 || counts.join() !== "50000,50000,100000" || page.length !== 65536) {
          throw new Error("memory: fact-merge joined other stores");
        }
        held = joined;
      }
    } else {
      line = false; // a release from before the store of statements
    }
  } else if (name === "match") {
    if (fastwsp.measure.rank?.bestMatch) {
      const documents = Array.from({ length: 1000 }, (_, j) =>
        Array.from({ length: 100 }, (_, i) => (j * 7919 + i * 104729) % 997));
      const collection = new fastwsp.measure.rank.Collection();
      for (const d of documents) collection.add(d);
      const wide = new fastwsp.ground.pick.Rule(String(2 ** 40));
      before = memory();
      held = fastwsp.measure.rank.bestMatch(collection, [1, 17, 300, 512, 996], documents, "6/5", "3/4", 16, wide);
      if (held.decision.tied.length !== 1000) throw new Error("memory: match tied another group");
    } else {
      line = false; // a release from before a match that can say nothing
    }
  } else if (name === "bayes-prefix") {
    if (make.data.bayesPrefix) {
      const fold = new make.data.NaiveBayesFold(16, 1 << 16);
      for (let c = 0; c < 1 << 16; c++) fold.add([c % 16], c);
      const document = Array.from({ length: 16 }, (_, t) => t);
      before = memory();
      held = make.data.bayesPrefix(fold, document, 3, 16);
      if (make.data.verifyBayesPrefix(fold, document, held).length !== 0) {
        throw new Error("memory: bayes-prefix gave an answer its check refuses");
      }
    } else {
      line = false; // a release from before the fewest words that prove a class
    }
  } else if (name === "pattern-growth" || name === "pattern-shared") {
    if (ground.pattern?.Automaton?.compile) {
      const { Automaton, Pattern } = ground.pattern;
      let p, budget, want;
      if (name === "pattern-growth") {
        const ab = Pattern.symbols([[97, 98]]);
        p = Pattern.seq([ab.star(), Pattern.symbols([[97, 97]]), ...Array(10).fill(ab)]);
        [budget, want] = [4096, "2049,4"];
      } else {
        const c = Pattern.symbols(Array.from({ length: 512 }, (_, i) => [2 * i, 2 * i]));
        p = Pattern.seq([c.star(), ...Array(15).fill(c)]);
        [budget, want] = [17, "17,1024"];
      }
      before = memory();
      held = Automaton.compile(p, budget);
      if ([held.states, held.cuts.length].join() !== want) throw new Error(`memory: ${name} built another automaton`);
    } else {
      line = false; // a release from before the patterns
    }
  } else if (name === "claim-record") {
    if (fastwsp.measure.ledger?.Claim) {
      const claim = new Uint8Array(1 << 20).fill(99);
      const reasons = Array.from({ length: 16 }, (_, i) => String(i).padStart(64, "0"));
      before = memory();
      held = new fastwsp.measure.ledger.Claim(claim, new Uint8Array(), "a checker", "refused", reasons);
      held.written = held.bytes();
    } else {
      line = false; // a release from before claim records
    }
  } else if (name === "in-force") {
    if (fastwsp.measure.ledger?.inForce) {
      const { Ruling, inForce, verifyInForce } = fastwsp.measure.ledger;
      const rulings = [];
      for (const key of ["rate", "other"]) {
        let prev = "0".repeat(64);
        for (let i = 0; i < 4096; i++) {
          const r = new Ruling(key, prev, String(i));
          prev = r.id;
          rulings.push(r);
        }
      }
      rulings.reverse();
      before = memory();
      held = inForce(rulings, "rate");
      if (held.ids.length !== 4096 || verifyInForce(rulings, "rate", held).length !== 0) {
        throw new Error("memory: in-force gave another answer");
      }
    } else {
      line = false; // a release from before rulings
    }
  } else if (name === "exposure") {
    if (fastwsp.measure.ledger?.exposure) {
      const word = (n) => new Uint8Array([n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]);
      const differ = Array.from({ length: 4096 }, (_, i) => word(i));
      const calls = Array.from({ length: 65536 }, (_, i) => word(Number((BigInt(i) * 2654435761n) % 4294967296n % 8192n)));
      before = memory();
      held = fastwsp.measure.ledger.exposure(calls, differ);
      if (fastwsp.measure.ledger.verifyExposure(calls, differ, held).length !== 0) {
        throw new Error("memory: exposure counted another way");
      }
    } else {
      line = false; // a release from before exposures
    }
  } else if (name === "many-coders" || name === "block-test") {
    if (fastwsp.measure.stat?.ManyCodersFold) {
      const { ManyCodersFold, blockTest } = fastwsp.measure.stat;
      if (name === "many-coders") {
        const k = 1 << 16;
        const labels = Array.from({ length: 100000 }, (_, i) => [i % k, (7 * i) % k, (13 * i) % k]);
        before = memory();
        const fold = new ManyCodersFold(k, 3);
        for (const item of labels) fold.addLabels(item);
        held = fold.result();
        fold.free();
        if (held.items !== 100000) throw new Error("memory: many-coders counted other items");
      } else {
        const n = 1 << 16;
        const values = Array.from({ length: n }, (_, i) => i % 7);
        const weights = Array.from({ length: n }, (_, i) => 1 - 2 * (i % 2));
        before = memory();
        held = blockTest(values, weights, Array(n / 2).fill(2), "both", 100, 1, "memory");
        if (held.arrangements !== 100 || held.exact) throw new Error("memory: block-test judged other arrangements");
      }
    } else {
      line = false; // a release from before the agreement of many coders and the block test
    }
  } else if (name === "tally-association") {
    if (ground.tally?.Association) {
      const { Association, order } = ground.tally;
      const drawn = (i) => {
        const h = (i * 2654435761) % 4294967296;
        const [first, second, reach] = [1 + (h % 1000), 1 + (Math.floor(h / 1024) % 1000), 1 + (Math.floor(h / 1048576) % 8)];
        return new Association(1 + (Math.floor(h / 8) % (reach * Math.min(first, second))), first, second, 1000000 + h, reach);
      };
      before = memory();
      held = drawn(0);
      for (let i = 1; i < 100000; i++) {
        const v = drawn(i);
        v.information();
        v.adjusted();
        v.bytes();
        order(v, held);
        held.free();
        held = v;
      }
    } else {
      line = false; // a release from before the association ratio
    }
  } else if (name === "meeting") {
    if (ground.vec?.meet) {
      const space = new ground.vec.Space(1 << 20, "counts", "none");
      const a = Array.from({ length: 100000 }, (_, k) => [2 * k, k - 50000]);
      const b = Array.from({ length: 100000 }, (_, k) => [3 * k, 1]);
      before = memory();
      held = ground.vec.meet(space, a, space, b);
      if (held.shared !== 33334 || ground.vec.verifyMeeting(space, a, space, b, held).length !== 0) {
        throw new Error("memory: meeting met other slots");
      }
      space.free();
    } else {
      line = false; // a release from before spaces
    }
  } else if (name === "seed-choice") {
    if (ground.seed?.choose) {
      const ones = new Array(1 << 20).fill(1);
      before = memory();
      const choice = ground.seed.choose(ones, "plain", 7, "choice", 0, 64);
      if (choice.index !== 866739 || ground.seed.verifyChoice(ones, 7, "choice", choice).length !== 0) {
        throw new Error("memory: seed-choice drew another option");
      }
      choice.free();
    } else {
      line = false; // a release from before the weighted draw
    }
  } else if (name === "pairing") {
    if (ground.assign?.matching) {
      const pairs = Array.from({ length: 65536 }, (_, k) => [k >> 4, (17 * (k >> 4) + 257 * (k & 15)) % 4096]);
      before = memory();
      held = ground.assign.matching(4096, 4096, pairs);
      if (held.size !== 4096 || ground.assign.verifyMatching(4096, 4096, pairs, held).length !== 0) {
        throw new Error("memory: the pairing is not whole");
      }
    } else {
      line = false; // a release from before pairings
    }
  } else if (name === "cheapest") {
    if (ground.assign?.cheapest) {
      const n = 128;
      const costs = Array.from({ length: n * n }, (_, k) =>
        (k === 0 ? null : (7 * Math.floor(k / n) * (k % n) + Math.floor(k / n) + 3 * (k % n)) % 101));
      before = memory();
      const answer = ground.assign.cheapest(n, costs);
      if (answer[0] !== "found" || ground.assign.verifyCheapest(n, costs, answer).length !== 0) {
        throw new Error("memory: the table has no cheapest assignment");
      }
      held = answer[1];
    } else {
      line = false; // a release from before assignments
    }
  } else if (name === "concept") {
    if (make.concept?.concepts) {
      const { Context, concepts, implications, verifyBasis, verifyListing } = make.concept;
      const lacking = new Context(12, Array.from({ length: 12 }, (_, g) => [...Array(12).keys()].filter((a) => a !== g)));
      const alone = new Context(64, Array.from({ length: 64 }, (_, g) => [g]));
      const whole = concepts(alone, undefined, 1 << 16);
      before = memory();
      const listing = concepts(lacking, undefined, 1 << 16);
      const base = implications(alone, 2 ** 32 - 1);
      if (listing.length !== 4096 || base.length !== 2016 || verifyListing(lacking, listing).length !== 0
        || verifyBasis(alone, whole, base).length !== 0) {
        throw new Error("memory: concept listed other sets");
      }
      listing.free();
      base.free();
      whole.free();
      lacking.free();
      alone.free();
    } else {
      line = false; // a release from before the closed sets of a table
    }
  } else if (name === "align-runs") {
    if (ground.align?.commonRuns) {
      const first = Array.from({ length: 1000 }, (_, i) => `t${i % 97}`);
      const second = Array.from({ length: 1000 }, (_, i) => `t${i % 89}`);
      before = memory();
      const runs = ground.align.commonRuns(first, second, 1n, 2n ** 64n - 1n);
      const found = [runs.count, runs.longest, runs.windowPairs(2n)].join(" ");
      runs.free();
      held = ground.align.overlap(first, second, 2n, 2n ** 64n - 1n);
      const counts = [held.firstDistinct, held.secondDistinct, held.shared, held.pairs].join(" ");
      if (found !== "132 89 10219" || counts !== "97 89 88 10219") throw new Error("memory: align-runs found other runs");
    } else {
      line = false; // a release from before shared runs
    }
  } else if (name === "strong") {
    if (ground.graph?.strongComponents) {
      const [from, to, counts] = [new Uint32Array(100000), new Uint32Array(100000), new Uint32Array(100000).fill(1)];
      for (let v = 0; v < 100000; v++) [from[v], to[v]] = [v, (v + 1) % 100000];
      const rows = new ground.graph.Rows(100000, from, to, counts);
      before = memory();
      held = ground.graph.strongComponents(rows);
      held.rows = rows;
      ground.graph.strongCheck(rows, held);
      if (held.count() !== 1 || held.cycle().length !== 100000) throw new Error("memory: strong parted another graph");
    } else {
      line = false; // a release from before the strongly connected parts
    }
  } else if (name === "score-pairs") {
    if (fastwsp.measure.score?.PairsFold) {
      const scores = Array.from({ length: 200000 }, (_, i) => `${(i * 7919) % 65536}/7`);
      before = memory();
      held = new fastwsp.measure.score.PairsFold();
      scores.forEach((s, i) => (i % 2 === 0 ? held.addHigh(s) : held.addLow(s)));
      const pairs = held.result();
      if (held.scores !== 65536 || pairs.high !== 100000 || pairs.low !== 100000) {
        throw new Error("memory: score-pairs counted other items");
      }
      pairs.free();
    } else {
      line = false; // a release from before pairs in order
    }
  } else if (name === "wide-sqrt-4096" || name === "wide-nearest-4096") {
    if (ground.wide?.checkNearest) {
      const top = (1n << 262144n) - 1n;
      if (name === "wide-sqrt-4096") {
        const n = new ground.wide.WideInteger(top, 4096);
        before = memory();
        const root = n.sqrtRem();
        const [s, r] = [root.root, root.remainder];
        held = { sets: [n, root, s, r] };
        if (s.limbs !== 2048 || r.limbs !== 2049 || !ground.wide.checkRoot(n, root)) {
          throw new Error("memory: wide-sqrt-4096 found another root");
        }
      } else {
        const near = new ground.wide.WideRational(top, top - 2n, 4096);
        before = memory();
        const float = near.nearestF64();
        held = { sets: [near] };
        if (float !== 1 || !ground.wide.checkNearest(near, float)) {
          throw new Error("memory: wide-nearest-4096 found another float");
        }
      }
    } else {
      line = false; // a release from before the square root and the nearest float
    }
  } else if (name === "wide-matrix-64" || name === "wide-matrix-cap") {
    if (ground.wide?.eliminate) {
      // The sequence s ← 6364136223846793005 s + 1442695040888963407 mod 2^64 from s = 1, as Rust and Python read it.
      let s = 1n;
      const step = () => (s = (s * 6364136223846793005n + 1442695040888963407n) % (1n << 64n));
      const [m, n, budget] = name === "wide-matrix-64" ? [64, 64, 64] : [2, 4, 1024];
      const entries = Array.from({ length: m * n }, () => {
        if (name === "wide-matrix-64") return step() >> 44n;
        let v = 0n;
        for (let k = 0n; k < 500n; k++) v |= (k === 499n ? step() | (1n << 63n) : step()) << (64n * k);
        return v;
      });
      const b = Array.from({ length: m }, (_, i) => BigInt(i + 1));
      before = memory();
      const a = new ground.wide.Matrix(m, n, entries, budget);
      const e = ground.wide.eliminate(a);
      const x = ground.wide.solve(a, b);
      held = { sets: [a, e, x] };
      if (e.rank !== m || !x.isSolved || ground.wide.verifyElimination(a, e).length !== 0
          || ground.wide.verifySolution(a, b, x).length !== 0) {
        throw new Error(`memory: ${name} found another elimination`);
      }
    } else {
      line = false; // a release from before wide matrices
    }
  } else if (name === "num-exp") {
    if (ground.num?.expFixed) {
      const q = "154019550987823383580677224005633/154019547927729872281849439453184";
      before = memory();
      const e = ground.num.expFixed(4096, 65536);
      const d = ground.num.expBelow("1/50331648", q, 11);
      held = { sets: [e, d] };
      if (e.terms !== 5916 || ground.num.verifyExpFixed(4096, e).length !== 0 || d.verdict !== "at_least"
          || d.evaluations !== 3) {
        throw new Error("memory: num-exp found another enclosure");
      }
    } else {
      line = false; // a release from before the exponential
    }
  } else if (name === "pick-divisors") {
    let carried = true;
    try {
      ground.pick.apportion([1], 1, "adams").free();
    } catch {
      carried = false;
    }
    if (carried) {
      const claims = Array.from({ length: 10000 }, (_, i) => 2n ** 64n + BigInt(i % 89));
      before = memory();
      held = { sets: ["adams", "dean", "huntington"].map((method) => ground.pick.apportion(claims, 100000, method)) };
      if (held.sets.some((s) => s.seats !== 100000)) throw new Error("memory: pick-divisors shared out other seats");
    } else {
      line = false; // a release from before the methods of Adams, Dean and Huntington
    }
  }
  // The line is read first and posted last, so an error in freeing what the case holds ends the run on every
  // platform, not only where it reaches the main thread before the line does.
  const out = line ? `memory js ${version} ${name} peak ${memory() - before}` : "";
  // What a case set on what it holds is its own property; a class's getter of the same name (TwoWay's `rows`) is not.
  const free = (v) => typeof v?.free === "function" && v.free();
  for (const key of ["net", "rows", "alive"]) if (held && Object.hasOwn(held, key)) free(held[key]);
  if (held && Object.hasOwn(held, "sets")) held.sets.forEach(free);
  free(held); // a case may hold its values in a plain object
  parentPort.postMessage(out);
}
