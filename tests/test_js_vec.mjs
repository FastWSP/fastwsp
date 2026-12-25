// ground.vec's int16 codes and spaces from Node, against the packed npm package: the worked examples' codes, scales,
// bytes and digests the ones Rust and Python give, meetings at the ends of 128 bits and of the widest space, forged
// meetings told by the checker, the WebAssembly build's 32-bit lengths, and each refusal by its name.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Int16Vectors, Int8Vectors, Meeting, Space, meet, verifyMeeting } = ground.vec;
const refused = (name) => (e) => e instanceof Error && e.name === name;
const says = (name, words) => (e) => e instanceof Error && e.name === name && e.message.includes(words);
const hex = (b) => Buffer.from(b).toString("hex");
const sha = (b) => createHash("sha256").update(b).digest("hex");
const rows = (v) => Array.from({ length: v.length }, (_, i) => [[...v.row(i)], [...v.scale(i)]]);
const I64_MIN = -(1n << 63n);
const I64_MAX = (1n << 63n) - 1n;
const I128_MAX = ((1n << 127n) - 1n).toString();
const I128_MIN = (-(1n << 127n)).toString();
const U64_MAX = (1n << 64n) - 1n;
const ABC = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const EMPTY = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const S2 = "4bb1a545fe93de2c03409f2340a03a74f3224bfaa336b41648a7647e11f7431c";
const E1 = "696e743136203220322020202020200a01018000dcffffff01018000ddffffffff5fff7fff5fff7f";
const s2 = () => new Space(1024, "counts", "fnv1a64");
const holds = (sa, a, sb, b) => {
  const m = meet(sa, a, sb, b);
  assert.deepEqual([...verifyMeeting(sa, a, sb, b, m)], []);
  assert.equal(meet(sb, b, sa, a).digest(), m.digest());
  return m;
};

test("ground.vec.Int16Vectors: E1 to the byte and the digest", () => {
  const v = Int16Vectors.fromI64(2, [3, 4, 6, 8]);
  assert.deepEqual(rows(v), [[[24575, 32767], [8388865, -36]], [[24575, 32767], [8388865, -35]]]);
  assert.equal(v.codes() instanceof Int16Array, true);
  assert.deepEqual([v.length, v.dim, [...v.codes()]], [2, 2, [24575, 32767, 24575, 32767]]);
  assert.equal(hex(v.bytes()), E1);
  assert.equal(v.digest(), "452806e6a126d105104a10c4b20c4e5338b799691ccabbf961d797b4bdbcc920");
  assert.equal(sha(v.bytes()), v.digest());
  assert.equal(v.codeDot(0, v, 1), 1677606914n);
  assert.deepEqual([v.cosine(0, v, 1, 8), v.cosine(0, v, 1, 62)], ["256", "4611686018427387904"]);
  assert.equal(v.similarity(0, v, 1), "59029162642577681293825/1180591620717411303424");
  assert.equal(v.bound(0, v, 1), "8070733926009584125/4722366482869645213696");
  assert.deepEqual([...v.cosines(0, v, 16)], ["65536", "65536"]);
  const w = Int8Vectors.fromI64(2, [3, 4, 6, 8]);
  assert.equal(w.bound(0, w, 1), "31809175218089845/72057594037927936");
  assert.equal(Int16Vectors.read(v.bytes()).digest(), v.digest());
});

