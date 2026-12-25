// ground.assign from Node, against the packed npm package: a largest pairing of a two-sided relation proved by a
// cover of its size (Matching, matching, verifyMatching), and a cheapest one-to-one assignment proved by its prices
// (Assignment, cheapest, verifyCheapest, cheapestBytes, cheapestRead, cheapestDigest), held against the worked
// numbers of the design, every refusal, the ends, the laws on every small table and forged answers; the bytes and
// digests are the ones Rust and Python give, and every cost, price and total comes out as a BigInt.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Assignment, Matching, cheapest, cheapestBytes, cheapestDigest, cheapestRead, matching, verifyCheapest,
  verifyMatching } = ground.assign;
const X = 1n << 100n;
const MAX_NODES = 2 ** 20;
const MAX_SIDE = 1024;
const MAX_PRICE = 1n << 112n;
const refused = (name) => (e) => e.name === name;
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const rel = (text) => (text ? text.split(" ").map((p) => p.slice(1, -1).split(",").map(Number)) : []);
const CELLS = { x: null, X, "-X": -X };
const cell = (c) => (c in CELLS ? CELLS[c] : BigInt(c));
const table = (text) => {
  const rows = text.split("/").map((row) => row.trim().split(" ").map(cell));
  return [rows.length, rows.flat()];
};

const PAIRINGS = [  // left, right, pairs, size, coverLeft, coverRight, bytes and digest where the design gives them
  [1, 1, "(0,0)", 1, [0], [], [82, "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4"]],
  [3, 3, "(0,0) (0,1) (1,0) (2,0)", 2, [0], [0]],
  [0, 0, "", 0, [], [], [58, "0e7c8693d6127af5975a7aeaea21b573686fcab8bc797c6808aa5524ecf47210"]],
  [2, 2, "", 0, [], [], [58, "85c7c736d36bb434beaaa31b0b297b94e08d70f05cb11627aa357cfc6659bf69"]],
  [3, 2, "(0,0) (1,0) (1,1) (2,1)", 2, [], [0, 1]],
  [2, 3, "(0,2) (1,2)", 1, [], [2]],
  [4, 4, "(0,0) (1,0) (1,1) (2,1) (2,2) (3,2) (3,3)", 4, [0, 1, 2, 3], [],
    [154, "484f2b56e2ccfa1d2bae81edffea2c592f577d38c3b9d872fccba308744cd762"]],
  [3, 3, "(0,0) (1,1) (2,2)", 3, [0, 1, 2], [], [130, "7f1d62c6b8dcdab80d922d69bbc9a1e99fdfa34e003630c6d47dc0c8f51f2d78"]],
  [4, 4, "(0,1) (1,0) (1,1) (2,1) (2,3) (3,2) (3,3)", 4, [0, 1, 2, 3], [],
    [154, "a49a044a6cd7153ee97fd51c0b02a4b2f0f5cb4f69f947c5b79523e4d93e6dd4"]],
  [4, 4, "(0,0) (0,1) (1,1) (1,2) (2,2) (2,3) (3,0)", 4, [0, 1, 2, 3], [],
    [154, "bc3f9f97bcdea1ea96453474bb50057ff3b89509c7c1e23640eb786ec7c151e4"]],
];

