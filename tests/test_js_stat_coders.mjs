// measure.stat from Node, against the packed npm package: how far many coders agree beyond chance, one distribution
// for all (ManyCoders, ManyCodersFold, manyCoders, verifyManyCoders); the bytes and digests are the ones Rust and
// Python give, a count is a number while it is safe and a BigInt past it, a fraction its text.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { measure } from "@fastwsp/fastwsp";

const { ManyCoders, ManyCodersFold, interCoder, manyCoders, verifyManyCoders } = measure.stat;
const refused = (name, words) => (e) => e.name === name && (words === undefined || e.message.includes(words));
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const U64 = 2n ** 64n - 1n;
const fields = (v) => [v.coders, v.items, [...v.counts], v.agreeing, v.observed, v.expected, v.pi];
const F6 = [[4, 0, 0], [2, 2, 0], [1, 1, 2], [0, 3, 1], [0, 0, 4]];
const F13 = [[1, 4, 0], [2, 0, 3], [0, 0, 5], [4, 0, 1], [3, 0, 2], [1, 4, 0], [5, 0, 0], [0, 4, 1], [1, 0, 4],
  [3, 0, 2]];

test("measure.stat.manyCoders: the worked numbers, their bytes and digests", () => {
  const f1 = manyCoders([[2, 1]], 3);
  assert.deepEqual(fields(f1), [3, 1, [2, 1], 2, "1/3", "5/9", "-1/2"]);
  const said = "record 11\nmany-coders\ncoders 1\n3\nitems 1\n1\ncounts 3\n2 1\nagreeing 1\n2\n" +
    "observed 3\n1/3\nexpected 3\n5/9\npi 4\n-1/2\n";
  assert.equal(new TextDecoder().decode(f1.bytes()), said);
  assert.equal(f1.bytes().length, 109);
  assert.equal(f1.digest(), "aa222e17fb7a5c131ea4cc5d87c68cd2b74a9de8b4e7ed2a8c2fbf8b433c1593");
  assert.equal(sha(f1.bytes()), f1.digest());
  assert.ok(Object.isFrozen(f1.counts));
  assert.deepEqual(verifyManyCoders([[2, 1]], 3, f1), []);
  assert.ok(Object.isFrozen(verifyManyCoders([[2, 1]], 3, f1)));
  const f2 = [...Array(10).fill([3, 0]), ...Array(20).fill([2, 1]), ...Array(20).fill([1, 2]), ...Array(50).fill([0, 3])];
  const v2 = manyCoders(f2, 3);
  assert.deepEqual(fields(v2), [3, 100, [90, 210], 440, "11/15", "29/50", "23/63"]);
  assert.equal(v2.digest(), "c0c7d290a1ee40f80d7cff000d9124202af79719e81bcef8bdd045b7d9bc6821");
  const f3 = manyCoders([[2, 0], [1, 1], [0, 2], [0, 2]], 2);
  assert.deepEqual(fields(f3), [2, 4, [3, 5], 6, "3/4", "17/32", "7/15"]);
  assert.equal(f3.digest(), "9b2068511cf191daab83883cfa751cc02b10e4692bae43fa79ad16409adf658b");
  const r = interCoder([0, 0, 1, 1], [0, 1, 1, 1], 2);
  assert.deepEqual([r.observed, r.scottExpected, r.scottPi], [f3.observed, f3.expected, f3.pi]);
  assert.deepEqual(fields(manyCoders([[4, 0], [0, 4], [0, 4]], 4)).slice(2), [[4, 8], 36, "1", "5/9", "1"]);
  const f6 = manyCoders(F6, 4);
  assert.deepEqual(fields(f6).slice(2), [[7, 6, 7], 36, "3/5", "67/200", "53/133"]);
  assert.equal(f6.digest(), "6ad83e6f6735dddfe3b910985241c0495e93e9527be19d3e3c283a5fa5c9efc4");
  assert.deepEqual(fields(manyCoders([[1, 1], [1, 1], [1, 1]], 2)).slice(2), [[3, 3], 0, "0", "1/2", "-1"]);
  assert.deepEqual(fields(manyCoders([[2, 1, 1], [2, 1, 1]], 4)).slice(2), [[4, 2, 2], 4, "1/6", "3/8", "-1/3"]);
  const f13 = manyCoders(F13, 5);
  assert.deepEqual(fields(f13).slice(2), [[20, 12, 18], 124, "31/50", "217/625", "341/816"]);
  assert.equal(f13.digest(), "7b90e9156ecac2fda98ade289a892e4a48aea4b867a2ee7797b2b09633029d8b");
  assert.throws(() => manyCoders([[3, 0], [3, 0]], 3), refused("OutsideDomain", "every judgement is in category 0"));
});