test("ground.vec.Int16Vectors: E2 to E7, typed arrays and the ends of i64 and f64", () => {
  const one = (x) => Int16Vectors.fromI64(1, [x]);
  assert.deepEqual(rows(one(1)), [[[32767], [8388865, -38]]]);
  assert.equal(one(1).digest(), "a6feaaef951b7fb1017c98d9508bacf279c0f9a11abce8cbd1645d3620c35359");
  assert.deepEqual(rows(one(-1)), [[[-32767], [8388865, -38]]]);
  assert.equal(hex(one(0).bytes()), "696e743136203120312020202020200a00000000000000000000");
  assert.equal(one(0).digest(), "9d6d4232f654b98bf70eec7765b50be97a0b576a387ec42620316c47680f99dc");
  assert.deepEqual(rows(one(I64_MAX)), [[[32767], [8388865, 25]]]);
  assert.equal(one(I64_MIN).digest(), "c51a9467f316d3cd294edae892d0bb01325d8d26eeac4f1fe88e615875cb902c");
  const none = Int16Vectors.fromI64(3, new BigInt64Array([]));
  assert.deepEqual([none.length, none.dim, hex(none.bytes())], [0, 3, "696e743136203020332020202020200a"]);
  assert.equal(none.digest(), "33be01ec13b5ccb8f73b5c5e7542e8e4656e931bb9119c9684418dbb784bed19");
  assert.throws(() => none.row(0), says("OutsideDomain", "there is no vector 0: there are 0"));
  const big = Int16Vectors.fromF64(2, new Float64Array([Number.MAX_VALUE, -Number.MAX_VALUE]));
  assert.deepEqual(rows(big), [[[32767, -32767], [8388865, 986]]]);
  assert.equal(big.digest(), "3ce1d27864383e538925d72cf6327ebdfa53084b4c6e95bca9d2dcea0c366c77");
  assert.throws(() => big.similarity(0, big, 0), (e) => e.name === "Overflow" && e.operation === "the similarity of int16 vectors");
  assert.equal(Int16Vectors.fromF64(2, [5e-324, 0]).digest(), "f5d946274d930f0d3741ed0c8aa5b2267945da0d4c279d086080bd688bd37425");
  assert.equal(Int16Vectors.fromF64(3, [0.1, 0.2, -0.3]).digest(), "d9adf64e2713b8618ad9a9830d531375a970003a087b0999d80315bcbd361bdf");
  const ties = Int16Vectors.fromF64(4, [32767, 0.5, 1.5, -2.5]);
  assert.deepEqual(rows(ties), [[[32767, 0, 2, -2], [8388608, -23]]]);
  assert.equal(ties.digest(), "a44e265a993ee975d1298c6094a9d0a7e0e3e1ffcb51b502ccf0ae9f28e28804");
  const v = Int16Vectors.fromI64(2, new BigInt64Array([1000n, 3n, 1000n, 5n, 1000n, 4n]));
  assert.deepEqual([v.cosine(0, v, 2, 62), v.cosine(1, v, 2, 62)], ["4611683679732658453", "4611683679770323164"]);
  assert.equal(v.digest(), "0bd888cd4129aa6d04568601821594a2e7cc1cf267d90f12245ffbb9cf3233b9");
  const e7 = Int16Vectors.fromI64(3, [I64_MAX, I64_MIN, 1]);
  assert.equal(e7.digest(), "ebb021b4874a43e7990bdde2515193f785819a8dcb3221d83959292ad119cbf1");
  const f32 = Int16Vectors.fromF64(2, new Float32Array([0.1, -0.2]));
  assert.equal(f32.digest(), Int16Vectors.fromF64(2, [Math.fround(0.1), Math.fround(-0.2)]).digest());
  const sparse = Int16Vectors.fromSparse(16, [[[3, 7], [4, 0], [15, -2]], [], [[0, I64_MIN], [5, I64_MAX]]]);
  const dense = new Array(48).fill(0);
  dense[3] = 7; dense[15] = -2; dense[32] = I64_MIN; dense[37] = I64_MAX;
  assert.equal(sparse.digest(), Int16Vectors.fromI64(16, dense).digest());
});

