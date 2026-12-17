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
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";

const CASES = ["load", "forward", "stream", "stream-block", "result", "table-250", "table-1000", "tiling", "bm25", "bayes"];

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
  }
  parentPort.postMessage(line ? `memory js ${version} ${name} peak ${memory() - before}` : "");
  held?.net?.free();
  held?.free();
}
