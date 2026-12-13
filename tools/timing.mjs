// tools/timing.mjs: the timing run in JavaScript, against the npm package @fastwsp/fastwsp (LLD §9.5).
//
//   node timing.mjs [--quick]
//
// The workload is the one lib/rust/tests/timing.rs and tools/timing.py run, and so is its line a kind:
// `timing js <version> <kind> exact <µs> float <µs> scaled <µs> sum <text>`, each time the best of five passes over
// the points (one with --quick), in microseconds a point: exact and float through ground.net.forward as a caller calls
// it, and scaled through Scaled.forward, the network scaled to whole weights once over the inputs 0 … 5. The sum is
// that of every exact output at every point, and the scaled outputs must give the same sum. tools/npm.sh runs it beside the package it has installed, so that it imports
// the package by its name.
import { performance } from "node:perf_hooks";
import { ground, version } from "@fastwsp/fastwsp";

const WIDTHS = [16, 64, 64, 16];
const SEED = 1;
const POINTS = 1000;
const KINDS = [
  ["binary", [-1, 1], [1]],
  ["ternary", [-1, 0, 1], [1]],
  ["sparse-whole", [...Array(12).fill(0), -3, -2, -1, 1, 2, 3], [1]],
  ["dyadic", null, null],
  ["fractions", [-5, -4, -3, -2, -1, 1, 2, 3, 4, 5], [7, 9, 10]],
];

const passes = process.argv.includes("--quick") ? 1 : 5;
const xs = Array.from({ length: POINTS }, (_, p) =>
  Array.from({ length: WIDTHS[0] }, (_, i) => (7 * p + 3 * i + p * i) % 6));

function perPoint(run) {
  let best = Infinity;
  for (let k = 0; k < passes; k++) {
    const start = performance.now();
    run();
    best = Math.min(best, ((performance.now() - start) * 1e3) / POINTS);
  }
  return best;
}

for (const [kind, nums, dens] of KINDS) {
  const net = ground.net.Network.random(WIDTHS, SEED, nums, dens);
  let sum = new ground.num.Rational(0);
  for (const x of xs) for (const v of ground.net.forward(net, x)) sum = sum.add(v);
  const run = (mode) => () => { for (const x of xs) ground.net.forward(net, x, mode); };
  const [exact, float] = [perPoint(run("exact")), perPoint(run("float"))];
  const whole = ground.net.scaled(net, Array.from({ length: WIDTHS[0] }, () => [0, 1, 2, 3, 4, 5]));
  let same = new ground.num.Rational(0);
  for (const x of xs) for (const v of whole.forward(x)) same = same.add(v);
  if (!same.equals(sum)) throw new Error(`timing: ${kind}: the scaled pass gives the sum ${same}, the exact pass ${sum}`);
  const scaled = perPoint(() => { for (const x of xs) whole.forward(x); });
  console.log(`timing js ${version} ${kind} exact ${exact.toFixed(2)} float ${float.toFixed(2)} `
    + `scaled ${scaled.toFixed(2)} sum ${sum}`);
}