test("ground.vec.Int16Vectors: each refusal by its name, with 32-bit lengths", () => {
  for (const [call, name, words] of [
    [() => Int16Vectors.fromI64(0, []), "OutsideDomain", "at least one dimension"],
    [() => Int16Vectors.fromI64(2, [1, 2, 3]), "OutsideDomain", "3 values cannot be cut into vectors of dimension 2"],
    [() => Int16Vectors.fromI64(2, [1]), "OutsideDomain", "1 value cannot be cut into vectors of dimension 2"],
    [() => Int16Vectors.fromF64(1, [NaN]), "OutsideDomain", "not finite"],
    [() => Int16Vectors.fromF64(1, [-Infinity]), "OutsideDomain", "not finite"],
    [() => Int16Vectors.fromF64(1, ["1"]), "OutsideDomain", "is not a number"],
    [() => Int16Vectors.fromSparse(2, [[[2, 1]]]), "OutsideDomain", "not below the dimension 2"],
    [() => Int16Vectors.fromSparse(2, [[[1, 1], [1, 1]]]), "OutsideDomain", "does not come after 1"],
    [() => Int16Vectors.fromSparse(2, [[[-1, 1]]]), "OutsideDomain", "row 0: index -1 is no index: an index is a whole number from 0"],
    [() => Int16Vectors.fromSparse(2, [[], [[1n << 64n, 1]]]), "OutsideDomain", "row 1: index 18446744073709551616 is not below the dimension 2"],
    [() => Int16Vectors.fromSparse(2, [[[U64_MAX, 1]]]), "OutsideDomain", "not below"],
    [() => Int16Vectors.fromI64(1, [1.5]), "OutsideDomain", "is not a whole number"],
    [() => Int16Vectors.fromI64(1, [true]), "OutsideDomain", "is not a whole number"],
    [() => Int16Vectors.fromI64(-1, [1]), "OutsideDomain", "is below 0"],
    [() => Int16Vectors.fromI64(1, [1n << 63n]), "Overflow", "int16 vectors"],
    [() => Int16Vectors.fromI64(1, [1n << 127n]), "Overflow", "an integer"],
    // A usize is 32 bits wide here: a dimension of 2^32 is past it, and 2^31 codes of 2 bytes are past an allocation.
    [() => Int16Vectors.fromSparse(2 ** 32, [[]]), "Overflow", "a count"],
    [() => Int16Vectors.fromSparse(2 ** 31, [[], []]), "Overflow", "int16 vectors"],
    [() => Int16Vectors.fromSparse(2 ** 30, [[]]), "Overflow", "int16 vectors"],
    [() => Int16Vectors.fromI64(2, [I64_MAX, I64_MAX]).similarity(0, Int16Vectors.fromI64(2, [I64_MAX, I64_MAX]), 0),
      "Overflow", "the similarity of int16 vectors"],
    [() => Int16Vectors.read(new Uint8Array(Buffer.from(E1.slice(0, -4) + "0080", "hex"))), "OutsideDomain", "a code of -32768"],
    [() => Int16Vectors.read(new Uint8Array(Buffer.from(E1.slice(0, -2), "hex"))), "OutsideDomain", "39 bytes"],
    [() => Int16Vectors.read(new TextEncoder().encode("int16 0 0      \n")), "OutsideDomain", "is not `int16"],
  ]) {
    assert.throws(call, says(name, words), words);
  }
  const v = Int16Vectors.fromI64(2, [1, 2, 0, 0]);
  const w = Int16Vectors.fromI64(3, [1, 2, 3]);
  for (const call of [() => v.codeDot(0, w, 0), () => v.cosine(0, w, 0, 8), () => v.cosines(0, w, 8),
    () => v.similarity(0, w, 0), () => v.bound(0, w, 0)]) {
    assert.throws(call, says("OutsideDomain", "dimension 2 and one of dimension 3"));
  }
  assert.throws(() => w.row(1), says("OutsideDomain", "there is no vector 1: there is 1"));
  assert.throws(() => v.cosine(1, v, 0, 63), says("OutsideDomain", "squared norms"));
  assert.throws(() => v.cosine(0, v, 0, 63), says("OutsideDomain", "63 binary places"));
  assert.throws(() => v.cosines(1, v, 63), says("OutsideDomain", "all zeros"));
  assert.equal(v.cosine(0, v, 0, 62), "4611686018427387904");
  assert.deepEqual([...v.cosines(0, v, 8)], ["256", null]);
  assert.equal(Int16Vectors.fromSparse(4, []).length, 0);
});

