// measure.score's pairs in order from Node, held to what the plain reference written apart (tests/reference/score.py)
// gives: every pair of short lists against every pair counted one by one, the fold cut and merged anywhere, counts
// past 2^32 and 2^53 exact, every limit at its value and one past it, and claims forged one way at a time, each
// refused by checkPairs where the reference refuses it, beside the true one that passes.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { measure } from "@fastwsp/fastwsp";

const { PairsFold, PairsInOrder, checkPairs, pairsInOrder } = measure.score;
const PAIRS = "pairs in order", READ = "pairs in order read from bytes";
const U64 = 2n ** 64n - 1n, U32 = 2 ** 32 - 1;
const refused = (name, operation) => (e) =>
  e instanceof Error && e.name === name && (operation === undefined || e.operation === operation);
const big = (x) => BigInt(x);
const five = (p) => [p.greater, p.tied, p.less, p.high, p.low].map(big);

// Every pair counted one by one, as the reference counts it; the scores here are whole numbers.
function byHand(high, low) {
  let greater = 0n, tied = 0n, less = 0n;
  for (const h of high) for (const l of low) {
    if (h > l) greater++; else if (h === l) tied++; else less++;
  }
  return [greater, tied, less, big(high.length), big(low.length)];
}
const field = (name, value) => `${name} ${Buffer.byteLength(value)}\n${value}\n`;
const form = ([g, t, l, h, w]) => Buffer.from(field("record", "score-pairs-in-order") + field("high", `${h}`)
  + field("low", `${w}`) + field("greater", `${g}`) + field("tied", `${t}`) + field("less", `${l}`));
const same = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)) === 0;
function* lists(values, longest) {
  for (let n = 0; n <= longest; n++) {
    const total = values.length ** n;
    for (let i = 0; i < total; i++) {
      yield Array.from({ length: n }, (_, at) => values[Math.floor(i / values.length ** at) % values.length]);
    }
  }
}

test("measure.score: every pair of the 40 lists of up to three scores from 0 to 2 as every pair counted", () => {
  for (const high of lists([0, 1, 2], 3)) {
    for (const low of lists([0, 1, 2], 3)) {
      const want = byHand(high, low);
      const got = pairsInOrder(high, low);
      assert.deepEqual(five(got), want, `${high} | ${low}`);
      const [g, t, , h, w] = want;
      assert.equal(big(got.twice), 2n * g + t);
      if (h * w === 0n) assert.equal(got.share, undefined);
      assert.ok(same(got.bytes(), form(want)));
      assert.equal(got.digest(), createHash("sha256").update(form(want)).digest("hex"));
      assert.equal(checkPairs(high, low, got, high.length * low.length), true);
      if (h * w > 0n) {
        assert.throws(() => checkPairs(high, low, got, high.length * low.length - 1),
          (e) => e.name === "BudgetSpent" && e.budget === high.length * low.length - 1);
      }
    }
  }
});

test("measure.score: the fold of a stream cut anywhere and merged either way is the fold of the whole", () => {
  const events = [["high", 2], ["low", 1], ["high", 1], ["low", 2], ["low", 0], ["high", 0], ["high", 2]];
  const fold = (part) => {
    const f = new PairsFold();
    for (const [side, s] of part) (side === "high" ? f.addHigh(s) : f.addLow(s));
    return f;
  };
  const whole = fold(events).result();
  const highs = events.filter(([side]) => side === "high").map(([, s]) => s);
  const lows = events.filter(([side]) => side === "low").map(([, s]) => s);
  assert.deepEqual(five(whole), byHand(highs, lows));
  for (let cut = 0; cut <= events.length; cut++) {
    const a = fold(events.slice(0, cut)), b = fold(events.slice(cut));
    const ab = fold(events.slice(0, cut)), ba = fold(events.slice(cut));
    ab.merge(b);
    ba.merge(a);
    assert.ok(same(ab.result().bytes(), whole.bytes()) && same(ba.result().bytes(), whole.bytes()), `cut ${cut}`);
    assert.deepEqual([ab.high, ab.low, ab.scores].map(big), [4n, 3n, 3n]);
  }
});

