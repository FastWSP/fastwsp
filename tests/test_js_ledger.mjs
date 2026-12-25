// measure.ledger's claim records, rulings and exposures from Node, against the packed npm package: the worked examples'
// bytes and digests the ones Rust and Python give, the checkers on true and forged values, a count past 2^53 as a
// BigInt, and each refusal by its name.
import assert from "node:assert/strict";
import { test } from "node:test";
import { measure } from "@fastwsp/fastwsp";

const { Chain, Claim, Exposure, Ruling, Succession, exposure, firstBreak, inForce, verifyClaim, verifyExposure,
  verifyInForce } = measure.ledger;
const refused = (name) => (e) => e instanceof Error && e.name === name;
const bytes = (t) => new TextEncoder().encode(t);
const ZERO = "0".repeat(64);
const EMPTY = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const A = "270787297be224f1d06403db1c5bd33c79995fdb7ed414ba58f3660b3acd82f1";
const B = "51d32302b8c93e30ce48bfa3e3ca734bd47c2fe081153bc26debf9692cdc4630";
const C = "4e0d6785d4a49d16204dd5409c9ffe72605e554bc5c560a1733503d7abd326c4";
const D = "0292bb7115ad7bb7a56443556794d307393706784c2683235535cb98547d0c0f";
const E = "8b2a519d2ccc33c81644401f0d62cd7616b674987da29d8e966c0ac41f7c26d1";
const F = "61a167dc6b939351dce0f0597528675c5a2dca8a29e86c302621caa70c9ed110";
const G = "5704dc3735d02808e6ccd259632320ded3c5b85428800d194af59a25ac7e2a9b";
const rulings = () => [["rate", ZERO, "1/4"], ["rate", A, "1/5"], ["rate", A, "1/6"], ["rate", B, "1/8"],
  ["other", ZERO, "x"], ["rate", E, "1/7"], ["rate", ZERO, "1/3"]].map(([k, p, b]) => new Ruling(k, p, b));

test("measure.ledger.Claim: the worked examples C1 to C5, chained and checked", () => {
  const c1 = new Claim(bytes("2 + 2 = 4"), new Uint8Array(), "sum", "holds", []);
  assert.deepEqual([c1.claimBytes, c1.certificate, c1.certificateBytes, c1.verdict, [...c1.reasons]],
    [9, EMPTY, 0, "holds", []]);
  assert.equal(c1.bytes().length, 355);
  assert.equal(c1.digest(), "712b834b28c3c1f3eadfc220fef14df9c74a878524874b5d98723793364beec9");
  const c2 = new Claim(bytes("every row is met"), bytes("x 1/2\ngap 1/3\n"), "lp::verify_feasible", "refused",
    ["row 2 is not met", "the gap is not\nabove zero"]);
  assert.equal(c2.digest(), "b42f9b529e1ab1d82973943fef82c29c27aba708e37f477185c1c6df7add48ac");
  const c3 = new Claim(new Uint8Array(), new Uint8Array(), "c", "unevaluated", ["Overflow"]);
  assert.equal(c3.digest(), "ddd9203641058faa14c86558bd22bc3058a5df3669f32b5b81f3a32172a61da7");
  const c4 = new Claim(bytes("a shape"), bytes("no node"), "shape", "nothing", []);
  assert.equal(c4.digest(), "986019719ad9ea6800aa567ece0174565d7abd60a72b14a2d67e27486ccdf86b");
  const chain = new Chain();
  const first = chain.append(c1.kind, c1.fields());
  assert.deepEqual(first, c1.bytes());
  const second = chain.append(c2.kind, c2.fields());
  assert.equal(chain.head, "7f075f1d4a69732a30a76c9f647d8e5d11f1cf2bbcb3281df305d047faa7fa73");
  const end = chain.end();
  assert.equal(chain.head, "028ac708354e3a368a3df109e00db20d0420ffb0c3b5cf39bf0d25fd5a9ed491");
  assert.equal(firstBreak([first, second, end]), null);
  assert.deepEqual([...verifyClaim(first, bytes("2 + 2 = 4"), new Uint8Array(), "sum", "holds", [])], []);
  assert.ok(verifyClaim(first, bytes("2 + 2 = 5"), new Uint8Array(), "sum", "holds", []).length > 0);
  assert.ok(verifyClaim(first, bytes("2 + 2 = 4"), new Uint8Array(), "sum", "nothing", []).length > 0);
  assert.ok(Object.isFrozen(c2.reasons));
});