test("ground.vec.Space: S1 to S7, the words, counts and the two guards", () => {
  const s1 = new Space(1, "counts", "none");
  assert.equal(s1.text(), "vec-space\nsplitter none\nrules none\nfamily none\nwidth 1\ncoding counts\n");
  assert.deepEqual([s1.bytes().length, s1.digest()], [69, "d2b2f9c8fa15a44f2b1d7bbbad333cf14b1cdf2d318a4c6f3d78be58b9b8b0bd"]);
  const s3 = new Space(1024, "counts", "fnv1a64-signed");
  const s4 = new Space(1024, "int16", "fnv1a64-signed", ABC, EMPTY);
  const s5 = new Space(384, "int8", "none", undefined, ABC);
  const s6 = new Space(U64_MAX, "counts", "none");
  const s7 = new Space(1024, "int8", "fnv1a64");
  for (const [s, n, d] of [[s2(), 75, S2], [s3, 82, "e49c357abac55a354604ff60fd5383d2a723aa4f0ee1f5195e1aee4a1b53eef5"],
    [s4, 201, "7dcbd274a2d929d906dd096160e0e81efe903ff55200177a6fbdb09b3d13afd7"],
    [s5, 129, "3940f32fb3df46ef1060a3cf556c90006665576277c967ac5518bb9c86d071f4"],
    [s6, 88, "9a24990f9daf26e8b0ba41284b1303e0b90ea385b69c26bee4fe217ef22346a7"],
    [s7, 73, "bddab7df003a13be05232ffae1c33e19f38c3a280afea97aba8c6ad27e236a79"]]) {
    assert.deepEqual([s.bytes().length, s.digest()], [n, d]);
  }
  assert.deepEqual([s4.splitter, s4.rules, s4.family, s4.width, s4.coding], [ABC, EMPTY, "fnv1a64-signed", 1024, "int16"]);
  assert.deepEqual([s5.splitter, s5.rules, s6.width], [undefined, ABC, U64_MAX]);
  assert.equal(s2().same(new Space(1024, "counts", "fnv1a64")), undefined);
  for (const other of [s3, s7, new Space(2048, "counts", "fnv1a64")]) {
    assert.throws(() => s2().same(other), (e) => e.name === "OutsideDomain" && e.reason.includes(S2) && e.reason.includes(other.digest()));
  }
  for (const [call, words] of [[() => new Space(1, "int32", "none"), "is not a coding"],
    [() => new Space(1, "Int8", "none"), "is not a coding"], [() => new Space(1, "counts", "murmur"), "is not a family"],
    [() => new Space(1, "counts", ""), "is not a family"], [() => new Space(0, "counts", "none"), "a width of 0"],
    [() => new Space(1, "counts", "none", ABC.toUpperCase()), "the splitter"],
    [() => new Space(1, "counts", "none", null, ABC.slice(1)), "the rules"],
    [() => new Space(1, "counts", "none", 7), "is not a text"], [() => new Space(1.5, "counts", "none"), "is not a whole number"]]) {
    assert.throws(call, says("OutsideDomain", words), words);
  }
  assert.throws(() => new Space(1n << 64n, "counts", "none"), refused("Overflow"));
  const first = ["to", "be", "or", "not", "to", "be"];
  const second = ["that", "is", "the", "question"];
  assert.deepEqual(s2().counts(first), [[164, 3], [320, 2], [842, 1]]);
  assert.deepEqual(s2().counts(second), [[380, 1], [469, 1], [709, 1], [780, 1]]);
  assert.deepEqual(s3.counts(second), [[380, 1], [469, 1], [709, -1], [780, 1]]);
  assert.deepEqual(s3.counts(second), ground.lex.hashedCounts(second, 1024, true));
  const wide = new Space(U64_MAX, "counts", "fnv1a64");
  assert.deepEqual(wide.counts(["to", "be"]), ground.lex.hashedCounts(["to", "be"], U64_MAX, false));
  assert.equal(typeof wide.counts(["to"])[0][0], "bigint");
  assert.throws(() => s1.counts(first), says("OutsideDomain", "the family none"));
  const s8 = new Space(2, "int8", "fnv1a64");
  const s16 = new Space(2, "int16", "fnv1a64");
  assert.equal(s8.holdsInt8(Int8Vectors.fromI64(2, [1, 2])), undefined);
  assert.equal(s16.holdsInt16(Int16Vectors.fromI64(2, [])), undefined);
  assert.throws(() => s8.holdsInt16(Int16Vectors.fromI64(2, [1, 2])), says("OutsideDomain", "coding is int8"));
  assert.throws(() => s16.holdsInt8(Int8Vectors.fromI64(3, [1, 2, 3])), says("OutsideDomain", "coding is int16"));
  assert.throws(() => s8.holdsInt8(Int8Vectors.fromI64(3, [1, 2, 3])), says("OutsideDomain", "dimension 3 in a space of width 2"));
});

