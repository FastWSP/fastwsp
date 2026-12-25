// measure.score from Node, against the packed npm package: the table of true against given classes, a fold that
// merges, with precision, recall and F1 of each class as exact text and undefined where a denominator is 0, the mean
// over the classes both ways, one byte form with its digest, and a checker; each refusal by its name. Then pairs in
// order: the worked pairs and their digest, Mann & Whitney's example and Table I for n = m from 3 to 6, the laws on
// every small input, a fold cut anywhere, counts past 2^32, 2^53 and 2^64, and each refusal by its name.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { measure } from "@fastwsp/fastwsp";

const { ClassCounts, ClassMean, Confusion, checkConfusion, confusion } = measure.score;
const { PairsFold, PairsInOrder, checkPairs, pairsInOrder } = measure.score;
const TOP = 2n ** 64n - 1n;
const TABLE = "a confusion table", READ = "a confusion table read from bytes", MEAN = "a mean over classes";
const refused = (name, operation) => (e) =>
  e instanceof Error && e.name === name && (operation === undefined || e.operation === operation);
// What is not a count, with the refusal the reader of a whole number gives it.
const NOT_COUNTS = [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], ["1", "OutsideDomain"],
  [undefined, "OutsideDomain"], [null, "OutsideDomain"], [2 ** 53, "OutsideDomain"], [-1n, "OutsideDomain"],
  [2n ** 64n, "Overflow"], [2n ** 127n - 1n, "Overflow"], [2n ** 128n, "Overflow"], [-(2n ** 127n), "OutsideDomain"]];

// Exact fractions by hand, as [numerator, denominator] in BigInt, and their text as the package writes it.
const gcd = (a, b) => { a = a < 0n ? -a : a; while (b) [a, b] = [b, a % b]; return a; };
const frac = (n, d = 1n) => { n = BigInt(n); d = BigInt(d); const g = gcd(n, d) || 1n; return [n / g, d / g]; };
const text = ([n, d]) => (d === 1n ? `${n}` : `${n}/${d}`);
const q = (n, d = 1) => text(frac(n, d));
const share = (n, d) => (BigInt(d) === 0n ? undefined : q(n, d));
const parse = (t) => { const [n, d = "1"] = t.split("/"); return frac(n, d); };
const plus = ([a, b], [c, d]) => frac(a * d + c * b, b * d);
const times = ([a, b], [c, d]) => frac(a * c, b * d);
const over = ([a, b], [c, d]) => frac(a * d, b * c);
const less = ([a, b], [c, d]) => a * d < c * b;

function table(classes, cells) {
  const t = new Confusion(classes);
  for (const [truth, given, count] of cells) t.addCount(truth, given, count);
  return t;
}
// A table printed with the given class down and the true class across: m[given][truth].
const printed = (m) => table(m.length, m.flatMap((row, i) => row.map((n, j) => [j, i, n])));
const shares = (c) => [c.precision, c.recall, c.f1];
const three = (c) => [c.both, c.givenOnly, c.trueOnly];
const mean = (m) => [m.sum, m.defined, m.classes, m.overDefined, m.overAll];
function meanByHand(values) {
  const defined = values.filter((v) => v !== undefined).map(parse);
  const total = defined.reduce(plus, frac(0));
  return [text(total), defined.length, values.length,
    defined.length ? text(over(total, frac(defined.length))) : undefined, text(over(total, frac(values.length)))];
}
// The three counts of each class, counted from the two arrays alone.
function byHand(truth, given, classes) {
  return Array.from({ length: classes }, (_, c) => {
    const both = truth.filter((t, i) => t === c && given[i] === c).length;
    return [both, given.filter((g) => g === c).length - both, truth.filter((t) => t === c).length - both];
  });
}
const field = (name, value) => `${name} ${Buffer.byteLength(value)}\n${value}\n`;
const form = (classes, items, cells) => Buffer.from(field("record", "score-confusion") + field("classes", `${classes}`)
  + field("items", `${items}`) + cells.map(([t, g, n]) => field("cell", `${t} ${g} ${n}`)).join(""));