test("measure.ledger.Ruling and inForce: the successions S1 to S8, each checked", () => {
  const [r1, r2, r3, r4, r5, r6, r7] = rulings();
  assert.deepEqual(rulings().map((r) => r.id), [A, B, C, D, E, F, G]);
  assert.equal(Ruling.read(r2.bytes()).id, B);
  const answer = (list, key = "rate") => {
    const s = inForce(list, key);
    assert.deepEqual([...verifyInForce(list, key, s)], []);
    return s;
  };
  const s1 = answer([]);
  assert.deepEqual([s1.standing, s1.replaces, [...s1.ids], s1.inForce], ["absent", undefined, [], undefined]);
  assert.equal(s1.digest(), "324afda2b59eeeee99b1e3264a3597da98a4796fa287cb4becfeeb3375a8bae2");
  for (const list of [[r1, r2], [r2, r1], [r1, r2, r1]]) {
    const s3 = answer(list);
    assert.deepEqual([[...s3.ids], s3.inForce], [[A, B], B]);
    assert.equal(s3.digest(), "1467da4582620a8bed5c562c6a898e3a80f8d29e38e824b8452001c144427149");
  }
  assert.equal(answer([r4, r1, r2]).digest(), "1db28569a90556dd2f2effc0ce135f6c8f1ef142516725bdad876d9c8b80a8f3");
  const s5 = answer([r1, r2, r3]);
  assert.deepEqual([s5.standing, s5.replaces, [...s5.ids]], ["fork", A, [C, B]]);
  assert.equal(answer([r2]).digest(), "6ab5d96b7d6d2d641054a34702a819d6416c9f8fe57f2c6d400c4eb19d1979f8");
  assert.equal(answer([r1, r7]).digest(), "9f74bf16e2e9660d678f992345acece2a0be71bee287f571d42fd01aceef598e");
  assert.equal(answer([r1, r6, r5]).digest(), "55b59441dd55439bb7198957a5150fec6ba1b53591df4d0d116c4fe6c7e0d4f6");
  assert.equal(answer([r1, r6, r5], "other").digest(),
    "2e3b4186fffceb297e99dd2b449a4efc8d3cb0c2ec3de402d6dc83be9516be65");
  for (const forged of [new Succession("rate", "chain", undefined, [A, B]), new Succession("rate", "absent", null, []),
    new Succession("rate", "fork", A, [C, B]), new Succession("rate", "missing", A, [B])]) {
    assert.ok(verifyInForce([r1, r2, r4], "rate", forged).length > 0);
  }
  // The rulings handed in are read, not taken: each is still there after the call.
  assert.equal(r1.id, A);
});