const COSTS = [  // table, columns, total, row prices, column prices, [order or second, list], bytes, digest
  ["4 1 3 / 2 0 5 / 3 2 2", [1, 0, 2], 5n, [0n, -1n, 0n], [3n, 1n, 2n], ["order", [0, 1, 2]], 187,
    "508a4b61e93ce68a597638aea26eb69abef946be10c407d4c6c44ff2e153a3ce"],
  ["1 2 / 2 3", [0, 1], 4n, [-1n, 0n], [2n, 3n], ["second", [1, 0]], 139,
    "65acf6eb83e3d4e751bd736d36c51e6ffcde23ea267b6b1e6a36791af4ef5db8"],
  ["7", [0], 7n, [0n], [7n], ["order", [0]], 91, "e2f35541fa04650a92c11ab3f5269d402745dee04efe75558a65ba61823eafc0"],
  ["X -X / -X X", [1, 0], -2n * X, [0n, 0n], [-X, -X], ["order", [0, 1]], 139,
    "9ffad1125b8f0df3643a59e1b2040313616057d00266ac0d832e651948ea061b"],
  ["0 0 0 / 0 0 0 / 0 0 0", [0, 1, 2], 0n, [0n, 0n, 0n], [0n, 0n, 0n], ["second", [0, 2, 1]], 187,
    "7879f5d2bee8398e109d4b720284f05f104e372cf856474611433303b2466373"],
  ["1 x x / x 1 5 / x 2 x", [0, 2, 1], 8n, [0n, -1n, 0n], [1n, 2n, 6n], ["order", [0, 2, 1]], 187,
    "1345e69d4b384a17576fb213ca14e917efa8ad56edce1f0ba000352b9e672e97"],
  ["X X X / X X -X / X -X -X", [0, 2, 1], -X, [0n, 0n, 0n], [X, -X, -X], ["order", [0, 1, 2]], 187,
    "ee8501ea9b8a1154526289fe33fb173c6e22bc1056917b635b017fcba0040651"],
  ["0 0 x / x 0 0 / 0 x 0", [0, 1, 2], 0n, [0n, 0n, 0n], [0n, 0n, 0n], ["second", [1, 2, 0]], 187,
    "819bfff82f223fa8d81ec6a048c36eae2da1f7a04d55177746be6c5719558c67"],
  ["10 19 8 / 10 18 7 / 13 16 9", [0, 2, 1], 33n, [0n, 0n, 0n], [10n, 16n, 7n], ["order", [0, 1, 2]], 187,
    "1b6213b8d27d27ae1ac479275586e794211aad169d2df9aaa5e73f2c4be5ab08"],
];

function permutations(n) {
  if (n === 0) return [[]];
  return permutations(n - 1).flatMap((p) => [...Array(n).keys()].map((k) => [...p.slice(0, k), n - 1, ...p.slice(k)]));
}

test("ground.assign.matching: the worked examples, to the byte", () => {
  for (const [left, right, text, size, cl, cr, form] of PAIRINGS) {
    const pairs = rel(text);
    const m = matching(left, right, pairs);
    assert.ok(m instanceof Matching);
    assert.deepEqual([m.left, m.right, m.size, m.coverLeft, m.coverRight], [left, right, size, cl, cr]);
    assert.ok(Object.isFrozen(m.pairs) && Object.isFrozen(m.coverLeft));
    assert.deepEqual(verifyMatching(left, right, pairs, m), []);
    assert.equal(Matching.read(m.bytes()).digest(), m.digest());
    assert.equal(m.digest(), sha(m.bytes()));
    if (form) assert.deepEqual([m.bytes().length, m.digest()], form);
  }
  assert.deepEqual(matching(4, 4, rel("(0,0) (0,1) (1,1) (1,2) (2,2) (2,3) (3,0)")).pairs, [[0, 1], [1, 2], [2, 3], [3, 0]]);
  assert.equal(matching(1, 1, [[0, 0], [0, 0]]).digest(), "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4");
  const one = new Matching(1, 1, [[0, 0]], [0], []);
  assert.equal(one.copy().digest(), one.digest());
  assert.equal(Buffer.from(one.bytes()).toString("hex"), "61737369676e2d6d61746368696e6720310a"
    + "0100000000000000".repeat(3) + "0000000000000000".repeat(2) + "0100000000000000" + "0000000000000000".repeat(2));
});