const same = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)) === 0;
function* lists(classes, length) {
  const total = classes ** length;
  for (let i = 0; i < total; i++) {
    yield Array.from({ length }, (_, at) => Math.floor(i / classes ** at) % classes);
  }
}
function* smallInputs() {
  for (const [classes, longest] of [[2, 4], [3, 3]]) {
    for (let n = 0; n <= longest; n++) {
      for (const truth of lists(classes, n)) for (const given of lists(classes, n)) yield [truth, given, classes];
    }
  }
}
function* orders(k) {
  if (k === 2) yield* [[0, 1], [1, 0]];
  else yield* [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
}

test("measure.score: the first printed table of Opitz and Burst, every share as exact text", () => {
  const t = printed([[5, 10], [5, 10]]);
  assert.ok(t instanceof Confusion);
  assert.deepEqual([t.classes, t.items, t.agreed, t.pooled], [2, 30, 15, "1/2"]);
  const zero = t.class(0), one = t.class(1);
  assert.ok(zero instanceof ClassCounts);
  assert.deepEqual([three(zero), shares(zero)], [[5, 10, 5], ["1/3", "1/2", "2/5"]]);
  assert.deepEqual([three(one), shares(one)], [[10, 5, 10], ["2/3", "1/2", "4/7"]]);
  const f = t.meanF1();
  assert.ok(f instanceof ClassMean);
  assert.deepEqual([t.meanPrecision().overAll, t.meanRecall().overAll, f.overAll], ["1/2", "1/2", "17/35"]);
  // The paper prints the mean of the per-class F1 as 0.49 and the F1 of the two means as 0.5.
  assert.equal((17 / 35).toFixed(2), "0.49");
});

test("measure.score: the second, third and fourth printed tables", () => {
  let t = printed([[1, 1], [9, 19]]);
  assert.ok(t.class(0).equals(new ClassCounts(1, 1, 9)) && t.class(1).equals(new ClassCounts(19, 9, 1)));
  assert.deepEqual([shares(t.class(0)), shares(t.class(1))], [["1/2", "1/10", "1/6"], ["19/28", "19/20", "19/24"]]);
  const p = parse(t.meanPrecision().overAll), r = parse(t.meanRecall().overAll);
  assert.deepEqual([text(p), text(r), t.meanF1().overAll, t.pooled], ["33/56", "21/40", "23/48", "2/3"]);
  // The F1 of the two means, printed as 0.55 beside 0.48: the first two decimals of 0.5553, not its rounding.
  assert.equal(text(over(times(frac(2), times(p, r)), plus(p, r))), "231/416");
  assert.deepEqual([(23 / 48).toFixed(2), Math.floor((231 / 416) * 100)], ["0.48", 55]);
  t = printed([[100, 10000], [0, 100]]);
  assert.deepEqual([three(t.class(0)), shares(t.class(0))], [[100, 10000, 0], ["1/101", "1", "1/51"]]);
  assert.deepEqual([three(t.class(1)), shares(t.class(1))], [[100, 0, 10000], ["1", "1/101", "1/51"]]);
  assert.deepEqual([t.meanPrecision().overAll, t.meanRecall().overAll, t.meanF1().overAll, t.pooled],
    ["51/101", "51/101", "1/51", "1/51"]);
  assert.deepEqual([(1 / 51).toFixed(4), (51 / 101).toFixed(3)], ["0.0196", "0.505"]);
  t = printed([[100, 5000], [5000, 100]]);
  for (const c of [0, 1]) assert.deepEqual(shares(t.class(c)), ["1/51", "1/51", "1/51"]);
  for (const m of [t.meanPrecision(), t.meanRecall(), t.meanF1()]) assert.deepEqual(mean(m), ["2/51", 2, 2, "1/51", "1/51"]);
});

test("measure.score: three classes, one of them never given, has no precision and counts as 0 in the mean over all", () => {
  const t = table(3, [[0, 0, 2], [0, 1, 1], [1, 1, 3], [2, 0, 1], [2, 1, 1]]);
  assert.ok(t.equals(confusion([0, 0, 0, 1, 1, 1, 2, 2], [0, 0, 1, 1, 1, 1, 0, 1], 3)));
  assert.deepEqual(t.counts, [2, 1, 0, 0, 3, 0, 1, 1, 0]);
  assert.ok(Object.isFrozen(t.counts));
  assert.deepEqual([0, 1, 2].flatMap((a) => [0, 1, 2].map((b) => t.count(a, b))), t.counts);
  assert.deepEqual([0, 1, 2].map((c) => shares(t.class(c))),
    [["2/3", "2/3", "2/3"], ["3/5", "1", "3/4"], [undefined, "0", "0"]]);
  assert.deepEqual(mean(t.meanPrecision()), ["19/15", 2, 3, "19/30", "19/45"]);
  assert.deepEqual(mean(t.meanRecall()), ["5/3", 3, 3, "5/9", "5/9"]);
  assert.deepEqual(mean(t.meanF1()), ["17/12", 3, 3, "17/36", "17/36"]);
  assert.deepEqual([t.items, t.agreed, t.pooled], [8, 5, "5/8"]);
  assert.ok(t.meanF1().equals(t.meanF1()) && !t.meanF1().equals(t.meanRecall()));
});

test("measure.score: the largest count, the widest table and the empty one", () => {
  const t = table(2, [[0, 0, TOP]]);
  assert.deepEqual([t.items, t.agreed, t.pooled], [TOP, TOP, "1"]);
  assert.deepEqual([three(t.class(0)), shares(t.class(0))], [[TOP, 0, 0], ["1", "1", "1"]]);
  assert.deepEqual(shares(t.class(1)), [undefined, undefined, undefined]);
  for (const m of [t.meanPrecision(), t.meanRecall(), t.meanF1()]) assert.deepEqual(mean(m), ["1", 1, 2, "1", "1/2"]);
  const before = t.bytes();
  for (const again of [() => t.add(0, 0), () => t.addCount(1, 1, 1), () => t.addAll([1], [0]),
    () => t.merge(confusion([0], [1], 2))]) {
    assert.throws(again, refused("Overflow", TABLE));
    assert.ok(same(t.bytes(), before) && t.items === TOP);
  }
  assert.ok(Confusion.read(before).equals(t));
  const off = table(2, [[0, 1, TOP]]);
  assert.deepEqual([three(off.class(0)), three(off.class(1))], [[0, 0, TOP], [0, TOP, 0]]);
  assert.deepEqual([shares(off.class(0)), shares(off.class(1))], [[undefined, "0", "0"], ["0", undefined, "0"]]);
  assert.deepEqual([mean(off.meanF1()), off.pooled, off.agreed], [["0", 2, 2, "0", "0"], "0", 0]);
  const empty = new Confusion(1);
  assert.deepEqual([empty.items, empty.agreed, empty.pooled, empty.counts], [0, 0, undefined, [0]]);
  assert.deepEqual(shares(empty.class(0)), [undefined, undefined, undefined]);
  for (const m of [empty.meanPrecision(), empty.meanRecall(), empty.meanF1()]) {
    assert.deepEqual(mean(m), ["0", 0, 1, undefined, "0"]);
  }
  assert.equal(Buffer.from(empty.bytes()).toString(), "record 15\nscore-confusion\nclasses 1\n1\nitems 1\n0\n");
  const widest = new Confusion(1024);
  widest.add(1023, 1023);
  assert.deepEqual([widest.classes, widest.count(1023, 1023), widest.agreed], [1024, 1, 1]);
  assert.deepEqual(mean(widest.meanF1()), ["1", 1, 1024, "1", "1/1024"]);
});

test("measure.score: the laws on every small input", () => {
  let seen = 0;
  for (const [truth, given, k] of smallInputs()) {
    seen += 1;
    const n = truth.length, t = confusion(truth, given, k), hand = byHand(truth, given, k);
    const classes = Array.from({ length: k }, (_, c) => t.class(c));
    const agreed = truth.filter((a, i) => a === given[i]).length;
    // The totals.
    assert.deepEqual([t.items, t.counts.reduce((a, b) => a + b, 0), t.classes, t.agreed], [n, n, k, agreed]);
    assert.deepEqual(classes.map(three), hand);
    assert.equal(classes.reduce((a, c) => a + c.both, 0), agreed);
    assert.equal(classes.reduce((a, c) => a + c.givenOnly, 0), n - agreed);
    assert.equal(classes.reduce((a, c) => a + c.trueOnly, 0), n - agreed);
    // The shares, each one division, in [0, 1], and undefined exactly where the denominator is 0.
    hand.forEach(([both, givenOnly, trueOnly], c) => {
      const [p, r, f] = shares(classes[c]);
      assert.deepEqual([p, r, f], [share(both, both + givenOnly), share(both, both + trueOnly),
        share(2 * both, 2 * both + givenOnly + trueOnly)]);
      for (const v of [p, r, f]) assert.ok(v === undefined || (!less(parse(v), frac(0)) && !less(frac(1), parse(v))));
      if (p !== undefined && r !== undefined && (p !== "0" || r !== "0")) {
        assert.equal(f, text(over(times(frac(2), times(parse(p), parse(r))), plus(parse(p), parse(r)))));
      }
      assert.ok(classes[c].equals(new ClassCounts(both, givenOnly, trueOnly)));
    });
    // Cut anywhere, merged in either order, with the empty table as identity; any order of the items.
    for (let cut = 0; cut <= n; cut++) {
      const left = confusion(truth.slice(0, cut), given.slice(0, cut), k);
      const right = confusion(truth.slice(cut), given.slice(cut), k);
      const other = confusion(truth.slice(cut), given.slice(cut), k);
      other.merge(left);
      left.merge(right);
      assert.ok(left.equals(t) && other.equals(t) && same(left.bytes(), t.bytes()) && other.digest() === t.digest());
    }
    const turned = confusion([...truth].reverse(), [...given].reverse(), k);
    turned.merge(new Confusion(k));
    assert.ok(turned.equals(t) && same(turned.bytes(), t.bytes()) && turned.digest() === t.digest());
    // One form.
    assert.ok(Confusion.read(t.bytes()).equals(t));
    assert.equal(t.digest(), createHash("sha256").update(t.bytes()).digest("hex"));
    const cells = [];
    for (let a = 0; a < k; a++) for (let b = 0; b < k; b++) if (t.count(a, b)) cells.push([a, b, t.count(a, b)]);
    assert.ok(same(t.bytes(), form(k, n, cells)));
    assert.ok(table(k, cells).equals(t));
    // Transposed: precision and recall change places, F1, agreed and pooled stay.
    const swapped = confusion(given, truth, k);
    classes.forEach((c, i) => assert.deepEqual(shares(swapped.class(i)), [c.recall, c.precision, c.f1]));
    assert.deepEqual([swapped.agreed, swapped.pooled], [t.agreed, t.pooled]);
    // The means, both ways.
    const means = [t.meanPrecision(), t.meanRecall(), t.meanF1()];
    means.forEach((got, column) => {
      assert.deepEqual(mean(got), meanByHand(classes.map((c) => shares(c)[column])));
      assert.equal(got.overDefined === undefined, got.defined === 0);
      if (got.overDefined !== undefined) assert.ok(!less(parse(got.overDefined), parse(got.overAll)));
      if (got.defined === got.classes) assert.equal(got.overAll, got.overDefined);
    });
    // Relabelled by any permutation, every mean and the pooled share stay.
    for (const order of orders(k)) {
      const moved = confusion(truth.map((a) => order[a]), given.map((b) => order[b]), k);
      assert.deepEqual([mean(moved.meanPrecision()), mean(moved.meanRecall()), mean(moved.meanF1()), moved.pooled],
        [...means.map(mean), t.pooled]);
    }
    assert.equal(t.pooled, share(agreed, n));
    assert.equal(t.pooled, new ClassCounts(agreed, n - agreed, 0).precision);
    // The F1 of the two means is never below the mean of the per-class F1.
    const [p, r, f] = means.map((m) => parse(m.overAll));
    if (n && less(frac(0), plus(p, r))) assert.ok(!less(over(times(frac(2), times(p, r)), plus(p, r)), f));
    // The checker: the table of the arrays at every number of classes above every label, and no other.
    assert.equal(checkConfusion(truth, given, t), true);
    assert.equal(checkConfusion(truth, given, confusion(truth, given, k + 1)), true);
    if (!swapped.equals(t)) assert.equal(checkConfusion(truth, given, swapped), false);
    assert.equal(checkConfusion(truth, given, confusion([...truth, 0], [...given, 0], k)), false);
    assert.equal(checkConfusion([...truth, 0], [...given, 0], t), false);
  }
  assert.equal(seen, 1 + 4 + 16 + 64 + 256 + 1 + 9 + 81 + 729);
});

test("measure.score: a count is that many adds, a count of none changes nothing, a refused call changes nothing", () => {
  const one = new Confusion(3), many = new Confusion(3);
  for (let i = 0; i < 7; i++) one.add(2, 1);
  many.addCount(2, 1, 7);
  assert.ok(one.equals(many) && same(one.bytes(), many.bytes()) && one.count(2, 1) === 7);
  const before = many.bytes();
  for (const a of [0, 1, 2]) for (const b of [0, 1, 2]) many.addCount(a, b, 0n);
  many.addAll([], []);
  many.merge(new Confusion(3));
  assert.ok(same(many.bytes(), before) && many.items === 7);
  assert.ok(!many.equals(new Confusion(3)) && !many.equals(table(3, [[1, 2, 7]])));
  const t = confusion([0, 1, 1], [0, 0, 1], 2), held = t.bytes();
  for (const call of [() => t.addAll([0, 1, 2], [0, 0, 0]), () => t.addAll([0, 1], [0, 2]), () => t.addAll([0, 1], [0]),
    () => t.merge(new Confusion(3)), () => t.add(0, 2), () => t.addCount(2, 0, 5), () => t.addAll([0, 2 ** 32 - 1], [0, 0])]) {
    assert.throws(call, refused("OutsideDomain", TABLE));
    assert.ok(same(t.bytes(), held) && t.items === 3);
  }
  assert.throws(() => t.addAll([0, 1, 1.5], [0, 0, 0]), refused("OutsideDomain"));
  assert.throws(() => t.addAll("01", [0, 0]), refused("OutsideDomain"));
  assert.ok(same(t.bytes(), held) && t.items === 3);
});

test("measure.score: every refusal of a table by its name", () => {
  for (const classes of [0, 1025, 2 ** 32 - 1]) {
    assert.throws(() => new Confusion(classes), refused("OutsideDomain", TABLE));
    assert.throws(() => confusion([], [], classes), refused("OutsideDomain", TABLE));
  }
  const t = new Confusion(2);
  for (const label of [2, 1024, 2 ** 32 - 1]) {
    for (const call of [() => t.add(label, 0), () => t.add(0, label), () => t.addCount(label, 0, 1),
      () => t.addCount(0, label, 0), () => t.addAll([label], [0]), () => t.addAll([0], [label]),
      () => t.count(label, 0), () => t.count(0, label), () => t.class(label), () => confusion([label], [0], 2),
      () => confusion([0], [label], 2)]) {
      assert.throws(call, refused("OutsideDomain", TABLE));
    }
  }
  assert.deepEqual([t.items, t.counts], [0, [0, 0, 0, 0]]);
  assert.equal(checkConfusion([2 ** 32 - 1], [0], t), false);
  for (const call of [() => t.addAll([0], []), () => confusion([0], [], 2), () => confusion([], [1], 2),
    () => checkConfusion([0], [], t), () => checkConfusion([], [0, 1], t), () => t.merge(new Confusion(3)),
    () => new Confusion(3).merge(t)]) {
    assert.throws(call, refused("OutsideDomain", TABLE));
  }
  for (const counts of [[TOP, 1, 0], [TOP, 0, 1], [1, TOP, 0], [2n ** 63n, 2n ** 63n, 0], [TOP, TOP, TOP]]) {
    assert.throws(() => new ClassCounts(...counts), refused("Overflow", "class counts"));
  }
  const most = new ClassCounts(2n ** 63n, 2n ** 63n - 1n, 0);
  assert.deepEqual(shares(most), [q(2n ** 63n, TOP), "1", q(2n ** 64n, 2n ** 64n + 2n ** 63n - 1n)]);
  assert.deepEqual(shares(new ClassCounts(0, 0, 0)), [undefined, undefined, undefined]);
  assert.deepEqual(shares(new ClassCounts(0, TOP, 0)), ["0", undefined, "0"]);
  assert.ok(!new ClassCounts(1, 2, 3).equals(new ClassCounts(1, 3, 2)));
});

test("measure.score: what is not a count is refused as the reader of a whole number refuses it", () => {
  const t = confusion([0, 1], [0, 0], 2);
  for (const [value, name] of NOT_COUNTS) {
    for (const call of [() => new Confusion(value), () => t.add(value, 0), () => t.add(0, value),
      () => t.addCount(value, 0, 1), () => t.addCount(0, value, 1), () => t.addCount(0, 0, value),
      () => t.addAll([value], [0]), () => t.addAll([0], [value]), () => t.count(value, 0), () => t.count(0, value),
      () => t.class(value), () => confusion([value], [0], 2), () => confusion([0], [value], 2),
      () => confusion([0], [0], value), () => checkConfusion([value], [0], t), () => checkConfusion([0], [value], t),
      () => new ClassCounts(value, 0, 0), () => new ClassCounts(0, value, 0), () => new ClassCounts(0, 0, value)]) {
      assert.throws(call, refused(name, "a count"), `${String(value)}`);
    }
  }
  // A class is an index of this surface, 32 bits wide: one past it is the reader's refusal, not the table's.
  assert.throws(() => t.add(2 ** 32, 0), refused("Overflow", "a count"));
  assert.throws(() => t.addCount(0, 0, 2 ** 53), refused("OutsideDomain", "a count"));
  assert.ok(t.equals(confusion([0, 1], [0, 0], 2)));
});

test("measure.score: a mean that does not fit an exact fraction is refused", () => {
  const a = 2n ** 62n - 57n, b = 2n ** 62n - 87n, c = 2n ** 62n - 117n;
  const cells = [[0, 0, 1], [1, 0, a - 1n], [1, 1, 1], [2, 1, b - 1n], [2, 2, 1], [0, 2, c - 1n]];
  let t = table(3, cells);
  assert.equal(t.items, 13835058055282163451n);
  assert.deepEqual([0, 1, 2].map((i) => t.class(i).precision), [`1/${a}`, `1/${b}`, `1/${c}`]);
  assert.throws(() => t.meanPrecision(), refused("Overflow", MEAN));
  const turned = table(3, cells.map(([truth, given, n]) => [given, truth, n]));
  assert.throws(() => turned.meanRecall(), refused("Overflow", MEAN));
  // Each row of the table sums to one of the three numbers too, so its recalls do not sum either.
  assert.throws(() => t.meanRecall(), refused("Overflow", MEAN));
  // The sum fits and so does the mean over the two defined classes; the mean over all three does not.
  const x = 9223372036854775807n, y = 9223372036854775803n;
  t = table(3, [[0, 0, 1], [1, 0, x - 1n], [1, 1, 1], [2, 1, y - 1n]]);
  assert.equal(t.items, 18446744073709551610n);
  assert.deepEqual([0, 1, 2].map((i) => t.class(i).precision), [`1/${x}`, `1/${y}`, undefined]);
  assert.throws(() => t.meanPrecision(), refused("Overflow", MEAN));
});

test("measure.score: renaming the classes can turn a mean into a refusal, never into another value", () => {
  const a = 2n ** 62n - 57n, b = 2n ** 63n - 25n;
  const cells = [[0, 0, 3], [1, 0, 4], [1, 1, 1], [2, 1, a - 1n], [2, 2, 1], [0, 2, b - 1n], [3, 3, 4], [0, 3, 3]];
  const t = table(4, cells);
  assert.deepEqual([0, 1, 2, 3].map((i) => t.class(i).precision), ["3/7", `1/${a}`, `1/${b}`, "4/7"]);
  // The four sum to 1 + 1/a + 1/b, which fits; the first three are brought to 7ab, which is past 127 bits.
  assert.ok(7n * a * b > 2n ** 127n && 4n * a * b < 2n ** 127n);
  assert.throws(() => t.meanPrecision(), refused("Overflow", MEAN));
  // Renamed 0, 2, 3, 1, the two sevenths meet first and every step fits.
  const map = [0, 2, 3, 1];
  const m = table(4, cells.map(([truth, given, n]) => [map[truth], map[given], n])).meanPrecision();
  assert.equal(m.sum, text(frac(a * b + a + b, a * b)));
  assert.deepEqual([m.defined, m.classes], [4, 4]);
  assert.equal(m.overAll, text(frac(a * b + a + b, 4n * a * b)));
  assert.equal(m.overDefined, m.overAll);
});

test("measure.score: a table reads back from its bytes, and what does not read back is refused", () => {
  const t = confusion([0, 1], [0, 0], 2);
  const written = "record 15\nscore-confusion\nclasses 1\n2\nitems 1\n2\ncell 5\n0 0 1\ncell 5\n1 0 1\n";
  assert.ok(t.bytes() instanceof Uint8Array);
  assert.equal(Buffer.from(t.bytes()).toString(), written);
  assert.ok(same(form(2, 2, [[0, 0, 1], [1, 0, 1]]), t.bytes()));
  assert.equal(t.digest(), createHash("sha256").update(written).digest("hex"));
  assert.ok(Confusion.read(Buffer.from(written)).equals(t));
  assert.equal(Confusion.read(form(1, TOP, [[0, 0, TOP]])).items, TOP);
  assert.equal(Confusion.read(form(1024, 3, [[1023, 1023, 3]])).count(1023, 1023), 3);
  const good = form(2, 2, [[0, 0, 1], [1, 0, 1]]);
  const head = field("record", "score-confusion") + field("classes", "2") + field("items", "1");
  const bad = {
    "nothing": Buffer.alloc(0),
    "a cell of none": form(2, 0, [[0, 0, 0]]),
    "cells out of order": form(2, 2, [[1, 0, 1], [0, 0, 1]]),
    "a cell twice": form(2, 2, [[0, 0, 1], [0, 0, 1]]),
    "cells that do not sum to the items": form(2, 3, [[0, 0, 1], [1, 0, 1]]),
    "no class": form(0, 0, []),
    "too many classes": form(1025, 0, []),
    "a true class that is not the table's": form(2, 1, [[2, 0, 1]]),
    "a given class that is not the table's": form(2, 1, [[0, 2, 1]]),
    "a cell of two numbers": Buffer.from(head + field("cell", "0 1")),
    "a cell of four numbers": Buffer.from(head + field("cell", "0 0 1 1")),
    "a count with a zero before it": form(2, 1, [[0, 0, "01"]]),
    "a count with a sign": form(2, 1, [[0, 0, "+1"]]),
    "items past 64 bits": form(1, TOP + 1n, [[0, 0, TOP + 1n]]),
    "cells that sum past 64 bits": form(2, 0, [[0, 0, TOP], [0, 1, 1]]),
    "another record": Buffer.from(good.toString().replace("score-confusion", "score-confusiom")),
    "bytes after the end": Buffer.concat([good, Buffer.from("\n")]),
    "a field after the cells": Buffer.concat([good, Buffer.from(field("items", "2"))]),
    "half of it": good.subarray(0, good.length >> 1),
    "the fields in another order": Buffer.from(field("record", "score-confusion") + field("items", "0") + field("classes", "2")),
  };
  for (const [name, data] of Object.entries(bad)) {
    assert.throws(() => Confusion.read(data), refused("OutsideDomain", READ), name);
  }
});

test("measure.score.checkConfusion: every forged table is refused and the true one passes", () => {
  const truth = [0, 0, 0, 1, 1, 1, 2, 2], given = [0, 0, 1, 1, 1, 1, 0, 1];
  const real = confusion(truth, given, 3);
  assert.equal(checkConfusion(truth, given, real), true);
  assert.equal(checkConfusion(truth, given, Confusion.read(real.bytes())), true);
  // A table of more classes with the same cells is the table of the same arrays.
  assert.equal(checkConfusion(truth, given, table(4, [[0, 0, 2], [0, 1, 1], [1, 1, 3], [2, 0, 1], [2, 1, 1]])), true);
  const forged = {
    "one cell higher and another lower": table(3, [[0, 0, 3], [1, 1, 3], [2, 0, 1], [2, 1, 1]]),
    "the transposed input": confusion(given, truth, 3),
    "one item more": table(3, [[0, 0, 2], [0, 1, 1], [1, 1, 4], [2, 0, 1], [2, 1, 1]]),
    "one item fewer": table(3, [[0, 0, 2], [0, 1, 1], [1, 1, 2], [2, 0, 1], [2, 1, 1]]),
    "another input of the same size": confusion(Array(8).fill(0), Array(8).fill(0), 3),
    "the empty table": new Confusion(3),
    "classes not above every label": table(2, [[0, 0, 3], [0, 1, 1], [1, 1, 3], [1, 0, 1]]),
  };
  for (const [name, claim] of Object.entries(forged)) assert.equal(checkConfusion(truth, given, claim), false, name);
  assert.equal(checkConfusion([], [], new Confusion(1)), true);
  assert.equal(checkConfusion([], [], real), false);
  const most = table(2, [[0, 0, TOP]]);
  assert.equal(checkConfusion([0], [0], most), false);
  assert.equal(most.items, TOP);
});

test("measure.score: a step is refused over its common multiple where the reduced sum would fit", () => {
  const p = 1048573n, qs = [2199023255531n, 2199023255521n, 2199023255497n], us = [1n, 1n, 672147n];
  const cells = [];
  for (let c = 0; c < 3; c++) cells.push([c, c, us[c]], [(c + 1) % 3, c, p * qs[c] - us[c]]);
  const t = table(3, cells);
  assert.deepEqual([0, 1, 2].map((c) => t.class(c).precision), us.map((u, c) => text(frac(u, p * qs[c]))));
  // The exact sum is N/(q0 q1 q2), below 2^127; its last step is taken over p q0 q1 q2, past it.
  assert.ok(qs[0] * qs[1] * qs[2] < 2n ** 127n && p * qs[0] * qs[1] * qs[2] > 2n ** 127n);
  assert.throws(() => t.meanPrecision(), refused("Overflow", MEAN));
});

// --- pairs in order ------------------------------------------------------------------------------------------------

const PAIRS = "pairs in order", PAIRS_READ = "pairs in order read from bytes";
const counted = (p) => [p.greater, p.tied, p.less, p.high, p.low];
const pairsField = (name, value) => field(name, `${value}`);
const pairsForm = (h, l, g, t, s) =>
  pairsField("record", "score-pairs-in-order") + pairsField("high", h) + pairsField("low", l)
  + pairsField("greater", g) + pairsField("tied", t) + pairsField("less", s);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const enc = (t) => new TextEncoder().encode(t);
const cmp = (a, b) => { const [p, q] = parse(String(a)), [r, s] = parse(String(b)); return p * s < r * q ? -1 : p * s > r * q ? 1 : 0; };
function byPairs(high, low) {
  let g = 0, t = 0, s = 0;
  for (const h of high) for (const l of low) { const c = cmp(h, l); if (c > 0) g++; else if (c === 0) t++; else s++; }
  return [g, t, s];
}

test("measure.score.pairsInOrder: the worked pairs, their bytes and their digest", () => {
  const cases = [[[3, 5, 5, 9], [1, 5, 7], [6, 2, 4], "7/12"], [[2, 3], [1, 1, 0], [6, 0, 0], "1"],
    [[0], [1, 2], [0, 0, 2], "0"], [[4, 4], [4, 4, 4], [0, 6, 0], "1/2"], [[], [1, 2], [0, 0, 0], undefined],
    [[], [], [0, 0, 0], undefined], [[1, 2, 3, 4], [1, 2, 3, 4], [6, 4, 6], "1/2"],
    [[2n ** 127n - 1n, -(2n ** 127n)], [-(2n ** 127n), 2n ** 127n - 1n, 0], [2, 2, 2], "1/2"],
    [["1/2"], ["1/3", "1/2", "2/3"], [1, 1, 1], "1/2"]];
  for (const [high, low, [g, t, s], share] of cases) {
    const p = pairsInOrder(high, low);
    assert.deepEqual(counted(p), [`${g}`, `${t}`, `${s}`, high.length, low.length]);
    assert.equal(p.twice, `${2 * g + t}`);
    assert.equal(p.share, share);
    const bytes = enc(pairsForm(high.length, low.length, g, t, s));
    assert.deepEqual(p.bytes(), bytes);
    assert.equal(p.digest(), sha(bytes));
    assert.ok(PairsInOrder.read(p.bytes()).equals(p));
    assert.equal(checkPairs(high, low, p, high.length * low.length), true);
  }
  assert.equal(new PairsInOrder(6, 2, 4, 4, 3).digest(), "28dabb998986d3577a03733f5544503b688add22a78e7eb8bfd243a23ed27b97");
  assert.ok(new PairsInOrder("6", 2n, 4, 4n, 3).equals(new PairsInOrder(6, 2, 4, 4, 3)));
});

test("measure.score.pairsInOrder: Mann and Whitney's example of page 60 and their Table I for n = m from 3 to 6", () => {
  const p = pairsInOrder([1, 2, 3, 4, 5, 7], [6, 8, 9, 10, 11, 12]);
  assert.deepEqual([p.greater, p.tied, p.share], ["1", "0", "1/36"]);
  assert.equal(pairsInOrder([1, 2, 3, 4, 5, 6], [7, 8, 9, 10, 11, 12]).greater, "0");
  const printed = { 3: [50, 100, 200, 350, 500, 650], 4: [14, 29, 57, 100, 171, 243, 343, 443, 557],
    5: [4, 8, 16, 28, 48, 75, 111, 155, 210, 274, 345, 421, 500, 579],
    6: [1, 2, 4, 8, 13, 21, 32, 47, 66, 90, 120, 155, 197, 242, 294, 350, 409, 469, 531] };
  for (const [key, column] of Object.entries(printed)) {
    const n = Number(key), us = [];
    for (let mask = 0; mask < 1 << (2 * n); mask++) {
      const xs = [], ys = [];
      for (let place = 0; place < 2 * n; place++) (mask & (1 << place) ? xs : ys).push(place);
      if (xs.length === n) us.push(Number(pairsInOrder(xs, ys).greater));
    }
    column.forEach((figure, u) => {
      const atMost = BigInt(us.filter((x) => x <= u).length), total = BigInt(us.length);
      // |atMost/total - figure/1000| <= 1/2000, in whole numbers.
      const off = 2000n * atMost - 2n * BigInt(figure) * total;
      assert.ok(off <= total && off >= -total, `n = m = ${n}, U = ${u}`);
    });
  }
});

test("measure.score.pairsInOrder: the laws on every small input", () => {
  const lists = [[]];
  for (let n = 1; n <= 3; n++) for (let code = 0; code < 3 ** n; code++) {
    const list = [];
    for (let i = 0, c = code; i < n; i++, c = Math.floor(c / 3)) list.push(c % 3);
    lists.push(list);
  }
  assert.equal(lists.length, 40);
  for (const high of lists) for (const low of lists) {
    const p = pairsInOrder(high, low), [g, t, s] = byPairs(high, low), [h, w] = [high.length, low.length];
    assert.deepEqual(counted(p), [`${g}`, `${t}`, `${s}`, h, w]);
    assert.equal(g + t + s, h * w);
    assert.equal(p.twice, `${2 * g + t}`);
    assert.equal(p.share, h * w ? q(2 * g + t, 2 * h * w) : undefined);
    const back = pairsInOrder(low, high);
    assert.deepEqual(counted(back), [`${s}`, `${t}`, `${g}`, w, h]);
    if (h * w) assert.equal(text(plus(parse(p.share), parse(back.share))), "1");
    const shifted = pairsInOrder(high.map((x) => `${3 * x - 7}/3`), low.map((x) => `${3 * x - 7}/3`));
    assert.ok(shifted.equals(p));
    assert.ok(pairsInOrder(high.map((x) => 2 * x), low.map((x) => 2 * x)).equals(p));
    assert.deepEqual(counted(pairsInOrder(high.map((x) => -x), low.map((x) => -x))), [`${s}`, `${t}`, `${g}`, h, w]);
    assert.ok(PairsInOrder.read(p.bytes()).equals(p));
    assert.equal(checkPairs(high, low, p, h * w), true);
    for (const [a, b, c] of [[g + 1, t, s - 1], [g - 1, t + 1, s], [g, t + 1, s - 1], [s, t, g]]) {
      if (Math.min(a, b, c) < 0) continue;
      const claim = new PairsInOrder(a, b, c, h, w);
      assert.equal(checkPairs(high, low, claim, h * w), claim.equals(p));
    }
  }
});

test("measure.score.PairsFold: cut anywhere, merged, by count; counts past 2^32, 2^53 and 2^64", () => {
  const stream = [[true, 3], [false, 1], [true, 5], [false, 5], [true, 5], [false, 7], [true, 9], [false, "5"]];
  const foldOf = (items) => {
    const f = new PairsFold();
    for (const [high, score] of items) high ? f.addHigh(score) : f.addLow(score);
    return f;
  };
  const whole = foldOf(stream);
  for (let cut = 0; cut <= stream.length; cut++) {
    const left = foldOf(stream.slice(0, cut)), right = foldOf(stream.slice(cut));
    left.merge(right);
    assert.ok(left.equals(whole));
    right.merge(foldOf(stream.slice(0, cut)));
    assert.ok(right.equals(whole));
  }
  assert.deepEqual(counted(whole.result()), ["7", "4", "5", 4, 4]);
  assert.equal(whole.scores, 5);
  const byOne = new PairsFold(), byCount = new PairsFold();
  for (let i = 0; i < 5; i++) { byOne.addHigh("2/3"); byOne.addLow("1/3"); }
  byCount.addHighCount("2/3", 5);
  byCount.addLowCount("1/3", 5n);
  byCount.addHighCount(9, 0);
  byCount.addLowCount(-9, 0n);
  assert.ok(byOne.equals(byCount));
  assert.equal(byCount.scores, 2);
  // A side past 2^32 is a number, past 2^53 a BigInt; WebAssembly's word of 32 bits holds neither.
  const big = new PairsFold();
  big.addHighCount(1, 2 ** 33);
  assert.equal(big.high, 2 ** 33);
  big.addLowCount(0, 2n ** 60n);
  assert.equal(big.low, 2n ** 60n);
  assert.deepEqual(counted(big.result()), [`${2n ** 93n}`, "0", "0", 2 ** 33, 2n ** 60n]);
  const most = new PairsFold();
  most.addHighCount(1, 2n ** 63n - 1n);
  most.addLowCount(0, 2n ** 63n);
  const p = most.result();
  assert.deepEqual(counted(p), [`${2n ** 126n - 2n ** 63n}`, "0", "0", 2n ** 63n - 1n, 2n ** 63n]);
  assert.deepEqual([p.twice, p.share], [`${2n ** 127n - 2n ** 64n}`, "1"]);
  assert.ok(PairsInOrder.read(p.bytes()).equals(p));
  most.addHigh(1);
  assert.throws(() => most.result(), refused("Overflow", PAIRS));
});

test("measure.score.pairsInOrder: every refusal by its name", () => {
  const full = new PairsFold();
  for (let i = 0; i < 65536; i++) full.addHigh(i);
  assert.equal(full.scores, 65536);
  for (const call of [() => full.addHigh(65536), () => full.addLow(65536), () => full.addHighCount(65536, TOP),
    () => full.addLowCount("1/2", 1)]) assert.throws(call, refused("OutsideDomain", PAIRS));
  const other = new PairsFold();
  other.addLow(-1);
  assert.throws(() => full.merge(other), refused("OutsideDomain", PAIRS));
  assert.deepEqual([full.scores, full.high, full.low], [65536, 65536, 0]);
  assert.equal(pairsInOrder(Array.from({ length: 65536 }, (_, i) => i), [0]).tied, "1");
  assert.throws(() => pairsInOrder(Array.from({ length: 65536 }, (_, i) => i), [65536]), refused("OutsideDomain", PAIRS));
  const fold = new PairsFold();
  fold.addHighCount(1, TOP);
  fold.addLowCount(1, TOP);
  for (const call of [() => fold.addHigh(1), () => fold.addLow(2), () => fold.addHighCount(3, 1), () => fold.result()]) {
    assert.throws(call, refused("Overflow", PAIRS));
  }
  assert.deepEqual([fold.high, fold.low, fold.scores], [TOP, TOP, 1]);
  assert.throws(() => new PairsInOrder(0, 0, 0, 2n ** 63n, 2n ** 63n), refused("Overflow", PAIRS));
  for (const c of [[1, 0, 0, 1, 2], [0, 0, 3, 1, 2], [`${2n ** 128n - 1n}`, 2, 0, 1, 1]]) {
    assert.throws(() => new PairsInOrder(...c), refused("OutsideDomain", PAIRS));
  }
  const claim = pairsInOrder([1, 2], [1, 2]);
  assert.throws(() => checkPairs([1, 2], [1, 2], claim, 3), (e) => e.name === "BudgetSpent" && e.budget === 3);
  assert.equal(checkPairs([1, 2], [1, 2], claim, 4), true);
  assert.equal(checkPairs([], [], pairsInOrder([], []), 0), true);
  assert.throws(() => checkPairs([], [], claim, 2 ** 32), refused("Overflow"));
  // A float score is refused as inexact, wherever a score is taken.
  for (const call of [() => fold.addHigh(0.5), () => fold.addLow(0.5), () => fold.addHighCount(0.5, 1),
    () => fold.addLowCount(0.5, 1), () => pairsInOrder([0.5], []), () => pairsInOrder([], [2 ** 60]),
    () => checkPairs([0.5], [], claim, 0)]) assert.throws(call, refused("InexactRefused"));
  for (const [value, name] of NOT_COUNTS) {
    assert.throws(() => fold.addHighCount(1, value), refused(name, "a count"));
    assert.throws(() => new PairsInOrder(0, 0, 0, value, 0), refused(name, "a count"));
  }
  assert.throws(() => pairsInOrder("12", []), refused("OutsideDomain"));
  // Bytes that do not read back.
  const good = pairsForm(1, 2, 1, 0, 1);
  assert.ok(PairsInOrder.read(enc(good)).equals(new PairsInOrder(1, 0, 1, 1, 2)));
  for (const bad of ["", "not fields", field("record", "score-confusion"), pairsForm(1, 2, 1, 0, 0),
    pairsForm("01", 2, 1, 0, 1), pairsForm(`${2n ** 64n}`, 0, 0, 0, 0), pairsForm(`${2n ** 63n}`, `${2n ** 63n}`, 0, 0, 0),
    good + pairsField("more", 1), good.slice(0, -1)]) {
    assert.throws(() => PairsInOrder.read(enc(bad)), refused("OutsideDomain", PAIRS_READ));
  }
});
