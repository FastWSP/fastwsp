// measure.sample on the built npm package: a sample quantile by a rule named by its number, and exact limits for a
// share of an endless pool. The worked values, the extremes of the whole numbers, the bytes and digests Rust and
// Python give, the checkers on true and forged claims, and each refusal by its name and fields.
import assert from "node:assert/strict";
import { test } from "node:test";
import { measure } from "@fastwsp/fastwsp";

const { Proportion, Quantile, checkProportion, checkQuantile, proportion, proportionAtLeast, quantile } = measure.sample;
const MIN = -(2n ** 127n);
const MAX = 2n ** 127n - 1n;
const refusedAs = (name, fields = {}) => (e) => {
  assert.equal(e.name, name);
  for (const [key, value] of Object.entries(fields)) assert.equal(e[key], value);
  return true;
};
const values = (sample, p) => [1, 2, 3, 4, 5, 6, 7, 8, 9].map((rule) => quantile(sample, p, rule).value);

test("measure.sample.quantile: the worked values of each rule", () => {
  const five = [1, 2, 4, 8, 16];
  const expected = [[1n, 2n, "1", "2"], [1n, 2n, "1", "2"], [1n, 1n, "1", "1"], [1n, 2n, "1/4", "5/4"],
    [1n, 2n, "3/4", "7/4"], [1n, 2n, "1/2", "3/2"], [2n, 3n, "0", "2"], [1n, 2n, "2/3", "5/3"],
    [1n, 2n, "11/16", "27/16"]];
  expected.forEach(([lower, upper, weight, value], i) => {
    const q = quantile(five, "1/4", i + 1);
    assert.deepEqual([q.lowerIndex, q.upperIndex, q.weight, q.value], [lower, upper, weight, value]);
    assert.deepEqual([q.rule, q.count, q.p, q.lower, q.upper], [i + 1, 5n, "1/4", five[Number(lower) - 1].toString(),
      five[Number(upper) - 1].toString()]);
    assert.equal(checkQuantile([16, 1, 8, 2, 4], q), true);
  });
  assert.deepEqual(values(five, 0), Array(9).fill("1"));
  assert.deepEqual(values(five, 1), Array(9).fill("16"));
  assert.deepEqual(values(five, "1/2"), ["4", "4", "2", "3", "4", "4", "4", "4", "4"]);
  assert.deepEqual(values(five, "3/4"), ["8", "8", "8", "7", "10", "12", "8", "32/3", "21/2"]);
  assert.deepEqual(values(five, "2/5"), ["2", "3", "2", "2", "3", "14/5", "16/5", "44/15", "59/20"]);
  assert.deepEqual(values(five, "1/10"), ["1", "1", "1", "1", "1", "1", "7/5", "1", "1"]);
  assert.deepEqual(values([1, 2, 3, 4], "1/2"), ["2", "5/2", "2", "2", "5/2", "5/2", "5/2", "5/2", "5/2"]);
  assert.deepEqual(values([7], "1/3"), Array(9).fill("7"));
  assert.deepEqual(values([1, 2, 2], "1/2"), ["2", "2", "2", "3/2", "2", "2", "2", "2", "2"]);
});

test("measure.sample.quantile: the ends of the whole numbers, and what does not fit", () => {
  const ends = [MIN, MAX];
  for (let rule = 1; rule <= 9; rule += 1) {
    const q = quantile(ends, "1/2", rule);
    const want = rule === 1 || rule === 4 ? [1n, 2n, "0", MIN.toString()]
      : rule === 3 ? [1n, 1n, "1", MIN.toString()] : [1n, 2n, "1/2", "-1/2"];
    assert.deepEqual([q.lowerIndex, q.upperIndex, q.weight, q.value], want);
    assert.equal(checkQuantile(ends, q), true);
    assert.equal(Quantile.read(q.bytes()).equals(q), true);
  }
  assert.throws(() => quantile(ends, `1/${MAX}`, 9), refusedAs("Overflow", { operation: "sample quantile" }));
  assert.throws(() => quantile([`1/${MAX}`, `1/${MAX - 2n}`], "1/2", 2), refusedAs("Overflow"));
  assert.deepEqual(values([0, 0, 0], "1/2"), Array(9).fill("0"));
});

