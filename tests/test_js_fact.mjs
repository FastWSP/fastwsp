// ground.fact from Node, against the packed npm package: a set of typed statements over the numbers of a table of
// names (Store, a statement a frozen record), two such sets joined with nothing overwritten (merge), the findings
// with both witnesses, and the two checkers; the bytes and digests are the ones Rust and Python give.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Store, findingsBytes, findingsDigest, merge, verify, verifyMerge } = ground.fact;
const u8 = (text) => new TextEncoder().encode(text);
const T = new ground.scan.Names(["she", "his", "hers", "he"].map(u8), 64);
const TWO = new ground.scan.Names(["a", "b"].map(u8), 64);
const KINDS = ["agrees", "denied", "two_values"];
const MIN = "-170141183460469231731687303715884105728";
const MAX = "170141183460469231731687303715884105727";
const fact = (subject, relation, kind, value, denied, source, sureness) =>
  ({ subject, relation, kind, value, denied, source, sureness });
const F1 = fact(0, 1, "name", 2, false, 3, "1");
const F2 = fact(0, 1, "name", 3, false, 3, "1/2");
const F3 = fact(0, 1, "name", 2, true, 2, "3/4");
const F4 = fact(0, 1, "name", 2, false, 2, "1");
const refused = (name, operation) => (e) => e.name === name && (operation === undefined || e.operation === operation);
const built = (names, single, limit, facts) => {
  const s = new Store(names, single, limit);
  for (const f of facts) s.insert(f);
  return s;
};
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const E2 = "4083dd832dbb7a0891421b37d47e4fd8c335643451ce1b82eec8e58bc130fbb5";

function* orders(items) {
  if (items.length === 0) yield [];
  for (let i = 0; i < items.length; i++) {
    for (const rest of orders([...items.slice(0, i), ...items.slice(i + 1)])) yield [items[i], ...rest];
  }
}

test("ground.fact.Store: every order of arrival gives one form, the digest Rust and Python give", () => {
  const empty = new Store(T, [], 10);
  assert.deepEqual([empty.bytes().length, empty.digest(), empty.len(), empty.limit(), empty.namesCount()],
    [56, "87838414c1823c68219d8c9486fe4f3479288ac5464fa12fe54c653b7a29200b", 0, 10, 4]);
  assert.equal(empty.namesDigest(), T.digest());
  const digests = new Set();
  for (const order of orders([F1, F2, F3, F4])) digests.add(built(T, [1], 10, order).digest());
  assert.deepEqual([...digests], [E2]);
  const s = built(T, [1], 10, [F1, F2, F3, F4]);
  assert.equal(s.bytes().length, 416);
  assert.equal(sha(s.bytes()), E2);
  assert.deepEqual([0, 1, 2, 3, 4].map((i) => s.get(i)), [F4, F1, F3, F2, undefined]);
  assert.ok(Object.isFrozen(s.get(0)));
  assert.deepEqual([s.range(0, 1), s.range(1), s.range(0, 0)], [{ from: 0, to: 4 }, { from: 4, to: 4 }, { from: 0, to: 0 }]);
  assert.deepEqual([s.contains(F3), s.contains({ ...F3, sureness: "1/2" })], [true, false]);
  assert.deepEqual(s.single(), Uint32Array.from([1]));
  assert.ok(Store.read(s.bytes(), T, 10).equals(s));
  assert.equal(new Store(T, [], 10).insert(F1), true);
});

test("ground.fact.Store: findings with both witnesses, counted and listed in pages", () => {
  const s = built(T, [1], 10, [F1, F2, F3, F4]);
  assert.deepEqual(KINDS.map((k) => s.count(k)), [1, 2, 2]);
  assert.deepEqual(s.findings("agrees", 0, 9), [{ found: "agrees", first: F4, second: F1 }]);
  assert.deepEqual(s.findings("denied", 0, 1), [{ found: "denied", first: F4, second: F3 }]);
  assert.deepEqual(s.findings("denied", 1, 1), [{ found: "denied", first: F1, second: F3 }]);
  assert.deepEqual([s.findings("denied", 2, 9), s.findings("denied", 2n ** 64n - 1n, 1 << 16), s.findings("two_values", 0, 0)],
    [[], [], []]);
  assert.throws(() => s.findings("denied", 0, (1 << 16) + 1), refused("OutsideDomain", "a store of statements"));
  assert.throws(() => s.count("agree"), refused("OutsideDomain"));
});