test("measure.score: counts past 2^32 and 2^53 are exact, as BigInt and as decimal text", () => {
  for (const [h, w] of [[2n ** 32n + 1n, 2n ** 32n + 3n], [2n ** 53n + 1n, 3n], [2n ** 53n, 2n ** 53n + 1n],
    [2n ** 63n - 1n, 2n ** 63n], [U64, 2n ** 62n - 1n]]) {
    const f = new PairsFold();
    f.addHighCount(5, h);
    f.addLowCount(4, w);
    f.addLowCount(5, 1n);
    assert.equal(big(f.high), h);
    assert.equal(big(f.low), w + 1n);
    if (h * (w + 1n) >= 2n ** 126n) {
      assert.throws(() => f.result(), refused("Overflow", PAIRS));
      continue;
    }
    const p = f.result();
    assert.deepEqual(five(p), [h * w, h, 0n, h, w + 1n]);
    assert.equal(big(p.twice), 2n * h * w + h);
    assert.ok(same(p.bytes(), form([h * w, h, 0n, h, w + 1n])));
    assert.ok(same(PairsInOrder.read(p.bytes()).bytes(), p.bytes()));
    assert.ok(same(new PairsInOrder(`${h * w}`, `${h}`, "0", h, w + 1n).bytes(), p.bytes()));
  }
  // A count of more than 2^53 - 1 given as a JavaScript number is no whole number the reader can trust.
  assert.throws(() => new PairsFold().addHighCount(1, 2 ** 53), refused("OutsideDomain", "a count"));
});

test("measure.score: pairs below 2^126 are counted and at it refused", () => {
  const f = new PairsFold();
  f.addHighCount(1, 2n ** 63n - 1n);
  f.addLowCount(0, 2n ** 63n);
  assert.deepEqual(five(f.result()), [(2n ** 63n - 1n) * 2n ** 63n, 0n, 0n, 2n ** 63n - 1n, 2n ** 63n]);
  assert.equal(f.result().share, "1");
  f.addHighCount(1, 1n);
  assert.throws(() => f.result(), refused("Overflow", PAIRS));
  assert.throws(() => new PairsInOrder(`${2n ** 126n}`, "0", "0", 2n ** 63n, 2n ** 63n), refused("Overflow", PAIRS));
  assert.throws(() => new PairsInOrder("1", "0", "0", 1, 2), refused("OutsideDomain", PAIRS));
  assert.throws(() => PairsInOrder.read(form([2n ** 126n, 0n, 0n, 2n ** 63n, 2n ** 63n])), refused("OutsideDomain", READ));
  assert.throws(() => PairsInOrder.read(form([7n, 2n, 4n, 4n, 3n])), refused("OutsideDomain", READ));
});

test("measure.score: a side past 2^64 - 1 items is refused and changes nothing", () => {
  const f = new PairsFold();
  f.addHighCount(1, U64);
  for (const add of [() => f.addHigh(1), () => f.addHigh(2), () => f.addHighCount(3, U64)]) {
    assert.throws(add, refused("Overflow", PAIRS));
    assert.deepEqual([f.high, f.low, f.scores].map(big), [U64, 0n, 1n]);
  }
  const g = new PairsFold();
  g.addHigh(9);
  assert.throws(() => f.merge(g), refused("Overflow", PAIRS));
  assert.throws(() => g.merge(f), refused("Overflow", PAIRS));
  assert.deepEqual([f.high, f.scores, g.high, g.scores].map(big), [U64, 1n, 1n, 1n]);
});

test("measure.score: the most distinct scores and one more", () => {
  const most = Array.from({ length: 65_536 }, (_, i) => i);
  assert.deepEqual(five(pairsInOrder(most, [])), [0n, 0n, 0n, 65_536n, 0n]);
  assert.throws(() => pairsInOrder(most, [65_536]), refused("OutsideDomain", PAIRS));
  assert.throws(() => pairsInOrder([], [...most, -1]), refused("OutsideDomain", PAIRS));
  const f = new PairsFold();
  for (const s of most) f.addLow(s);
  assert.throws(() => f.addHigh("1/2"), refused("OutsideDomain", PAIRS));
  f.addHighCount("1/2", 0);
  f.addHigh(3);
  assert.deepEqual([f.high, f.low, f.scores].map(big), [1n, 65_536n, 65_536n]);
});