test("ground.assign.matching: the refusals, in order, and the readers", () => {
  assert.throws(() => matching(MAX_NODES + 1, 0, []), refused("OutsideDomain"));
  assert.throws(() => matching(0, MAX_NODES + 1, []), refused("OutsideDomain"));
  assert.throws(() => matching(1, 1, [[0, 1]]), refused("OutsideDomain"));
  assert.throws(() => matching(1, 1, [[2 ** 32 - 1, 0]]), refused("OutsideDomain"));
  assert.throws(() => matching(0, 3, [[0, 0]]), refused("OutsideDomain"));
  assert.throws(() => verifyMatching(1, 1, [[0, 1]], matching(1, 1, [])), refused("OutsideDomain"));
  for (const [v, name] of [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], ["1", "OutsideDomain"],
    [1n << 64n, "Overflow"], [2 ** 53, "OutsideDomain"], [(1n << 53n) + 1n, "Overflow"], [2 ** 32, "Overflow"]]) {
    assert.throws(() => matching(1, 1, [[v, 0]]), refused(name), String(v));
    assert.throws(() => new Matching(1, 1, [], [v], []), refused(name), String(v));
  }
  for (const [v, name] of [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], [1n << 64n, "Overflow"],
    [MAX_NODES + 1, "OutsideDomain"], [2 ** 32, "Overflow"], [(1n << 53n) + 1n, "Overflow"]]) {
    assert.throws(() => matching(v, 0, []), refused(name), String(v));
    assert.throws(() => cheapest(v, []), refused(name), String(v));
  }
  assert.throws(() => matching(1, 1, [[0]]), refused("OutsideDomain"));
  assert.throws(() => matching(1, 1, [0, 0]), refused("OutsideDomain"));
  for (const args of [[2, 2, [[1, 0], [0, 1]], [], []], [2, 2, [[0, 2]], [], []], [2, 2, [], [0, 0], []], [2, 2, [], [], [2]]]) {
    assert.throws(() => new Matching(...args), refused("OutsideDomain"));
  }
  const b = matching(3, 2, rel("(0,0) (1,0) (1,1) (2,1)")).bytes();
  for (const wrong of [new Uint8Array(), b.slice(0, 18), b.slice(0, -1), new Uint8Array([...b, 0])]) {
    assert.throws(() => Matching.read(wrong), refused("OutsideDomain"));
  }
});

test("ground.assign.matching: the ends, and forgeries", () => {
  const m = matching(MAX_NODES, 0, []);
  assert.deepEqual([m.size, m.coverLeft, m.coverRight], [0, [], []]);
  const n = 1 << 12;
  const chain = [...Array(n - 1).keys()].flatMap((i) => [[i, i], [i, i + 1]]).concat([[n - 1, 0]]);
  const c = matching(n, n, chain);
  assert.deepEqual([c.size, c.coverLeft.length, c.coverRight.length], [n, n, 0]);
  assert.deepEqual(c.pairs.at(-1), [n - 1, 0]);
  const pairs = rel("(0,0) (0,1) (1,0) (2,0)");
  for (const forged of [new Matching(3, 3, [[0, 2], [1, 0]], [0], [0]), new Matching(3, 3, [[1, 0], [2, 0]], [0], [0]),
    new Matching(3, 3, [[0, 1], [1, 0]], [], [0]), new Matching(3, 3, [[0, 1], [1, 0]], [0, 1], [0]),
    new Matching(3, 4, [], [], [])]) {
    assert.notDeepEqual(verifyMatching(3, 3, pairs, forged), []);
  }
  assert.deepEqual(verifyMatching(3, 3, pairs, new Matching(3, 3, [[0, 1], [2, 0]], [0], [0])), []);
});

test("ground.assign.cheapest: the worked examples, to the byte, every number a BigInt", () => {
  for (const [text, columns, total, rows, cols, [kind, listed], size, digest] of COSTS) {
    const [n, costs] = table(text);
    const answer = cheapest(n, costs);
    assert.ok(Object.isFrozen(answer));
    assert.equal(answer[0], "found");
    const a = answer[1];
    assert.ok(a instanceof Assignment);
    assert.deepEqual([a.side, a.columns, a.total, a.rowPrices, a.columnPrices], [n, columns, total, rows, cols]);
    assert.equal(typeof a.total, "bigint");
    assert.ok(Object.isFrozen(a.rowPrices) && Object.isFrozen(a.columns));
    assert.deepEqual([a.only, a[kind]], [kind === "order", listed]);
    assert.equal(a[kind === "order" ? "second" : "order"], undefined);
    assert.deepEqual([cheapestBytes(answer).length, cheapestDigest(answer)], [size, digest]);
    assert.equal(sha(a.bytes()), digest);
    assert.equal(cheapestRead(cheapestBytes(answer))[1].digest(), digest);
    assert.equal(Assignment.read(a.bytes()).digest(), digest);
    assert.deepEqual(verifyCheapest(n, costs, answer), []);
    assert.deepEqual(verifyCheapest(n, costs.map((c) => (c === null ? undefined : c)), answer), []);
  }
  assert.equal(cheapestDigest(cheapest(0, [])), "43f4ffca10de06b6ab2aac77d6e7f43b8bc463ce8c11a3f70970becc0c909a20");
  assert.equal(cheapestDigest(cheapest(1, [7])), cheapestDigest(cheapest(1, [7n])));
  const big = (1n << 60n) + 1n;  // past 2^53: kept exact
  assert.equal(cheapest(1, [big])[1].total, big);
  assert.deepEqual(cheapest(2, [big, 0, 0, big])[1].columns, [1, 0]);
});