test("ground.vec.meet and verifyMeeting: M1 to M16, the ends of i128 and of the width", () => {
  const s = s2();
  const c1 = s.counts(["to", "be", "or", "not", "to", "be"]);
  const c2 = s.counts(["that", "is", "the", "question"]);
  const c3 = s.counts(["to", "be"]);
  const m1 = holds(s, c1, s, c2);
  assert.deepEqual([m1.space, m1.shared, m1.first, m1.dot, m1.isDisjoint], [S2, 0, undefined, undefined, true]);
  assert.equal(m1.text(), `vec-meeting\nspace ${S2}\nverdict disjoint\nshared 0\nfirst none\ndot none\n`);
  assert.deepEqual([m1.bytes().length, m1.digest()], [129, "39138856352fddb8bd7c4ca84ded865fabd491a89edaa3c3366239e7f9194f6e"]);
  assert.equal(new Meeting(S2, 0).digest(), m1.digest());
  const m2 = holds(s, c1, s, c3);
  assert.deepEqual([m2.shared, m2.first, m2.dot, m2.isDisjoint], [2, 164, "5", false]);
  assert.equal(m2.digest(), "555c7f7d1409e152ec56bd21580f811bb1db2ff8cdc1b07c9da58b2d6cf268c1");
  for (const [a, b] of [[[], []], [[], c1], [[[3, 0], [5, 2]], [[3, 7], [5, 0]]]]) {
    assert.equal(holds(s, a, s, b).digest(), m1.digest());
  }
  const m5 = holds(s, [[3, 1], [5, 1]], s, [[3, 1], [5, -1]]);
  assert.deepEqual([m5.shared, m5.first, m5.dot, m5.isDisjoint], [2, 3, "0", false]);
  assert.equal(m5.digest(), "97aa2733cfa154fa76f59af8cb5bf55403d2ed560a50b526eeaf7e75a7aab285");
  assert.equal(holds(s, [[0, I64_MIN]], s, [[0, I64_MIN]]).dot, (1n << 126n).toString());
  const twoMin = [[0, I64_MIN], [1, I64_MIN]];
  assert.throws(() => meet(s, twoMin, s, twoMin), (e) => e.name === "Overflow" && e.operation === "a meeting of two vectors");
  assert.equal(holds(s, twoMin, s, [[0, I64_MAX], [1, I64_MAX]]).digest(), "5fcc751e79ba5c2b73b79dc5d8e87949fbdc2a11193215c93095edb002eb5ba6");
  const m10 = holds(s, [[0, I64_MAX], [1, I64_MAX]], s, [[0, I64_MAX], [1, I64_MAX]]);
  assert.equal(m10.dot, "170141183460469231694793815568465002498");
  const a13 = [[0, I64_MIN], [1, I64_MIN], [2, 1]];
  const b13 = [[0, I64_MIN], [1, I64_MIN], [2, -1]];
  const m13 = holds(s, a13, s, b13);
  assert.deepEqual([m13.shared, m13.first, m13.dot, m13.digest()], [3, 0, I128_MAX, "aae6ea0c976023f53a70f34081de980c8af58c71eaf19767fabf85b571286d4f"]);
  const a14 = [[0, I64_MIN], [1, I64_MIN], [2, I64_MIN]];
  const b14 = [[0, I64_MAX], [1, I64_MAX], [2, 2]];
  const m14 = holds(s, a14, s, b14);
  assert.deepEqual([m14.dot, m14.digest()], [I128_MIN, "e1596c5cd2f47310ca3034b35b7abe82a885492ab3536a7d15e21255fc0631a3"]);
  for (const [a, b, m] of [[[...a13, [3, 1]], [...b13, [3, 1]], m13], [[...a14, [3, -1]], [...b14, [3, 1]], m14], [twoMin, twoMin, m10]]) {
    assert.throws(() => meet(s, a, s, b), refused("Overflow"));
    assert.throws(() => verifyMeeting(s, a, s, b, m), refused("Overflow"));
  }
  const s6 = new Space(U64_MAX, "counts", "none");
  const m11 = holds(s6, [[U64_MAX - 1n, 1]], s6, [[U64_MAX - 1n, -1]]);
  assert.deepEqual([m11.shared, m11.first, m11.dot], [1, U64_MAX - 1n, "-1"]);
  assert.equal(m11.digest(), "762ad0bf2c583bf68e790f18e2955d689d5903904bfe5e554e2d31c917642f65");
  assert.throws(() => meet(s6, [[U64_MAX, 1]], s6, []), says("OutsideDomain", "slot 18446744073709551615 is not below"));
  const s7 = new Space(1024, "int8", "fnv1a64");
  assert.equal(holds(s7, [[0, 127], [5, -3]], s7, [[5, 2], [9, 127]]).digest(), "e7fc727375980b5ece2696be722bcb255305ce81ad8f52feec053471be2d8765");
  for (const [m, d] of [[new Meeting(S2, 1, 0, BigInt(I128_MAX)), "3001bd8ac168fa4935d046097a114576c814d4eb42d6597e5f5515646fa692ef"],
    [new Meeting(S2, 1, 0, BigInt(I128_MIN)), "a669b47f15a232004c9c52fc6695e60638be8991a68c6b62b0fea3f71f1c6d85"],
    [new Meeting(S2, U64_MAX, U64_MAX, 0), "cf004b0205459fbed8cdd52d444693c96894087055c5ad1dcd898be3c17c693a"]]) {
    assert.equal(m.digest(), d);
    assert.notDeepEqual([...verifyMeeting(s, [[0, 1]], s, [[0, 1]], m)], []);
  }
  const big = new Meeting(S2, U64_MAX, U64_MAX, 0);
  assert.deepEqual([big.shared, big.first], [U64_MAX, U64_MAX]);
});

