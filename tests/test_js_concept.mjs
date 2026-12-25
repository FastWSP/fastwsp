// make.concept from Node, against the packed npm package: the closed sets of a table of objects and attributes in
// one order, and the fewest rules that hold in it; sets as frozen arrays of members, each refusal by its name.
import assert from "node:assert/strict";
import { test } from "node:test";
import { make } from "@fastwsp/fastwsp";

const { Basis, Context, Listing, concepts, implications, nextIntent, verifyBasis, verifyListing } = make.concept;
const TOP = 2n ** 127n - 1n, LOW = -(2n ** 127n);
const refused = (name) => (e) => e instanceof Error && e.name === name;
// What is not a count, with the refusal the reader of a whole number gives it.
const NOT_COUNTS = [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], ["1", "OutsideDomain"],
  [2n ** 64n, "Overflow"], [TOP, "Overflow"], [LOW, "OutsideDomain"]];
const MAX_LISTED = 65536, MAX_RULES = 65536;
const NINE = [5, [[0, 1, 4], [0, 2], [1, 2, 3], [0, 1, 2, 4], [3]]];

test("make.concept: the five by five table, its closed sets, its base and their digests", () => {
  const c = new Context(...NINE);
  assert.deepEqual([c.objects, c.attributes], [5, 5]);
  assert.equal(c.digest(), "0eae327140695e3b2c23f6521b6d975385d41fb86f684bdc3ecdb15c05c89c7c");
  assert.equal(c.bytes().length, 85);
  const all = concepts(c, undefined, MAX_LISTED);
  assert.ok(all instanceof Listing);
  assert.deepEqual(all.intents, [[], [3], [2], [1], [1, 2], [1, 2, 3], [0], [0, 2], [0, 1, 4], [0, 1, 2, 4],
    [0, 1, 2, 3, 4]]);
  assert.ok(Object.isFrozen(all.intents) && Object.isFrozen(all.intents[0]));
  assert.ok(all.whole && all.ended);
  assert.equal(all.length, 11);
  assert.equal(all.after, undefined);
  assert.equal(all.digest(), "64a38b6c26dd0efe17480a9b8cafe055ff1591b9eff0d773462f81f6a24979fb");
  assert.deepEqual(verifyListing(c, all), []);
  assert.throws(() => implications(c, 15), refused("BudgetSpent"));
  const base = implications(c, 16);
  assert.ok(base instanceof Basis);
  assert.deepEqual(base.rules, [[[4], [0, 1]], [[2, 3], [1]], [[1, 3], [2]], [[0, 3], [1, 2, 4]], [[0, 1], [4]]]);
  assert.equal(base.length, 5);
  assert.equal(base.attributes, 5);
  assert.equal(base.digest(), "1273ae03d3ccb4f2f3edabaf38424608237ffb5a8a7f5abc83c4522ab3f83e1f");
  assert.equal(base.bytes().length, 131);
  assert.deepEqual(base.closure([0, 3]), [0, 1, 2, 3, 4]);
  assert.deepEqual(c.closure([2, 4]), [0, 1, 2, 4]);
  assert.deepEqual(verifyBasis(c, all, base), []);
});

test("make.concept: the next closed set, a part of a listing and going on from it", () => {
  const c = new Context(...NINE);
  assert.deepEqual(nextIntent(c, [1]), [1, 2]);
  assert.deepEqual(nextIntent(c, [4]), [3]);
  assert.deepEqual(nextIntent(c, [0, 3]), [0, 2]);
  assert.equal(nextIntent(c, [0, 1, 2, 3, 4]), undefined);
  assert.deepEqual(nextIntent(c, undefined), []);
  assert.deepEqual(nextIntent(c, null), []);
  const four = concepts(c, null, 4);
  assert.equal(four.digest(), "65dbeb3d798d985e510d6b37fb74f912bf22e1f4090c4250b5204fa31ed83506");
  assert.deepEqual(four.last, [1]);
  assert.ok(!four.ended);
  const part = concepts(c, [2], 2);
  assert.equal(part.text(), "concept-listing\nattributes 5\nafter 2\nintent 1\nintent 1 2\n");
  assert.deepEqual(part.after, [2]);
  const empty = concepts(c, undefined, 0);
  assert.equal(empty.text(), "concept-listing\nattributes 5\nafter start\n");
  assert.equal(empty.last, undefined);
  for (let j = 0; j < 12; j++) {
    const a = concepts(c, undefined, j);
    const b = concepts(c, a.last, 12 - j);
    assert.deepEqual([...a.intents, ...b.intents], concepts(c, undefined, 12).intents);
  }
  assert.deepEqual(c.extent([1]), [0, 2, 3]);
  assert.deepEqual(c.intent([0, 3]), [0, 1, 4]);
  assert.deepEqual(c.intent([]), [0, 1, 2, 3, 4]);
  assert.deepEqual(c.row(4), [3]);
  assert.equal(c.row(5), undefined);
  assert.equal(c.text().split("\n")[0], "concept-context");
});

