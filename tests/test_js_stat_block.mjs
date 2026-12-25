// measure.stat from Node, against the packed npm package: a weighted sum judged against its arrangements within
// blocks (BlockTest, blockTest, verifyBlockTest); the bytes and digests are the ones Rust and Python give, the tail
// is its word, a fraction its text.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { measure } from "@fastwsp/fastwsp";

const { BlockTest, Permutations, blockTest, verifyBlockTest } = measure.stat;
const refused = (name, words) => (e) => e.name === name && (words === undefined || e.message.includes(words));
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const U64 = 2n ** 64n - 1n;
const MAX = "170141183460469231731687303715884105727";
const MIN = "-170141183460469231731687303715884105728";
const B1 = [[5, 3, 4, 1, 6, 2], [1, -1, 1, -1, 1, -1], [2, 2, 2]];
const D1 = [[3, 1, 2, 5, 4], [1, 0, -1, 1, -1], [3, 2]];
const D2 = [[5, 3, 4, 1, 6, 2, 9, 8], [1, -1, 1, -1, 1, -1, 1, -1], [2, 2, 2, 2]];
const DATA_B1 = "916889151bde91a85c6977a8a2a6570e7631d59b163a9619aedee27a1d96454b";
const answer = (t) => [t.observed, t.extreme, t.arrangements, t.p];
const rebuilt = (t, change = {}) => {
  const f = { blocks: [...t.blocks], tail: t.tail, draws: t.draws, seed: t.seed, name: t.name, data: t.data,
    observed: t.observed, extreme: t.extreme, arrangements: t.arrangements, exact: t.exact, p: t.p, ...change };
  return new BlockTest(f.blocks, f.tail, f.draws, f.seed, f.name, f.data, f.observed, f.extreme, f.arrangements,
    f.exact, f.p);
};

test("measure.stat.blockTest: three pairs under each tail, their bytes and digests", () => {
  const digests = {
    upper: [["9", 0, 7, "1/8"], "25eda16d29af240f277ebf6687ca5e332024f12b78b3fbc8f651e25dad1ae60c"],
    lower: [["9", 7, 7, "1"], "778646f7c3481aa09057d6499a0921260783a06af37628765124857e103a6db2"],
    both: [["9", 1, 7, "1/4"], "f6bcf99dd962d01b0db9f3cd6be47b88cc9e22e94c9b1ef0183737527e461b05"],
  };
  for (const [tail, [numbers, digest]] of Object.entries(digests)) {
    const t = blockTest(...B1, tail, 100, 1, "example");
    assert.deepEqual(answer(t), numbers);
    assert.deepEqual([t.tail, t.exact, t.data, t.digest()], [tail, true, DATA_B1, digest]);
    assert.equal(sha(t.bytes()), t.digest());
    assert.deepEqual(verifyBlockTest(B1[0], B1[1], t), []);
  }
  const t = blockTest(...B1, "upper", 100, 1, "example");
  const said = "record 10\nblock-test\nblocks 5\n2 2 2\ntail 5\nupper\ndraws 3\n100\nseed 1\n1\nstream 7\nexample\n" +
    `data 64\n${DATA_B1}\nobserved 1\n9\nextreme 1\n0\narrangements 1\n7\nexact 3\nyes\np 3\n1/8\n`;
  assert.equal(new TextDecoder().decode(t.bytes()), said);
  assert.equal(t.bytes().length, 222);
  assert.deepEqual([[...t.blocks], t.units, t.draws, t.seed, t.name], [[2, 2, 2], 6, 100, 1n, "example"]);
  assert.ok(Object.isFrozen(t.blocks));
  assert.ok(rebuilt(t).equals(t));
});