test("ground.assign.cheapest: a shortfall is a largest pairing of the allowed cells", () => {
  const c5 = cheapest(1, [null]);
  assert.deepEqual([c5[0], c5[1].size, c5[1].coverLeft, c5[1].coverRight], ["short", 0, [], []]);
  assert.ok(c5[1] instanceof Matching);
  assert.deepEqual([cheapestBytes(c5).length, cheapestDigest(c5)],
    [73, "d1ee18e78bf44f98e4d97637bf02767d6e943ddac3784adced958167cb0eeaa3"]);
  assert.equal(cheapestRead(cheapestBytes(c5))[0], "short");
  assert.deepEqual(cheapest(1, [undefined])[0], "short");
  const [n, costs] = table("5 x x / x x 6 / x x 7");
  const s = cheapest(n, costs);
  assert.deepEqual([s[0], s[1].size, s[1].coverLeft, s[1].coverRight], ["short", 2, [0], [2]]);
  assert.deepEqual(verifyCheapest(n, costs, s), []);
  assert.notDeepEqual(verifyCheapest(n, costs, ["short", new Matching(3, 3, [[0, 0]], [0], [])]), []);
});

test("ground.assign.cheapest: the refusals, in order, and the readers", () => {
  assert.throws(() => cheapest(MAX_SIDE + 1, []), refused("OutsideDomain"));
  assert.throws(() => cheapest(2, [0, 0, 0]), refused("OutsideDomain"));
  assert.throws(() => cheapest(2, [(1n << 127n) - 1n, 0, 0]), refused("OutsideDomain"));
  for (const [v, name] of [[1.5, "OutsideDomain"], [true, "OutsideDomain"], ["1", "OutsideDomain"], [2 ** 53, "OutsideDomain"],
    [1n << 127n, "Overflow"], [-(1n << 127n) - 1n, "Overflow"], [(1n << 127n) - 1n, "Overflow"], [-(1n << 127n), "Overflow"],
    [X + 1n, "Overflow"], [-X - 1n, "Overflow"]]) {
    assert.throws(() => cheapest(1, [v]), refused(name), String(v));
    assert.throws(() => verifyCheapest(1, [v], cheapest(1, [0])), refused(name), String(v));
  }
  for (const v of [-1, -1n, X, -X, 2 ** 53 - 1]) assert.equal(cheapest(1, [v])[1].total, BigInt(v));
  const a = cheapest(1, [7])[1];
  const m = matching(1, 1, [[0, 0]]);
  for (const wrong of [["other", null], ["found", m], ["short", a], ["found"], "found", 7, null, ["found", {}]]) {
    const reasons = verifyCheapest(1, [7], wrong);
    assert.equal(reasons.length, 1, String(wrong));
    assert.ok(reasons[0].startsWith("the answer does not read"));
    assert.throws(() => cheapestBytes(wrong), refused("OutsideDomain"));
    assert.throws(() => cheapestDigest(wrong), refused("OutsideDomain"));
  }
  // A count of one is in the singular, in the binding's words and in the core's.
  assert.deepEqual(verifyCheapest(1, [7], ["found"]), ["the answer does not read: the answer holds 1 value, not 2"]);
  assert.throws(() => cheapest(0, [0]), (e) => e.name === "OutsideDomain" && e.message.includes("the table has 1 cell,"));
  assert.throws(() => verifyCheapest(0, [0], cheapest(1, [7])),
    (e) => e.name === "OutsideDomain" && e.message.includes("the number of cells is 1, where a side of 0 takes 0"));
  const b = cheapestBytes(cheapest(2, [1, 2, 2, 3]));
  for (const wrong of [new Uint8Array(), b.slice(0, 18), b.slice(0, -1), new Uint8Array([...b, 0])]) {
    assert.throws(() => cheapestRead(wrong), refused("OutsideDomain"));
  }
});