test("make.concept: the table of Guigues and Duquenne, page 8, has their six minimal nodes", () => {
  const c = new Context(5, [[0, 1], [1, 2, 3], [3, 4], [2], [0, 2], [0, 1, 2, 3, 4]]);
  const all = concepts(c, undefined, 100);
  assert.equal(all.length, 10);
  const base = implications(c, 2 ** 32 - 1);
  const premises = base.rules.map(([p]) => p.join(" ")).sort();
  assert.deepEqual(premises, ["0 3", "1 2", "1 2 3 4", "1 3", "2 3", "4"]);
  assert.deepEqual(verifyBasis(c, all, base), []);
});

test("make.concept: the extremes, no object, no attribute, one of each, and wide tables", () => {
  const none = new Context(3, []);
  assert.equal(none.text(), "concept-context\nobjects 0\nattributes 3\n");
  assert.deepEqual(concepts(none, undefined, 9).intents, [[0, 1, 2]]);
  assert.equal(implications(none, 2).text(), "concept-basis\nattributes 3\npremise none\ngives 0 1 2\n");
  const zero = new Context(0, [[], []]);
  const l = concepts(zero, undefined, 9);
  assert.ok(l.whole);
  assert.equal(l.digest(), "7d808191a2fb334602e5f0bf166da85a55ef5c4f17cbf42fecee1b25c9768f57");
  assert.equal(implications(zero, 1).length, 0);
  assert.throws(() => implications(zero, 0), refused("BudgetSpent"));
  assert.deepEqual(implications(new Context(1, [[0]]), 2).rules, [[[], [0]]]);
  assert.deepEqual(concepts(new Context(1, [[]]), undefined, 5).intents, [[], [0]]);
  const wide = new Context(130, [[0, 64, 129], [64, 65, 129]]);
  const base = implications(wide, 132);
  assert.equal(base.length, 128);
  assert.equal(base.digest(), "9eb6fdebf83541f451d0c0068e27f7bde5c51a6300687ad3c212a538d912d651");
  const widest = new Context(1024, [[0, 1023], [1, 1023], [0, 1, 2]]);
  assert.equal(concepts(widest, undefined, 100).length, 8);
  assert.equal(new Context(1024, Array(4096).fill([])).objects, 4096);
  assert.equal(new Context(0, Array(65536).fill([])).objects, 65536);
});

test("make.concept: the longest listing, and one more", () => {
  // g with every attribute but g: all 2^m sets are closed; at 16 the whole listing is the longest there can be.
  const allBut = (m) => new Context(m, Array.from({ length: m }, (_, g) => [...Array(m).keys()].filter((a) => a !== g)));
  let c = allBut(16);
  const whole = concepts(c, undefined, MAX_LISTED);
  assert.equal(whole.length, MAX_LISTED);
  assert.ok(whole.whole);
  assert.deepEqual(verifyListing(c, whole), []);
  assert.throws(() => concepts(c, undefined, MAX_LISTED + 1), refused("OutsideDomain"));
  c = allBut(17);
  const part = concepts(c, undefined, MAX_LISTED);
  assert.equal(part.length, MAX_LISTED);
  assert.ok(!part.ended);
  assert.deepEqual(part.last, [...Array(17).keys()].slice(1));
  assert.deepEqual(verifyListing(c, part), []);
  // Its sets as premises, each giving attribute 0: a list of exactly the most rules a base may hold.
  assert.equal(new Basis(17, part.intents.map((p) => [p, [0]])).length, MAX_RULES);
  const rest = concepts(c, part.last, MAX_LISTED);
  assert.equal(rest.length, MAX_LISTED);
  assert.ok(rest.ended);
  assert.deepEqual(verifyListing(c, rest), []);
});