test("measure.stat.blockTest: the worked numbers B2 to B5", () => {
  for (const [tail, numbers] of [["upper", ["-5", 23, 23, "1"]], ["lower", ["-5", 3, 23, "1/6"]], ["both", ["-5", 7, 23, "1/3"]]]) {
    assert.deepEqual(answer(blockTest([1, 2, 3, 5], [1, 1, -1, -1], [4], tail, 23, 0, "t")), numbers);
  }
  assert.deepEqual(answer(blockTest([7, -2, 9], [1, 1, 1], [1, 1, 1], "upper", 1, 5, "x")), ["14", 0, 0, "1"]);
  for (const [tail, numbers] of [["upper", ["1/3", 0, 5, "1/6"]], ["lower", ["1/3", 5, 5, "1"]], ["both", ["1/3", 1, 5, "1/3"]]]) {
    assert.deepEqual(answer(blockTest(["1/2", "1/3", "1/6"], [1, 0, -1], [3], tail, 5, 9, "fractions")), numbers);
  }
  const weights = [1, 1, 1, 1, 1, -1, -1, -1, -1, -1];
  const b5 = blockTest([6, 7, 8, 9, 10, 1, 2, 3, 4, 5], weights, [10], "upper", 3628799, 0, "two.groups");
  assert.deepEqual(answer(b5), ["25", 14399, 3628799, "1/252"]);
  assert.equal(b5.bytes().length, 240);
  assert.equal(b5.digest(), "4a493b2682f8c06e196507883555848b1d2041482e137dae19b7d325a593ff47");
});

test("measure.stat.blockTest: drawn as the released Permutations deals, with the largest seed", () => {
  const p = new Permutations(D1[2], 5, 7, "block.test");
  const released = p.pValue("2", ["-1", "-2", "2", "0", "-2"]);
  for (const [tail, numbers] of [["upper", ["2", 1, 5, "1/3"]], ["lower", ["2", 5, 5, "1"]], ["both", ["2", 3, 5, "2/3"]]]) {
    const t = blockTest(...D1, tail, 5, 7, "block.test");
    assert.deepEqual(answer(t), numbers);
    assert.equal(t.exact, false);
    assert.deepEqual(verifyBlockTest(D1[0], D1[1], t), []);
  }
  const d1 = blockTest(...D1, "upper", 5, 7, "block.test");
  assert.deepEqual([d1.extreme, d1.arrangements, d1.p, d1.exact],
    [released.extreme, released.arrangements, released.p, released.exact]);
  assert.equal(d1.bytes().length, 221);
  assert.equal(d1.digest(), "670edd4c6022e50371db8698ed6a2785b585b7f19f93560e2c3cd73c03b66438");
  for (const [tail, numbers] of [["upper", ["10", 0, 6, "1/7"]], ["lower", ["10", 6, 6, "1"]], ["both", ["10", 1, 6, "2/7"]]]) {
    assert.deepEqual(answer(blockTest(...D2, tail, 6, U64, "pairs")), numbers);
  }
  const d2 = blockTest(...D2, "upper", 6, U64, "pairs");
  assert.equal(d2.seed, U64);
  assert.equal(d2.digest(), "535d2e477187bc5c94a13865aa740aaf5fb7e2ce5fe78b17ad2d9b4145228ab4");
});