test("ground.fact.Store: the extremes of a whole value and of every number crossing", () => {
  const x = [fact(3, 3, "whole", MIN, true, 0, "0"), fact(3, 3, "whole", MAX, false, 0, "1"),
    fact(3, 3, "whole", "0", false, 0, `1/${MAX}`), fact(3, 3, "name", 3, false, 0, `${BigInt(MAX) - 1n}/${MAX}`),
    fact(3, 3, "whole", "-1", false, 0, "1")];
  const s = built(T, [3], 10, x);
  assert.deepEqual([s.bytes().length, s.digest()], [504, "5e1167f39aa84b0d3621811f52d04531a925c503a36ddc32613b14d57f1ce1af"]);
  assert.deepEqual([0, 1, 2, 3, 4].map((i) => s.get(i)), [x[3], x[0], x[4], x[2], x[1]]);
  assert.deepEqual(KINDS.map((k) => s.count(k)), [0, 0, 6]);
  const t = new Store(T, [], 10);
  assert.equal(t.insert(fact(0, 0, "whole", BigInt(MIN), false, 0, "1")), true);
  assert.equal(t.insert(fact(0, 0, "whole", -(2 ** 53) + 1, false, 0, 1)), true);
  assert.equal(t.get(0).value, MIN);
  for (const v of [BigInt(MIN) - 1n, BigInt(MAX) + 1n, `${BigInt(MAX) + 1n}`]) {
    assert.throws(() => t.insert(fact(0, 0, "whole", v, false, 0, "1")), refused("Overflow"));
  }
  for (const v of [0.5, 2 ** 60]) assert.throws(() => t.insert(fact(0, 0, "whole", v, false, 0, "1")), refused("InexactRefused"));
  assert.throws(() => t.insert(fact(0, 0, "whole", "1/2", false, 0, "1")), refused("OutsideDomain", "a statement"));
  assert.throws(() => t.insert(fact(0, 0, "whole", 0, false, 0, 0.5)), refused("InexactRefused"));
  assert.throws(() => t.insert(fact(0, 0, "whole", 0, false, 0, "3/2")), refused("OutsideDomain", "a statement"));
  for (const bad of [-1, 2 ** 32, 2n ** 64n, BigInt(MIN), BigInt(MAX)]) {
    for (const at of ["subject", "relation", "source"]) assert.throws(() => t.insert({ ...F1, [at]: bad }), (e) => e instanceof Error);
    assert.throws(() => t.insert({ ...F1, value: bad }), (e) => e instanceof Error);
    assert.throws(() => new Store(T, [], bad), (e) => e instanceof Error);
    assert.throws(() => new Store(T, [bad], 10), (e) => e instanceof Error);
    assert.throws(() => s.findings("denied", 0, bad), (e) => e instanceof Error);
    assert.throws(() => Store.read(s.bytes(), T, bad), (e) => e instanceof Error);
    assert.throws(() => verify(s, "denied", [], bad), (e) => e instanceof Error);
    assert.throws(() => s.range(bad), (e) => e instanceof Error);
  }
  assert.equal(s.get(2 ** 32 - 1), undefined);
  assert.throws(() => s.get(-1), refused("OutsideDomain"));
  assert.throws(() => s.findings("denied", -1, 9), refused("OutsideDomain"));
  assert.throws(() => s.findings("denied", 2n ** 64n, 9), refused("Overflow"));
  for (const bad of [{ ...F1, kind: "text" }, { ...F1, denied: 1 }, "no record", null]) {
    assert.throws(() => t.insert(bad), refused("OutsideDomain"));
  }
  assert.throws(() => new Store(T, [], (1 << 22) + 1), refused("OutsideDomain", "a store of statements"));
  assert.equal(new Store(T, [], 1 << 22).limit(), 1 << 22);
  const one = new Store(T, [], 1);
  assert.deepEqual([one.insert(F1), one.insert(F1)], [true, false]);
  assert.throws(() => one.insert(F2), refused("OutsideDomain", "a store of statements"));
  assert.equal(one.len(), 1);
});