test("measure.stat.ManyCodersFold: the extremes of the pair bound, counts past 2^53 as BigInt", () => {
  const f9 = new ManyCodersFold(2, 2);
  f9.addCount([2, 0], 2n ** 62n);
  f9.addCount([0, 2], 2n ** 62n - 1n);
  const v9 = f9.result();
  assert.equal(v9.agreeing, 18446744073709551614n);
  assert.equal(v9.items, 2n ** 63n - 1n);
  assert.deepEqual([v9.observed, v9.pi], ["1", "1"]);
  assert.equal(v9.expected, "42535295865117307923698453892116250625/85070591730234615847396907784232501249");
  assert.throws(() => f9.add([2, 0]), refused("Overflow"));
  assert.equal(f9.items, 2n ** 63n - 1n);
  const f10 = new ManyCodersFold(2, 2);
  f10.addCount([2, 0], 2n ** 63n - 2n);
  f10.add([1, 1]);
  assert.equal(f10.result().pi, "-1/18446744073709551613");
  const c = 2 ** 32;
  const v11 = manyCoders([[c - 1, 1]], c);
  assert.equal(v11.agreeing, 18446744060824649730n);
  assert.deepEqual([v11.observed, v11.pi], ["2147483647/2147483648", "-1/4294967295"]);
  assert.throws(() => manyCoders([[c - 1, 1], [c, 0]], c), refused("Overflow"));
  assert.throws(() => new ManyCodersFold(2, c + 1), refused("Overflow"));
  assert.throws(() => new ManyCodersFold(2, U64), refused("Overflow"));
  const f12 = new ManyCodersFold(2, 3);
  f12.addCount([3, 0], 1537228672809129301n);
  f12.addCount([0, 3], 1537228672809129301n);
  assert.deepEqual([f12.result().expected, f12.result().pi], ["1/2", "1"]);
  assert.throws(() => f12.add([3, 0]), refused("Overflow"));
});

test("measure.stat.ManyCodersFold: added, counted, labelled and merged alike; a refused call adds nothing", () => {
  const whole = new ManyCodersFold(3, 4);
  for (const row of F6) whole.add(row);
  assert.ok(whole.result().equals(manyCoders(F6, 4)));
  const a = new ManyCodersFold(3, 4);
  const b = new ManyCodersFold(3, 4);
  for (const row of F6.slice(0, 2)) a.add(row);
  for (const row of F6.slice(2).reverse()) b.addLabels(row.flatMap((n, k) => Array(n).fill(k)).reverse());
  b.merge(a);
  assert.ok(b.equals(whole));
  assert.deepEqual([b.categories, b.coders, b.items, [...b.counts], b.agreeing], [3, 4, 5, [7, 6, 7], 36]);
  const f = new ManyCodersFold(2, 3);
  const g = new ManyCodersFold(2, 3);
  f.addCount([2, 1], 4);
  for (let i = 0; i < 4; i++) g.add([2, 1]);
  f.addCount([2, 1], 0);
  assert.ok(f.equals(g));
  for (const call of [() => f.add([2, 0]), () => f.add([2, 1, 0]), () => f.addLabels([0, 1]),
    () => f.addLabels([0, 1, 2]), () => f.merge(new ManyCodersFold(3, 3)), () => f.merge(new ManyCodersFold(2, 4))]) {
    assert.throws(call, refused("OutsideDomain"));
    assert.ok(f.equals(g));
  }
});

test("measure.stat.manyCoders: two coders are scott_pi, on every small pair of label lists", () => {
  for (const k of [1, 2, 3]) {
    for (const n of [1, 2, 3]) {
      const lists = [[]];
      for (let i = 0; i < n; i++) lists.splice(0, lists.length, ...lists.flatMap((l) => [...Array(k).keys()].map((x) => [...l, x])));
      for (const first of lists) {
        for (const second of lists) {
          const table = first.map((a, i) => [...Array(k).keys()].map((j) => (a === j) + (second[i] === j)));
          let r;
          try {
            r = interCoder(first, second, k);
          } catch {
            assert.throws(() => manyCoders(table, 2), refused("OutsideDomain"));
            continue;
          }
          const v = manyCoders(table, 2);
          assert.deepEqual([v.observed, v.expected, v.pi], [r.observed, r.scottExpected, r.scottPi]);
          assert.deepEqual(verifyManyCoders(table, 2, v), []);
        }
      }
    }
  }
});