test("ground.vec.meet: each refusal by its name, in order, and forged meetings told", () => {
  const s = s2();
  const s3 = new Space(1024, "counts", "fnv1a64-signed");
  const s7 = new Space(1024, "int8", "fnv1a64");
  const s16 = new Space(1024, "int16", "fnv1a64");
  const m0 = new Meeting(S2, 0);
  for (const other of [s3, s7]) {
    assert.throws(() => meet(s, [[5000, 1], [1, 1]], other, []), (e) => e.name === "OutsideDomain" && e.reason.includes(other.digest()));
    assert.throws(() => verifyMeeting(s, [], other, [[5000, 1]], m0), (e) => e.name === "OutsideDomain" && e.reason.includes(S2));
  }
  for (const [sp, a, b, words] of [[s, [[1024, 0]], [], "row a, entry 0: slot 1024 is not below the width 1024"],
    [s, [[5, 1], [3, 1]], [], "row a, entry 1: slot 3 does not come after 5"],
    [s7, [[0, 127], [1, 128]], [], "the value 128 passes the coding's top, 127"],
    [s16, [], [[0, -32768]], "row b, entry 0: the value -32768 passes the coding's top, 32767"],
    [s, [[-1, 1]], [], "row a, entry 0: slot -1 is no slot: a slot is a whole number from 0"],
    [s, [], [[1n << 64n, 1]], "row b, entry 0: slot 18446744073709551616 is past every width"], [s, [[0, 1.5]], [], "is not a whole number"],
    [s, [[0]], [], "is not a [slot, value] pair"]]) {
    assert.throws(() => meet(sp, a, sp, b), says("OutsideDomain", words), words);
    assert.throws(() => verifyMeeting(sp, a, sp, b, m0), refused("OutsideDomain"));
  }
  assert.throws(() => meet(s, [[0, 1n << 63n]], s, []), refused("Overflow"));
  for (const [args, words] of [[[S2.toUpperCase(), 0], "not a digest"], [[S2, 0, 3], "no shared slot"],
    [[S2, 0, undefined, 0], "no shared slot"], [[S2, 1, 3], "1 shared slot with no first slot or no dot product"],
    [[S2, 2, undefined, 5], "2 shared slots with no first slot or no dot product"], [[S2, -1], "is below 0"],
    [[S2, 1, 0, 0.5], "is not a whole number"]]) {
    assert.throws(() => new Meeting(...args), says("OutsideDomain", words), words);
  }
  assert.throws(() => new Meeting(S2, 1n << 64n, 0, 0), refused("Overflow"));
  assert.throws(() => new Meeting(S2, 1, 0, 1n << 127n), refused("Overflow"));
  const a = [[164, 3], [320, 2], [842, 1]];
  const b = [[164, 1], [320, 1]];
  const m2 = holds(s, a, s, b);
  const other = S2.slice(0, -1) + "d";
  for (const m of [new Meeting(other, 2, 164, 5), new Meeting(S2, 3, 164, 5), new Meeting(S2, 1, 164, 5),
    new Meeting(S2, 2, 320, 5), new Meeting(S2, 2, 842, 5), new Meeting(S2, 2, 0, 5), new Meeting(S2, 2, 164, 6),
    new Meeting(S2, 2, 164, 4), new Meeting(S2, 2, 164, -5), new Meeting(S2, 0)]) {
    assert.notDeepEqual([...verifyMeeting(s, a, s, b, m)], []);
  }
  assert.deepEqual([...verifyMeeting(s, b, s, a, m2)], []);
  assert.deepEqual([...verifyMeeting(s, [[164, 3], [320, 2], [500, 0], [842, 1]], s, b, m2)], []);
  assert.notDeepEqual([...verifyMeeting(s, a, s, [[164, 1]], m2)], []);
});