test("ground.fact.merge: commutative, associative, idempotent, nothing overwritten", () => {
  const a = built(T, [1], 10, [F1, F2]);
  const b = built(T, [], 10, [F3, F4]);
  assert.deepEqual([a.digest(), b.digest()], ["cb59ee8940595aff40b5c53d0042de060d92d8ce5bb1fe1960f3368c56f37afc",
    "5f65dc3c8ebe4d562e7ea8f00d3d1e866e957d7d52ca59f909d3acfeffe7536f"]);
  const m = merge(a, b);
  assert.deepEqual([m.digest(), merge(b, a).digest(), merge(a, a).digest()], [E2, E2, a.digest()]);
  const c = built(T, [3], 4, [fact(2, 0, "whole", MIN, false, 1, "1/3")]);
  assert.equal(merge(merge(a, b), c).digest(), merge(a, merge(b, c)).digest());
  assert.deepEqual(verifyMerge(a, b, m), []);
  assert.notDeepEqual(verifyMerge(a, b, a), []);
  assert.notDeepEqual(verifyMerge(a, b, built(T, [1], 10, [F1, F2, F3, { ...F4, sureness: "1/2" }])), []);
  assert.throws(() => merge(new Store(TWO, [], 1), new Store(T, [], 1)), refused("OutsideDomain", "a merge of statements"));
  assert.throws(() => merge(built(T, [], 1, [F1]), built(T, [], 1, [F2])), refused("OutsideDomain", "a merge of statements"));
});

test("ground.fact.verify: the true list passes, every forged one is refused", () => {
  const all = [];
  for (const value of [0, 1]) for (const denied of [false, true]) for (const source of [0, 1]) {
    all.push(fact(0, 0, "name", value, denied, source, "1"));
  }
  const s = built(TWO, [0], 16, all);
  const other = built(TWO, [0], 16, [...all].reverse());
  for (const k of KINDS) {
    const truth = s.findings(k, 0, 99);
    assert.ok(truth.length > 0, k);
    assert.deepEqual([verify(s, k, truth, 1 << 20), verify(other, k, truth, 1 << 20)], [[], []]);
    assert.equal(findingsDigest(truth), sha(findingsBytes(truth)));
    assert.equal(findingsBytes(truth).length, 16 + 184 * truth.length);
    const forged = [];
    for (let i = 0; i < truth.length; i++) {
      forged.push(truth.toSpliced(i, 1), truth.toSpliced(i, 0, truth[i]),
        truth.toSpliced(i, 1, { ...truth[i], first: truth[i].second, second: truth[i].first }));
      for (const kind of KINDS) if (kind !== k) forged.push(truth.toSpliced(i, 1, { ...truth[i], found: kind }));
      if (i + 1 < truth.length) forged.push(truth.toSpliced(i, 2, truth[i + 1], truth[i]));
      forged.push(truth.toSpliced(i, 1, { ...truth[i], second: { ...truth[i].second, sureness: "1/2" } }));
      forged.push(truth.toSpliced(i, 1, { ...truth[i], first: { ...truth[i].first, subject: 1 } }));
    }
    for (const f of forged) assert.notDeepEqual(verify(s, k, f, 1 << 20), [], k);
  }
  const e2 = built(T, [1], 10, [F1, F2, F3, F4]);
  const denied = e2.findings("denied", 0, 9);
  assert.throws(() => verify(e2, "denied", denied, 5), (e) => e.name === "BudgetSpent" && e.budget === 5);
  assert.deepEqual(verify(e2, "denied", denied, 6), []);
  assert.throws(() => verify(e2, "agree", denied, 6), refused("OutsideDomain"));
});