test("ground.assign.Assignment: built by its structure, both or neither of order and second refused", () => {
  const a = new Assignment([0], (1n << 127n) - 1n, [MAX_PRICE], [-MAX_PRICE], [0]);
  assert.deepEqual([a.total, a.rowPrices, a.columnPrices, a.only], [(1n << 127n) - 1n, [MAX_PRICE], [-MAX_PRICE], true]);
  assert.equal(new Assignment([0], -(1n << 127n), [0], [0], undefined, [0]).total, -(1n << 127n));
  assert.equal(new Assignment([0], 0, [0], [0], null, [0]).only, false);
  for (const [order, second] of [[undefined, undefined], [null, null], [[0], [0]]]) {
    assert.throws(() => new Assignment([0], 0, [0], [0], order, second), refused("OutsideDomain"));
  }
  for (const price of [MAX_PRICE + 1n, -MAX_PRICE - 1n]) {
    assert.throws(() => new Assignment([0], 0, [price], [0], [0]), refused("OutsideDomain"));
  }
  assert.throws(() => new Assignment([2], 0, [0], [0], [0]), refused("OutsideDomain"));
  assert.throws(() => new Assignment([0], 0, [0, 0], [0], [0]), refused("OutsideDomain"));
  assert.throws(() => new Assignment([0], 1n << 127n, [0], [0], [0]), refused("Overflow"));
  assert.throws(() => new Assignment([0], 1.5, [0], [0], [0]), refused("OutsideDomain"));
  assert.equal(a.copy().digest(), a.digest());
});

test("ground.assign.cheapest: every table of side up to 2 over 0, 1 and forbidden, tried in full", () => {
  for (const n of [0, 1, 2]) {
    for (let k = 0; k < 3 ** (n * n); k++) {
      const costs = [...Array(n * n).keys()].map((i) => [0n, 1n, null][Math.floor(k / 3 ** i) % 3]);
      const answer = cheapest(n, costs);
      assert.deepEqual(verifyCheapest(n, costs, answer), []);
      const totals = permutations(n).filter((p) => p.every((j, i) => costs[i * n + j] !== null))
        .map((p) => [p, p.reduce((t, j, i) => t + costs[i * n + j], 0n)]);
      if (totals.length === 0) {
        assert.equal(answer[0], "short");
        continue;
      }
      const best = totals.reduce((t, [, v]) => (v < t ? v : t), totals[0][1]);
      const ones = totals.filter(([, v]) => v === best).map(([p]) => p).sort((p, q) => String(p).localeCompare(String(q)));
      assert.deepEqual([answer[1].total, answer[1].columns, answer[1].only], [best, ones[0], ones.length === 1]);
      if (ones.length > 1) assert.deepEqual(answer[1].second, ones[1]);
    }
  }
});

test("ground.assign.verifyCheapest: each forgery is refused and each true answer passes", () => {
  const costs = [1, 2, 2, 3];
  const check = (...args) => verifyCheapest(2, costs, ["found", new Assignment(...args)]);
  assert.deepEqual(check([0, 1], 4, [-1, 0], [2, 3], undefined, [1, 0]), []);
  assert.deepEqual(check([0, 1], 4, [0, 1], [1, 2], undefined, [1, 0]), []);
  assert.deepEqual(check([1, 0], 4, [-1, 0], [2, 3], undefined, [0, 1]), []);
  for (const args of [[[0, 0], 4, [-1, 0], [2, 3], undefined, [1, 0]], [[0, 1], 4, [0, 0], [2, 3], undefined, [1, 0]],
    [[0, 1], 5, [-1, 0], [2, 3], undefined, [1, 0]], [[0, 1], (1n << 127n) - 1n, [-1, 0], [2, 3], undefined, [1, 0]],
    [[0, 1], 4, [-1, 0], [2, 3], [0, 1]], [[0, 1], 4, [-1, 0], [2, 3], undefined, [0, 1]]]) {
    assert.notDeepEqual(check(...args), [], String(args));
  }
});