test("ground.vec.Int16Vectors: scales read at the ends of their exponent, and the codes at the ends of an i16", () => {
  // e = 2^31 - 1 and e = -2^31, which no f64 or i64 gives: read, and given wherever the value is a 128-bit fraction.
  const hi = Int16Vectors.read(new Uint8Array(Buffer.from("696e743136203120322020202020200a00008000ffffff7fff7f0000", "hex")));
  const lo = Int16Vectors.read(new Uint8Array(Buffer.from("696e743136203120322020202020200a000080000000008001800100", "hex")));
  assert.deepEqual([[...hi.scale(0)], [...lo.scale(0)]], [[8388608, 2147483647], [8388608, -2147483648]]);
  assert.deepEqual([[...hi.row(0)], [...lo.row(0)]], [[32767, 0], [-32767, 1]]);
  assert.equal(hi.digest(), "62e3a4cd864e14c662bd54aa3d8b42996ccd6c818db00d5930e16f627be08a71");
  assert.equal(lo.digest(), "df943148c09719fde4eae8d6a53c011e1d9f15b3fb7742932cf6cb57ef22f6a7");
  assert.equal(hi.similarity(0, lo, 0), "-37776626055132320104448");
  assert.equal(hi.bound(0, lo, 0), "1152921504606846976");
  assert.equal(hi.cosine(0, lo, 0, 62), "-4611686016279773179");
  for (const call of [() => hi.similarity(0, hi, 0), () => lo.bound(0, lo, 0)]) {
    assert.throws(call, says("Overflow", "the similarity of int16 vectors"));
  }
  // A code of -32768, a mantissa one past either end, and zeros with a scale are each refused.
  for (const tail of ["00008000000000000080ff7f", "ffff7f0000000000ff7f0000", "0000000100000000ff7f0000",
    "000000000100000000000000"]) {
    const bytes = Buffer.from("696e743136203120322020202020200a" + tail.slice(0, 24), "hex");
    assert.throws(() => Int16Vectors.read(new Uint8Array(bytes)), refused("OutsideDomain"));
  }
});