test("measure.stat: the refusals, in their order, and the checker's are the method's", () => {
  assert.throws(() => new ManyCodersFold(0, 3), refused("OutsideDomain", "no categories"));
  assert.throws(() => new ManyCodersFold(2 ** 20 + 1, 3), refused("OutsideDomain", "1048577 categories"));
  assert.throws(() => new ManyCodersFold(2, 1), refused("OutsideDomain", "1 coder; at least two"));
  const three = new ManyCodersFold(2, 3);
  assert.throws(() => three.add([3]), refused("OutsideDomain", "a row of 1 for 2 categories"));
  assert.throws(() => new ManyCodersFold(1, 3).add([2, 1]), refused("OutsideDomain", "a row of 2 for 1 category"));
  assert.throws(() => three.add([2, 0]), refused("OutsideDomain", "judged 2 times by 3 coders"));
  assert.throws(() => three.add([1, 0]), refused("OutsideDomain", "an item judged 1 time by 3 coders:"));
  assert.throws(() => verifyManyCoders([[0, 1]], 3, manyCoders([[2, 1]], 3)),
    refused("OutsideDomain", "an item judged 1 time by 3 coders:"));
  assert.throws(() => three.add([U64, 1]), refused("OutsideDomain", "past 2^64"));
  assert.throws(() => three.addLabels([0, 0, 2]), refused("OutsideDomain", "the label 2 is past the 2 categories"));
  assert.throws(() => three.result(), refused("OutsideDomain", "no items"));
  assert.throws(() => manyCoders([], 3), refused("OutsideDomain", "no items"));
  assert.throws(() => new ManyCoders(3, 1, [], 1, "1", "1", "1"), refused("OutsideDomain"));
  assert.throws(() => new ManyCoders(1, 1, [2], 1, "1", "1", "1"), refused("OutsideDomain"));
  for (const bad of [1.5, -1, "3", null, true]) {
    assert.throws(() => new ManyCodersFold(2, bad), refused("OutsideDomain"));
    assert.throws(() => manyCoders([[bad, 1]], 2), refused("OutsideDomain"));
  }
  for (const bad of [2n ** 64n, 2n ** 127n - 1n]) {
    assert.throws(() => new ManyCodersFold(2, bad), refused("Overflow"));
    assert.throws(() => new ManyCodersFold(2, 2).addCount([2, 0], bad), refused("Overflow"));
  }
  assert.throws(() => new ManyCoders(3, 1, [2, 1], 2, 0.5, "5/9", "-1/2"), refused("InexactRefused"));
  const anyValue = manyCoders([[2, 1]], 3);
  for (const [t, c] of [[[], 3], [[[]], 3], [[[3, 0]], 1], [[[3, 0], [1, 1, 1]], 3], [[[3, 0], [2, 0]], 3],
    [[[3, 0], [3, 0]], 3], [[[2, 0]], U64], [[[2, 0], [2, 0]], 2n ** 33n], [[[1, 0], [1, 0]], 2 ** 32]]) {
    let m;
    let v;
    try { manyCoders(t, c); } catch (e) { m = e; }
    try { verifyManyCoders(t, c, anyValue); } catch (e) { v = e; }
    assert.ok(m && v);
    assert.deepEqual([v.name, v.message], [m.name, m.message]);
  }
});

test("measure.stat.verifyManyCoders: every forged field is found, the true value passes", () => {
  for (const [t, c] of [[[[2, 1]], 3], [F6, 4], [[[2, 0], [1, 1], [0, 2], [0, 2]], 2]]) {
    const v = manyCoders(t, c);
    const truth = fields(v);
    assert.ok(new ManyCoders(...truth).equals(v));
    assert.deepEqual(verifyManyCoders(t, c, new ManyCoders(...truth)), []);
    const forged = [
      [truth[0] + 1, ...truth.slice(1)],
      [truth[0], truth[1] + 1, ...truth.slice(2)],
      [truth[0], truth[1], truth[2].map((x) => x + 1), ...truth.slice(3)],
      [...truth.slice(0, 3), truth[3] + 1, ...truth.slice(4)],
      [...truth.slice(0, 4), "1/7", ...truth.slice(5)],
      [...truth.slice(0, 5), "1/7", truth[6]],
      [...truth.slice(0, 6), "1/7"],
    ];
    for (const f of forged) assert.notDeepEqual(verifyManyCoders(t, c, new ManyCoders(...f)), []);
  }
  const f6 = fields(manyCoders(F6, 4));
  assert.notDeepEqual(verifyManyCoders(F6, 4, new ManyCoders(f6[0], f6[1], [6, 7, 7], ...f6.slice(3))), []);
});