test("measure.ledger.exposure: the worked examples E1 to E9, and a count past 2^53 as a BigInt", () => {
  const check = (calls, differ) => {
    const [c, d] = [calls.map(bytes), differ.map(bytes)];
    const e = exposure(c, d);
    assert.deepEqual([...verifyExposure(c, d, e)], []);
    return e;
  };
  const e1 = check(["a", "b", "a", "c"], ["a", "z"]);
  assert.deepEqual([[...e1.counts], e1.exposed, e1.met, e1.sight, e1.share, e1.calls], [[2, 0], 2, 1, "exposed", "1/2", 4]);
  assert.equal(e1.digest(), "69b13d2705eb7ee42ebe10affa95738d14f22edc12225f07cbcdd2876f6afd30");
  assert.equal(check(["b", "c"], ["a"]).digest(), "085257dd59b6c2ff03a4d6e4c6c9ad128490f75626cdebc2f6b60ad9b13b58ef");
  const e3 = check([], ["a"]);
  assert.deepEqual([e3.share, e3.sight], [undefined, "blind"]);
  assert.equal(check(["a"], []).digest(), "bd6e1e544f4874167b21431f4934dee8d3f8a595e76bdfb408821b21f9bdc1cd");
  assert.equal(check([], []).digest(), "28c72421da885bbb8612b518e96499a842a211030c4f78cde7e882bf096975c8");
  assert.equal(check([""], [""]).digest(), "26ad0792851d1f8d41511498949bcce77b1eaaa1dfac613d63c02d36f1973c6a");
  assert.equal(check(["a", "b", "c", "a", "b", "a"], ["c", "a", "b"]).digest(),
    "3462c8673cdc226afa176d926baeecc784d9de1e17dcd2c60de7c13e5f632390");
  const e9 = exposure([new Uint8Array([0xff, 0]), bytes("a\n")], [bytes("a\n"), new Uint8Array([0xff, 0]), bytes("a")]);
  assert.equal(e9.digest(), "fbf38914ba23ff60568a4d495574495d48e62ddaa1f3b110894ab50830eed278");
  const top = 2n ** 64n - 1n;
  const big = new Exposure(top, EMPTY, EMPTY, [top - 1n]);
  assert.deepEqual([big.calls, big.exposed, big.share], [top, top - 1n, "18446744073709551614/18446744073709551615"]);
  assert.ok(verifyExposure([bytes("a")], [bytes("a")], new Exposure(2, e1.callsDigest, e1.differDigest, [1])).length > 0);
});

test("measure.ledger: each refusal by its name", () => {
  for (const word of ["true", "Holds", ""]) {
    assert.throws(() => new Claim(new Uint8Array(), new Uint8Array(), "c", word, []), refused("OutsideDomain"));
    assert.throws(() => new Succession("k", word, undefined, []), refused("OutsideDomain"));
  }
  assert.throws(() => new Claim(new Uint8Array(), new Uint8Array(), "", "holds", []), refused("OutsideDomain"));
  assert.throws(() => new Claim(new Uint8Array(), new Uint8Array(), "c", "holds", ["x"]), refused("OutsideDomain"));
  assert.throws(() => new Claim(new Uint8Array(), new Uint8Array(), "c", "refused", []), refused("OutsideDomain"));
  assert.throws(() => new Claim(new Uint8Array(), new Uint8Array(), "c", "refused", [1]), refused("OutsideDomain"));
  assert.throws(() => new Ruling("", ZERO, "b"), refused("OutsideDomain"));
  assert.throws(() => new Ruling("k", A.toUpperCase(), "b"), refused("OutsideDomain"));
  assert.throws(() => Ruling.read(new Uint8Array()), refused("OutsideDomain"));
  assert.throws(() => inForce([new Ruling("k", ZERO, "b")], ""), refused("OutsideDomain"));
  assert.throws(() => inForce([bytes("a ruling")], "k"), refused("OutsideDomain"));
  assert.throws(() => new Succession("k", "chain", undefined, [A, A]), refused("OutsideDomain"));
  assert.throws(() => new Succession("k", "fork", A, [B]), refused("OutsideDomain"));
  assert.throws(() => exposure([bytes("a")], [bytes("a"), bytes("a")]), refused("OutsideDomain"));
  assert.throws(() => exposure(["a"], []), refused("OutsideDomain"));
  assert.throws(() => new Exposure(0, "", EMPTY, []), refused("OutsideDomain"));
  assert.throws(() => new Exposure(2n ** 64n - 1n, EMPTY, EMPTY, [2n ** 64n - 1n, 1]), refused("Overflow"));
  assert.throws(() => new Exposure(1, EMPTY, EMPTY, [2]), refused("OutsideDomain"));
  for (const bad of [1.5, true, -1, "1"]) {
    assert.throws(() => new Exposure(bad, EMPTY, EMPTY, []), refused("OutsideDomain"));
  }
  assert.throws(() => new Exposure(2n ** 64n, EMPTY, EMPTY, []), refused("Overflow"));
});