test("measure.score: a number that is not exact is refused wherever a score is read", () => {
  const p = pairsInOrder([1], [0]);
  const f = new PairsFold();
  for (const bad of [0.5, 2 ** 53, Infinity, NaN]) {
    for (const call of [() => pairsInOrder([bad], [0]), () => pairsInOrder([1], [bad]),
      () => checkPairs([bad], [0], p, 1), () => checkPairs([1], [bad], p, 1), () => f.addHigh(bad),
      () => f.addLow(bad), () => f.addHighCount(bad, 1), () => f.addLowCount(bad, 1)]) {
      assert.throws(call, refused("InexactRefused"));
    }
  }
  assert.deepEqual([f.high, f.low, f.scores].map(big), [0n, 0n, 0n]);
  // Exact forms of one score are one score.
  assert.deepEqual(five(pairsInOrder([1, 1n, "1", "2/2"], ["1/2", 1])), [4n, 4n, 0n, 4n, 2n]);
});

test("measure.score: the budget of the check at its value, one short, and past 32 bits", () => {
  const p = pairsInOrder([1, 2], [1, 2]);
  assert.equal(checkPairs([1, 2], [1, 2], p, 4), true);
  assert.throws(() => checkPairs([1, 2], [1, 2], p, 3), (e) => e.name === "BudgetSpent" && e.budget === 3);
  assert.equal(checkPairs([1, 2], [1, 2], p, U32), true);
  assert.throws(() => checkPairs([1, 2], [1, 2], p, 2 ** 32), refused("Overflow"));
  assert.throws(() => checkPairs([1, 2], [1, 2], p, -1), refused("OutsideDomain"));
  assert.throws(() => checkPairs([1, 2], [1, 2], p, 0.5), refused("OutsideDomain"));
  assert.equal(checkPairs([], [], new PairsInOrder("0", "0", "0", 0, 0), 0), true);
});

test("measure.score: claims forged one way at a time are refused where the reference refuses them", () => {
  // The verdicts tests/test_score_reference.py holds the reference to, for high [3, 5, 5, 9] and low [1, 5, 7].
  const high = [3, 5, 5, 9], low = [1, 5, 7];
  const claims = [
    [[6, 2, 4, 4, 3], 12, true],
    [[7, 1, 4, 4, 3], 12, false],
    [[5, 3, 4, 4, 3], 12, false],
    [[6, 1, 5, 4, 3], 12, false],
    [[6, 3, 3, 4, 3], 12, false],
    [[7, 2, 3, 4, 3], 12, false],
    [[5, 2, 5, 4, 3], 12, false],
    [[4, 2, 6, 4, 3], 12, false],
    [[10, 2, 4, 4, 4], 12, false],
    [[3, 2, 4, 3, 3], 12, false],
    [[6, 2, 4, 4, 3], 11, "BudgetSpent"],
    [[6, 2, 4, 4, 3], U32, true],
  ];
  for (const [[g, t, l, h, w], budget, want] of claims) {
    const claim = new PairsInOrder(`${g}`, `${t}`, `${l}`, h, w);
    if (want === "BudgetSpent") {
      assert.throws(() => checkPairs(high, low, claim, budget), (e) => e.name === "BudgetSpent" && e.budget === budget);
    } else {
      assert.equal(checkPairs(high, low, claim, budget), want, `${[g, t, l, h, w]}`);
    }
  }
  // Totals that do not add up are no claim at all: neither the constructor nor the reader makes one.
  for (const numbers of [[6, 2, 5, 4, 3], [6, 2, 3, 4, 3], [0, 0, 0, 4, 3]]) {
    const [g, t, l, h, w] = numbers;
    assert.throws(() => new PairsInOrder(`${g}`, `${t}`, `${l}`, h, w), refused("OutsideDomain", PAIRS));
    assert.throws(() => PairsInOrder.read(form(numbers.map(big))), refused("OutsideDomain", READ));
  }
  // Every claim of the sizes of every pair of lists of up to two scores: only the true one passes.
  for (const hs of lists([0, 1, 2], 2)) {
    for (const ls of lists([0, 1, 2], 2)) {
      const truth = byHand(hs, ls);
      const n = hs.length * ls.length;
      for (let g = 0; g <= n; g++) {
        for (let t = 0; t <= n - g; t++) {
          const claim = new PairsInOrder(`${g}`, `${t}`, `${n - g - t}`, hs.length, ls.length);
          const isTrue = big(g) === truth[0] && big(t) === truth[1];
          assert.equal(checkPairs(hs, ls, claim, n), isTrue, `${hs} | ${ls} | ${g} ${t}`);
        }
      }
    }
  }
});