test("make.concept: forged values are reasons, true ones pass", () => {
  const c = new Context(...NINE);
  const sets = concepts(c, undefined, MAX_LISTED).intents;
  assert.deepEqual(verifyListing(c, new Listing(5, undefined, sets)), []);
  assert.notDeepEqual(verifyListing(c, new Listing(5, null, sets.filter((_, k) => k !== 3))), []);
  assert.deepEqual(verifyListing(c, new Listing(5, null, sets.slice(0, -1))), []);
  assert.notDeepEqual(verifyListing(c, new Listing(5, [2], [[1, 2]])), []);
  const rules = implications(c, 16).rules;
  const all = concepts(c, undefined, MAX_LISTED);
  assert.deepEqual(verifyBasis(c, all, new Basis(5, rules)), []);
  assert.notDeepEqual(verifyBasis(c, all, new Basis(5, rules.slice(1))), []);
  assert.equal(verifyBasis(c, concepts(c, undefined, 4), new Basis(5, rules)).length, 1);
});

test("make.concept: every refusal by its name", () => {
  assert.throws(() => new Context(1025, []), refused("OutsideDomain"));
  assert.throws(() => new Context(0, Array(65537).fill([])), refused("OutsideDomain"));
  assert.throws(() => new Context(1024, Array(4097).fill([])), refused("OutsideDomain"));
  assert.throws(() => new Context(4, [[4]]), refused("OutsideDomain"));
  assert.throws(() => new Context(2 ** 32 - 1, [[0]]), refused("OutsideDomain"));
  assert.throws(() => new Context(3, [0]), refused("OutsideDomain"));
  for (const [bad, name] of NOT_COUNTS) {
    assert.throws(() => new Context(bad, []), refused(name), String(bad));
    assert.throws(() => new Context(3, [[bad]]), refused(name), String(bad));
  }
  const c = new Context(...NINE);
  for (const call of [() => c.extent([5]), () => c.closure([5]), () => nextIntent(c, [5]),
    () => concepts(c, [5], 1), () => c.intent([5]), () => implications(c, 16).closure([5])]) {
    assert.throws(call, refused("OutsideDomain"));
  }
  assert.throws(() => concepts(c, undefined, MAX_LISTED + 1), refused("OutsideDomain"));
  assert.throws(() => concepts(c, undefined, 2n ** 64n - 1n), refused("Overflow"));
  assert.throws(() => implications(c, 0), refused("BudgetSpent"));
  assert.throws(() => implications(c, 2 ** 32), refused("Overflow"));
  assert.throws(() => implications(c, 2n ** 64n - 1n), refused("Overflow"));
  assert.equal(implications(c, 2 ** 32 - 1).length, 5);
  for (const [bad, name] of NOT_COUNTS) {
    assert.throws(() => concepts(c, undefined, bad), refused(name), String(bad));
    assert.throws(() => implications(c, bad), refused(name), String(bad));
    assert.throws(() => c.row(bad), refused(name), String(bad));
  }
  assert.throws(() => new Listing(1025, undefined, []), refused("OutsideDomain"));
  assert.throws(() => new Listing(0, undefined, Array(MAX_LISTED + 1).fill([])), refused("OutsideDomain"));
  assert.throws(() => new Listing(3, undefined, [[1], [2]]), refused("OutsideDomain"));
  assert.throws(() => new Listing(3, [0], [[1]]), refused("OutsideDomain"));
  assert.throws(() => new Listing(4, [4], []), refused("OutsideDomain"));
  assert.throws(() => new Basis(1025, []), refused("OutsideDomain"));
  assert.throws(() => new Basis(2, Array(MAX_RULES + 1).fill([[0], [1]])), refused("OutsideDomain"));
  for (const rules of [[[[0], []]], [[[0], [0, 1]]], [[[0], [1]], [[0], [1]]], [[[0], [1]], [[1], [0]]], [[[0]]]]) {
    assert.throws(() => new Basis(2, rules), refused("OutsideDomain"), JSON.stringify(rules));
  }
  const base = new Basis(2, [[[1], [0]], [[0], [1]]]);
  assert.deepEqual(base.closure([1]), [0, 1]);
});