test("measure.ledger: the caps at their edge and one past, and counts at their extremes", () => {
  const none = new Uint8Array();
  const most = new Array(4096).fill("r");
  assert.deepEqual([...verifyClaim(new Claim(none, none, "c", "refused", most).bytes(), none, none, "c", "refused",
    most)], []);
  assert.throws(() => new Claim(none, none, "c", "refused", [...most, "r"]), refused("OutsideDomain"));
  assert.throws(() => verifyClaim(none, none, none, "c", "refused", [...most, "r"]), refused("OutsideDomain"));
  const long = ["x".repeat(2 ** 20 - 1)];
  assert.equal(new Claim(none, none, "c", "unevaluated", long).reasons[0].length, 2 ** 20 - 1);
  assert.throws(() => new Claim(none, none, "cc", "unevaluated", long), refused("OutsideDomain"));
  const chain = [];
  let before = ZERO;
  for (let i = 0; i < 65536; i += 1) {
    const r = new Ruling("rate", before, String(i));
    chain.push(r);
    before = r.id;
  }
  const s = inForce(chain, "rate");
  assert.deepEqual([s.standing, s.ids.length, s.inForce], ["chain", 65536, before]);
  assert.deepEqual([...verifyInForce([...chain].reverse(), "rate", s)], []);
  assert.throws(() => inForce([...chain, chain[0]], "rate"), refused("OutsideDomain"));
  assert.throws(() => verifyInForce([...chain, chain[0]], "rate", s), refused("OutsideDomain"));
  const half = chain.slice(0, 40000);
  assert.equal(inForce(half, "rate").standing, "chain");
  assert.throws(() => inForce([...half, ...half], "rate"), refused("OutsideDomain"));
  const arg = (i) => new Uint8Array([i >> 8, i & 255]);
  const differ = Array.from({ length: 32768 }, (_, i) => arg(i));
  const blind = exposure([], differ);
  assert.deepEqual([blind.sight, blind.counts.length, blind.share], ["blind", 32768, undefined]);
  assert.throws(() => exposure([], [...differ, new Uint8Array([1, 2, 3])]), refused("OutsideDomain"));
  assert.throws(() => exposure(new Array(32769).fill(arg(0)), differ), refused("OutsideDomain"));
  const full = exposure([...differ].reverse(), differ);
  assert.deepEqual([full.exposed, full.met, full.share], [32768, 32768, "1"]);
  const top = 2n ** 64n - 1n;
  for (const [counts, share] of [[[top], "1"], [[1], "1/18446744073709551615"], [[0, top - 1n], top - 1n + "/" + top]]) {
    assert.equal(new Exposure(top, EMPTY, EMPTY, counts).share, share);
  }
  assert.deepEqual([...new Exposure(top, EMPTY, EMPTY, [2n ** 53n, 0]).counts], [2n ** 53n, 0]);
  assert.equal(new Exposure(0, EMPTY, EMPTY, [0]).sight, "blind");
  assert.throws(() => new Exposure(top, EMPTY, EMPTY, [2n ** 63n, 2n ** 63n]), refused("Overflow"));
  for (const [bad, name] of [[2n ** 64n, "Overflow"], [2n ** 127n - 1n, "Overflow"], [-1, "OutsideDomain"],
    [-(2n ** 127n), "OutsideDomain"], [1.5, "OutsideDomain"], [true, "OutsideDomain"]]) {
    assert.throws(() => new Exposure(4, EMPTY, EMPTY, [bad]), refused(name));
  }
  // The calls are read before the counts, as in Python.
  assert.throws(() => new Exposure(-1, EMPTY, EMPTY, [1.5]), (e) => refused("OutsideDomain")(e) && /-1/.test(e.reason));
  assert.throws(() => new Exposure(1, EMPTY, EMPTY, [2]), (e) => e.reason === "the counts sum to 2, above 1 call");
});