test("measure.sample.checkQuantile: a forged claim is refused, a claim outside the domain answered", () => {
  const sample = [-2, -1, -1, 1, 2];
  const q = quantile(sample, "5/12", 8);
  const fields = [q.rule, q.p, q.count, q.lowerIndex, q.upperIndex, q.weight, q.lower, q.upper, q.value];
  assert.equal(checkQuantile(sample, new Quantile(...fields)), true);
  assert.equal(new Quantile(...fields).equals(q), true);
  const bumped = (v) => (typeof v === "bigint" ? v + 1n : `${v}+0`);
  [[2, 6n], [3, q.lowerIndex + 1n], [4, q.upperIndex + 1n], [5, "1/7"], [6, "-2"], [7, "2"], [8, "5"]].forEach(([place, other]) => {
    const forged = [...fields];
    forged[place] = other;
    assert.equal(checkQuantile(sample, new Quantile(...forged)), false, `${place} ${bumped(0n)}`);
  });
  assert.equal(checkQuantile([], q), false);
  assert.equal(checkQuantile(sample, new Quantile(12, ...fields.slice(1))), false);
  assert.equal(checkQuantile(sample, new Quantile(q.rule, "3/2", ...fields.slice(2))), false);
});

test("measure.sample.Quantile: the bytes and the digest Rust and Python give", () => {
  const q = quantile([1, 2, 4, 8, 16], "3/4", 8);
  const bytes = q.bytes();
  assert.equal(bytes.length, 208);
  assert.equal(new TextDecoder().decode(bytes.slice(0, 24)), "sample quantile 8      \n");
  assert.equal(q.digest(), "f15fb5190e3a43b1d5f1d7f627d66a9b2d192682f053bf150029d9fa60d919a5");
  assert.equal(Quantile.read(bytes).digest(), q.digest());
  const reading = refusedAs("OutsideDomain", { operation: "reading a sample quantile" });
  assert.throws(() => Quantile.read(bytes.slice(0, 207)), reading);
  assert.throws(() => Quantile.read(new Uint8Array(0)), reading);
  const other = bytes.slice();
  other[16] = 48;
  assert.throws(() => Quantile.read(other), reading);
});

test("measure.sample.quantile: each refusal by its name and operation", () => {
  const outside = refusedAs("OutsideDomain", { operation: "sample quantile" });
  assert.throws(() => quantile([1, 2], "1/2", 0), outside);
  assert.throws(() => quantile([1, 2], "1/2", 10), outside);
  assert.throws(() => quantile([1, 2], "-1/2", 7), outside);
  assert.throws(() => quantile([1, 2], "3/2", 7), outside);
  assert.throws(() => quantile([], "1/2", 7), outside);
  assert.throws(() => quantile([2, 1], "1/2", 7), outside);
  assert.throws(() => quantile([1.5], "1/2", 7), refusedAs("InexactRefused"));
  assert.throws(() => quantile([1], 0.25, 7), refusedAs("InexactRefused"));
});

test("measure.sample.proportion: the worked limits, each checked", () => {
  const expected = [[0, 0, 8, "0", "1"], [0, 1, 8, "0", "125/128"], [1, 1, 8, "3/128", "1"],
    [0, 30, 16, "0", "7583/65536"], [30, 30, 16, "57953/65536", "1"], [15, 30, 16, "10255/32768", "22513/32768"],
    [29, 30, 16, "13563/16384", "65481/65536"], [3, 10, 16, "4373/65536", "5345/8192"], [3, 10, 8, "17/256", "21/32"],
    [3, 10, 1, "0", "1"], [1, 2, 4, "0", "1"]];
  for (const [x, n, bits, lower, upper] of expected) {
    const limits = proportion(x, n, "1/20", bits);
    assert.deepEqual([limits.successes, limits.trials, limits.alpha, limits.bits], [BigInt(x), BigInt(n), "1/20", bits]);
    assert.deepEqual([limits.lower, limits.upper], [lower, upper]);
    assert.equal(checkProportion(limits), true);
    assert.equal(proportionAtLeast(x, n, "1/20", lower), true);
  }
  assert.equal(proportion(15n, 30n, "1/20").equals(proportion(15, 30, "1/20", 16, 64)), true);
  for (const [share, want] of [["0", true], ["1/2", true], ["7/8", true], ["8/9", false], ["9/10", false], ["1", false]]) {
    assert.equal(proportionAtLeast(30, 30, "1/20", share), want);
  }
});