test("measure.stat.blockTest: the refusals, in their order, and the extremes of the values", () => {
  assert.throws(() => blockTest([1, 2], [1, 1], [2], "two-sided", 5, 1, "x"), refused("OutsideDomain", "is no tail"));
  assert.throws(() => blockTest([1, 2, 3], [1, 1], [3], "upper", 5, 1, "x"), refused("OutsideDomain", "3 values and 2 weights"));
  assert.throws(() => blockTest([1, 2], [1, 1], [], "upper", 5, 1, "x"), refused("OutsideDomain"));
  assert.throws(() => blockTest([1, 2], [1, 1], [2, 0], "upper", 5, 1, "x"), refused("OutsideDomain"));
  assert.throws(() => blockTest([1, 2], [1, 1], [2], "upper", 0, 1, "x"), refused("OutsideDomain"));
  assert.throws(() => blockTest([1, 1, 1, 1, 1], [1, 1, 1, 1, 1], [2, 2], "upper", 5, 1, "x"),
    refused("OutsideDomain", "the blocks hold 4 units for 5 values"));
  const ones = (n) => Array(n).fill(1);
  assert.throws(() => blockTest(ones(16), ones(16), [16], "upper", 4194305, 1, "x"), refused("OutsideDomain"));
  assert.throws(() => blockTest(ones(16), ones(16), [16], "upper", 2 ** 28, 1, "x"), refused("OutsideDomain"));
  // On the WebAssembly build a usize is 32 bits: its largest is 2^32 - 1, and a count past it does not cross.
  assert.throws(() => blockTest(ones(21), ones(21), [21], "upper", 2 ** 32 - 1, 1, "x"), refused("OutsideDomain"));
  assert.throws(() => blockTest(ones(21), ones(21), [21], "upper", U64, 1, "x"), refused("Overflow"));
  assert.throws(() => blockTest([MAX, 1], [1, 1], [2], "upper", 5, 1, "x"), refused("Overflow"));
  assert.throws(() => blockTest([MIN], [1], [1], "both", 5, 1, "x"), refused("Overflow"));
  assert.deepEqual(answer(blockTest([MIN], [1], [1], "upper", 5, 1, "x")), [MIN, 0, 0, "1"]);
  assert.deepEqual(answer(blockTest([MAX, -1], [1, 1], [2], "upper", 1, 0, "x")),
    ["170141183460469231731687303715884105726", 1, 1, "1"]);
  assert.throws(() => blockTest([0.5, 1], [1, 1], [2], "upper", 5, 1, "x"), refused("InexactRefused"));
  for (const bad of [1.5, -1, "3", null]) {
    assert.throws(() => blockTest([1, 2], [1, 1], [bad], "upper", 5, 1, "x"), refused("OutsideDomain"));
    assert.throws(() => blockTest([1, 2], [1, 1], [2], "upper", bad, 1, "x"), refused("OutsideDomain"));
    assert.throws(() => blockTest([1, 2], [1, 1], [2], "upper", 5, bad, "x"), refused("OutsideDomain"));
  }
  assert.throws(() => blockTest([1, 2], [1, 1], [2], "upper", 5, 2n ** 64n, "x"), refused("Overflow"));
  assert.throws(() => new BlockTest([2], "upper", 5, 1, "x", "xyz", "1", 0, 1, true, "1/2"),
    refused("OutsideDomain", "is not 64 hex digits"));
  assert.throws(() => new BlockTest([2], "upper", 5, 1, "x", DATA_B1.toUpperCase(), "1", 0, 1, true, "1/2"),
    refused("OutsideDomain", "is not 64 hex digits in lower case"));
  assert.throws(() => new BlockTest([2], "sideways", 5, 1, "x", DATA_B1, "1", 0, 1, true, "1/2"),
    refused("OutsideDomain", "is no tail"));
  const t = blockTest(...B1, "upper", 100, 1, "example");
  for (const [values, weights] of [[[1, 2, 3], [1, 1]], [ones(5), ones(5)]]) {
    let m;
    let v;
    try { blockTest(values, weights, [2, 2, 2], "upper", 100, 1, "example"); } catch (e) { m = e; }
    try { verifyBlockTest(values, weights, t); } catch (e) { v = e; }
    assert.ok(m && v);
    assert.deepEqual([v.name, v.message], [m.name, m.message]);
  }
});

test("measure.stat.verifyBlockTest: every forged field is found, the controls pass", () => {
  const t = blockTest(...B1, "upper", 100, 1, "example");
  for (const change of [{ data: "0".repeat(64) }, { observed: "10" }, { extreme: 1 }, { arrangements: 6 },
    { exact: false }, { p: "1/4" }, { tail: "lower" }, { tail: "both" }, { extreme: 2 ** 32 - 1 },
    { arrangements: 2 ** 32 - 1 }]) {
    assert.notDeepEqual(verifyBlockTest(B1[0], B1[1], rebuilt(t, change)), []);
  }
  assert.notDeepEqual(verifyBlockTest([...B1[0]].reverse(), B1[1], t), []);
  assert.throws(() => rebuilt(t, { extreme: 2 ** 32 }), refused("Overflow"));
  const d = blockTest(...D1, "upper", 5, 7, "block.test");
  for (const change of [{ seed: 2 }, { name: "block.tests" }, { extreme: 0 }, { extreme: 2 }]) {
    assert.notDeepEqual(verifyBlockTest(D1[0], D1[1], rebuilt(d, change)), []);
  }
  for (const change of [{ seed: 4 }, { seed: 5 }, { seed: 6 }, { seed: 8 }, { seed: 10 }, { name: "x" }]) {
    assert.deepEqual(verifyBlockTest(D1[0], D1[1], rebuilt(d, change)), []);
  }
});