test("measure.sample.checkProportion: an end moved one step is refused", () => {
  const limits = proportion(3, 10, "1/20", 8);
  const claim = (lower, upper) => new Proportion(3, 10, "1/20", 8, lower, upper);
  assert.equal(checkProportion(claim("17/256", "21/32")), true);
  for (const [lower, upper] of [["18/256", "21/32"], ["16/256", "21/32"], ["17/256", "169/256"], ["17/256", "167/256"],
    ["35/512", "21/32"]]) {
    assert.equal(checkProportion(claim(lower, upper)), false);
  }
  assert.equal(checkProportion(new Proportion(2, 1, "1/20", 1, "0", "1")), false);
  assert.equal(checkProportion(new Proportion(1, 2, "3/2", 1, "0", "1")), false);
  assert.equal(checkProportion(new Proportion(1, 2, "1/20", 65, "0", "1")), false);
  for (const [lower, upper] of [["0", "1"], ["0", "0"], ["1", "1"], ["1", "0"]]) {
    assert.equal(checkProportion(new Proportion(1, 2, "1/20", 0, lower, upper), 1), lower === "0" && upper === "1");
  }
  assert.equal(limits.digest(), "e202f61648aeaecfa1feaa2db3fe0cb393e24897a6e50ac7cb148476cb501f2f");
  const bytes = limits.bytes();
  assert.equal(bytes.length, 136);
  assert.equal(new TextDecoder().decode(bytes.slice(0, 24)), "sample proportion 8    \n");
  assert.equal(Proportion.read(bytes).equals(limits), true);
  assert.throws(() => Proportion.read(bytes.slice(0, 135)), refusedAs("OutsideDomain", { operation: "reading a sample proportion" }));
});

test("measure.sample.proportion: the budget, the largest counts and each refusal", () => {
  const coarse = proportion(15, 30, "1/20", 16, 6);
  assert.deepEqual([coarse.bits, coarse.lower, coarse.upper], [6, "5/16", "11/16"]);
  assert.equal(checkProportion(coarse, 6), true);
  const top = 2n ** 64n - 1n;
  assert.throws(() => proportion(15, 30, "1/20", 16, 3), refusedAs("BudgetSpent", { budget: 3 }));
  assert.throws(() => proportion(100, 200, "1/20", 16, 1), refusedAs("BudgetSpent", { budget: 1 }));
  assert.throws(() => proportion(0, top, "1/20", 64, 4096), refusedAs("BudgetSpent", { budget: 4096 }));
  assert.throws(() => proportion(top, top, "1/20", 64, 4096), refusedAs("BudgetSpent", { budget: 4096 }));
  assert.throws(() => proportion(0, 261953, "1/20", 1, 4096), refusedAs("BudgetSpent", { budget: 4096 }));
  const most = proportion(0, 261952, "1/20", 1, 4096);
  assert.deepEqual([most.bits, most.lower, most.upper], [1, "0", "1/2"]);
  const none = proportion(0, 0, "1/20", 64, 1);
  assert.deepEqual([none.bits, none.lower, none.upper], [64, "0", "1"]);
  assert.throws(() => proportionAtLeast(15, 30, "1/20", `1/${MAX}`, 1), refusedAs("BudgetSpent", { budget: 1 }));
  assert.equal(proportionAtLeast(15, 30, "1/20", `1/${MAX}`, 63), true);
  const fine = proportion(15, 30, "1/20");
  assert.throws(() => checkProportion(fine, 10), refusedAs("BudgetSpent", { budget: 10 }));
  assert.equal(checkProportion(fine, 11), true);
  const outside = refusedAs("OutsideDomain", { operation: "sample proportion" });
  assert.throws(() => proportion(2, 1, "1/20"), outside);
  for (const alpha of ["0", "1", "-1/20", "3/2"]) assert.throws(() => proportion(1, 2, alpha), outside);
  assert.throws(() => proportion(1, 2, "1/20", 0), outside);
  assert.throws(() => proportion(1, 2, "1/20", 65), outside);
  assert.throws(() => proportionAtLeast(1, 2, "1/20", "3/2"), outside);
  for (const budget of [0, 4097]) {
    assert.throws(() => proportion(1, 2, "1/20", 16, budget), refusedAs("OutsideDomain", { operation: "wide budget" }));
    assert.throws(() => checkProportion(coarse, budget), refusedAs("OutsideDomain", { operation: "wide budget" }));
  }
  assert.throws(() => proportion(1, 2, 0.05), refusedAs("InexactRefused"));
});
