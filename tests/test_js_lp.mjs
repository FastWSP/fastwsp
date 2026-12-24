// Rows with strict ones from Node (LP-STRICT), against the packed npm package: the worked systems give the answers
// Rust and Python pin, each proved; a forged answer is given the same reasons, word for word; the canonical bytes
// and their digests are the ones Node's own SHA-256 gives; and every refusal keeps its name.
//
// tools/npm.sh packs the package, unpacks it beside a copy of this file and runs: node --test test_js_lp.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { feasible, feasibleBytes, feasibleDigest, feasibleRead, verifyFeasible } = ground.lp;

const TOP = (1n << 127n) - 1n;
const LOW = -(1n << 127n);
// The one system the source states, to be shown to have no point: Dantzig 1963, p. 144, problem 7, each relation
// multiplied by -1.
const DANTZIG = [[[-1, 1], -2], [[1, -1], 1], [[-1, 0], 0], [[0, -1], 0]];
const BETWEEN = [[[1], 25], [[-1], -32]];
const EDGE = [[[1], 1], [[-1], -1]];
const OPEN = [[[1], 1], [[-1], 0]];
const CORNER = [[[1, 1], 2], [[-1, 0], -1], [[0, -1], -1]];

// [rows, marks, the answer]
const CASES = [
  [DANTZIG, [false, false, false, false], ["none", ["1", "1", "0", "0"]]],
  [DANTZIG, [true, true, true, true], ["none", ["1/2", "1/2", "0", "0"]]],
  [BETWEEN, [false, false], ["none", ["1", "1"]]],
  [EDGE, [true, true], ["none", ["1/2", "1/2"]]],
  [EDGE, [false, false], ["point", ["1"], "1"]],
  [EDGE, [true, false], ["none", ["1", "1"]]],
  [OPEN, [true, true], ["point", ["1/2"], "1/2"]],
  [[], [], ["point", [], "1"]],
  [[[[], 0]], [true], ["none", ["1"]]],
  [[[[], 0]], [false], ["point", [], "1"]],
  [[[[], -1]], [false], ["none", ["1"]]],
  [CORNER, [true, false, false], ["none", ["1", "1", "1"]]],
  [CORNER, [false, false, false], ["point", ["1", "1"], "1"]],
  [[[[1], 0], [[-1], -1]], [true, true], ["none", ["1/2", "1/2"]]],
  [[[[1], "1/3"], [[-1], "-1/4"]], [true, true], ["point", ["7/24"], "1/24"]],
  [[[[0], 0]], [true], ["none", ["1"]]],
  [[[[TOP], TOP]], [true], ["point", [`${TOP - 1n}/${TOP}`], "1"]],
  [[[[1], TOP], [[-1], -TOP]], [false, false], ["point", [`${TOP}`], "1"]],
  [[[[1], TOP], [[-1], -TOP]], [true, false], ["none", ["1", "1"]]],
  [[[[1], LOW]], [false], ["point", [`${LOW}`], "1"]],
  [[[[2], TOP], [[-2], -TOP]], [false, false], ["point", [`${TOP}/2`], "1"]],
];

const refusal = (run, name, fields = {}) => {
  assert.throws(run, (e) => {
    assert.equal(e.name, name, e.message);
    for (const [key, value] of Object.entries(fields)) assert.equal(e[key], value);
    return true;
  });
};

test("ground.lp.feasible: the worked systems give their answers, and verifyFeasible passes each", () => {
  for (const [rows, strict, want] of CASES) {
    const answer = feasible(rows, strict);
    assert.deepEqual(answer, want);
    assert.deepEqual(verifyFeasible(rows, strict, answer), []);
  }
  // The gap is the largest up to 1: the rows lowered by a little more than it have no point.
  assert.deepEqual(feasible([[[1], "499/1000"], [[-1], "-501/1000"]], [false, false]), ["none", ["1", "1"]]);
});

test("ground.lp.verifyFeasible: a forged answer is given its reasons, word for word", () => {
  const [no, first] = [[false, false], [true, false]];
  for (const [rows, strict, answer, reasons] of [
    [BETWEEN, no, ["none", [-1, -1]], ["y[0] = -1 is negative", "y[1] = -1 is negative", "Σ y_r β_r = 7 is above zero"]],
    [BETWEEN, no, ["none", [1, 2]], ["the rows combined by y are not 0"]],
    [OPEN, no, ["none", [1, 1]], ["Σ y_r β_r = 1 is above zero"]],
    [EDGE, no, ["none", [1, 1]], ["Σ y_r β_r = 0 and y uses no strict row"]],
    [EDGE, first, ["none", [0, 0]], ["Σ y_r β_r = 0 and y uses no strict row"]],
    [BETWEEN, no, ["point", [25], 1], ["x does not meet row 1: a · x = -25 > -32"]],
    [EDGE, first, ["point", [1], 1], ["x does not meet strict row 0 by the gap: a · x + gap = 2 > 1"]],
    [EDGE, no, ["point", [1], 0], ["the gap 0 is not above zero"]],
    [EDGE, no, ["point", [1], "-1/2"], ["the gap -1/2 is not above zero"]],
    [EDGE, no, ["point", [1, 1], 1], ["x has 2 entries for 1 variables"]],
    [EDGE, no, ["none", [1]], ["y has 1 entries for 2 rows"]],
    [BETWEEN, no, ["none", [2n, "2"]], []],
    [OPEN, [true, true], ["point", ["1/4"], "1/4"], []],
  ]) assert.deepEqual(verifyFeasible(rows, strict, answer), reasons);
});

test("ground.lp: an answer that does not read is a reason to the checker and a refusal to the bytes", () => {
  for (const [unread, reason] of [
    ["point", "the answer is not an array"],
    [[], "the answer is empty"],
    [[1, [1]], "the answer's tag is not text"],
    [["maybe", [1]], 'an answer tagged "maybe"'],
    [["point", [1]], "a point answer has 2 parts, not 3"],
    [["none", [1], 1], "a none answer has 3 parts, not 2"],
    [["point", [0.5], 1], "the point of a point answer is not a list of exact numbers"],
    [["point", [1], 0.5], "the gap of a point answer is not an exact number"],
    [["none", [0.5, 1]], "the multipliers of a none answer is not a list of exact numbers"],
  ]) {
    assert.deepEqual(verifyFeasible(EDGE, [false, false], unread), [`the answer does not read: ${reason}`]);
    for (const write of [feasibleBytes, feasibleDigest]) {
      refusal(() => write(unread), "OutsideDomain",
        { operation: "rows with strict ones", reason: `the answer does not read: ${reason}` });
    }
  }
});

test("ground.lp: what rows with strict ones refuse keeps its name and its words", () => {
  const answer = ["none", []];
  for (const [rows, strict, reason] of [
    [[[[1], 1]], [], "1 rows and 0 marks"],
    [[], [true], "0 rows and 1 marks"],
    [[[[1], 1], [[1, 1], 1]], [false, false], "row 1 has 2 coefficients for 1 variables"],
    [[[[1], 1], [[1, 1], 1]], [false], "2 rows and 1 marks"],
  ]) {
    for (const run of [() => feasible(rows, strict), () => verifyFeasible(rows, strict, answer)]) {
      refusal(run, "OutsideDomain", { operation: "rows with strict ones", reason });
    }
  }
  // One row of 1,021 numbers is past the limit; one of 1,020 is decided; the checker has no limit.
  const zeros = (n) => new Array(n).fill(0);
  refusal(() => feasible([[zeros(1021), 0]], [false]), "OutsideDomain",
    { reason: "1 rows of 1021 numbers need more than 1048576 cells" });
  assert.deepEqual(feasible([[zeros(1020), 0]], [false]), ["point", new Array(1020).fill("0"), "1"]);
  assert.deepEqual(verifyFeasible([[zeros(1021), 0]], [false], ["point", zeros(1021), 1]), []);
  // A number past 128 bits, in a step of the program or in a sum of the checker's.
  refusal(() => feasible([[[LOW], 0]], [true]), "Overflow");
  refusal(() => feasible([[[TOP, 0], 1], [[0, TOP], 1], [[-1, -1], -1]], [false, false, true]), "Overflow");
  // The checker's sums are exact past 128 bits: a part past them is compared, never refused.
  assert.deepEqual(verifyFeasible([[[TOP], 0]], [false], ["point", [2], 1]),
    [`x does not meet row 0: a · x = ${2n * TOP} > 0`]);
  assert.deepEqual(verifyFeasible([[[TOP], 0], [[TOP], 0]], [false, false], ["none", [1, 1]]),
    ["the rows combined by y are not 0", "Σ y_r β_r = 0 and y uses no strict row"]);
  assert.deepEqual(verifyFeasible([[[1], TOP]], [true], ["point", [TOP], 1]),
    [`x does not meet strict row 0 by the gap: a · x + gap = ${TOP + 1n} > ${TOP}`]);
  // TOP/2 - TOP over the common denominator 2 passes 128 bits and is still exact; by two halves the rows are refuted.
  const between = [[[1], TOP], [[-1], -TOP]];
  assert.deepEqual(verifyFeasible(between, [true, false], ["none", ["1/2", 1]]), ["the rows combined by y are not 0"]);
  assert.deepEqual(verifyFeasible(between, [true, false], ["none", ["1/2", "1/2"]]), []);
  // A part of a sum may pass 128 bits where the whole fits: the whole is what is compared.
  assert.deepEqual(verifyFeasible([[[TOP, TOP, -TOP], TOP]], [false], ["point", [1, 1, 1], 1]), []);
  assert.deepEqual(verifyFeasible([[[TOP, TOP, -TOP], TOP]], [false], ["point", [1, -1, 1], 1]), []);
  // Every answer feasible gives is passed, where a product of the checker's passes 128 bits; and rows turned round
  // are decided the same, since they are taken in one order of their own.
  for (const [rows, strict] of [[[[[0, 1], LOW], [[1n << 126n, -1], TOP]], [false, true]],
    [[[[1n << 62n, 1n << 62n], 1n << 62n], [[TOP, 0], (1n << 64n) - 1n]], [false, false]]]) {
    const answer = feasible(rows, strict);
    assert.equal(answer[0], "point");
    assert.deepEqual(verifyFeasible(rows, strict, answer), []);
  }
  assert.deepEqual(feasible([[[1], 0], [[LOW], 0]], [false, false]), ["point", ["0"], "1"]);
  assert.deepEqual(feasible([[[LOW], 0], [[1], 0]], [false, false]), ["point", ["0"], "1"]);
  // A number that 128 bits do not hold is refused in the rows, and in an answer it does not read.
  for (const wide of [1n << 127n, -(1n << 127n) - 1n, `1/${1n << 127n}`]) {
    refusal(() => feasible([[[wide], 1]], [false]), "Overflow");
    refusal(() => verifyFeasible([[[1], wide]], [false], ["none", [1]]), "Overflow");
    assert.deepEqual(verifyFeasible([[[1], 1]], [false], ["none", [wide]]),
      ["the answer does not read: the multipliers of a none answer is not a list of exact numbers"]);
    assert.deepEqual(verifyFeasible([[[1], 1]], [false], ["point", [1], wide]),
      ["the answer does not read: the gap of a point answer is not an exact number"]);
    refusal(() => feasibleBytes(["point", [wide], 1]), "OutsideDomain",
      { reason: "the answer does not read: the point of a point answer is not a list of exact numbers" });
  }
  assert.deepEqual(feasibleRead(feasibleBytes(["none", [TOP, LOW, `1/${TOP}`]])), ["none", [`${TOP}`, `${LOW}`, `1/${TOP}`]]);
  // A mark that is not true or false, marks that are no array, and a number that is no exact number.
  refusal(() => feasible(EDGE, [1, 0]), "OutsideDomain", { reason: "1 is not true or false" });
  refusal(() => feasible(EDGE, "no"), "OutsideDomain");
  refusal(() => feasible([[[0.5], 1]], [false]), "InexactRefused");
});

test("ground.lp.feasibleBytes, feasibleRead, feasibleDigest: the bytes and digests are the ones stated", () => {
  const sha = (data) => createHash("sha256").update(data).digest("hex");
  for (const [answer, length, header, digest] of [
    [["none", ["1", "1"]], 80, "feasible none 2\n", "f4a52b0fb2b43aaad7ff344dd02c1cd624585dd13be1d69d09f9ba653703c76c"],
    [["point", ["1/2"], "1/2"], 88, "feasible point 1       \n",
      "d42f7d5b353a9a950d47f8981253e23a8e03c6cdc452a3e7d802025cf5e3b7db"],
    [["point", [], "1"], 56, "feasible point 0       \n", "c67006a67b6f584bd15ae8e84bf9589106e1db8d40c338a74ce6d47d602120cd"],
    [["point", [`${LOW}`], "1"], 88, "feasible point 1       \n",
      "3446534c41ceb30648cb9ef472e739a9b713e72cbf4e96e397fbe95a803edf69"],
    [["none", []], 16, "feasible none 0\n", "99209302dd1bcae9d29bfd07cf8a64dd4519fea34dbfb12ea64bcaa9817c7b21"],
  ]) {
    const data = feasibleBytes(answer);
    assert.ok(data instanceof Uint8Array);
    assert.equal(data.length, length);
    assert.equal(Buffer.from(data.subarray(0, header.length)).toString("latin1"), header);
    assert.equal(feasibleDigest(answer), digest);
    assert.equal(sha(data), digest);
    assert.deepEqual(feasibleRead(data), answer);
  }
  for (const [, , answer] of CASES) {
    const data = feasibleBytes(answer);
    assert.deepEqual(feasibleRead(data), answer);
    assert.equal(feasibleDigest(answer), sha(data));
  }
  // The second, whole: the header, then 1, 2, 1, 2, each in 16 bytes, little-endian.
  const whole = Buffer.concat([Buffer.from("feasible point 1       \n"),
    ...[1, 2, 1, 2].map((v) => Buffer.from([v, ...new Array(15).fill(0)]))]);
  const good = feasibleBytes(["point", ["1/2"], "1/2"]);
  assert.deepEqual(Buffer.from(good), whole);
  // Bytes that are not exactly an answer's are refused, whatever is wrong with them.
  const text = (t) => new TextEncoder().encode(t);
  const first = (num, den) => { const b = Uint8Array.from(good); b[24] = num; b[40] = den; return b; };
  for (const data of [new Uint8Array(0), text("feasible none 1\n"), text("feasible none 99999999999999999999999\n"),
    text("feasible none 0 \n"), text("feasible none 00\n"), text("feasible some 0\n"), good.subarray(0, 87),
    Uint8Array.from([...good, 0]), first(2, 4), first(1, 0)]) {
    refusal(() => feasibleRead(data), "OutsideDomain", { operation: "reading an answer for rows with strict ones" });
  }
  // A count that no length can keep: past the 32 bits of this build's word, at it, and where 32 bytes a number
  // pass it; and the same in 64 bits. Each with no number after it, padded, and with one number after it.
  for (const head of ["feasible none 4294967296", "feasible none 4294967295", "feasible point 4294967295",
    "feasible point 4294967294", "feasible none 134217728", "feasible none 134217727", "feasible point 134217727",
    "feasible point 134217728", "feasible none 18446744073709551616", "feasible none 18446744073709551615",
    "feasible point 18446744073709551615", "feasible none 576460752303423488", "feasible none -1",
    "feasible none +1", "feasible  none 1", "feasible none"]) {
    const padded = head + " ".repeat((8 - ((head.length + 1) % 8)) % 8) + "\n";
    for (const data of [text(head + "\n"), text(padded), Uint8Array.from([...text(padded), ...new Array(32).fill(0)]),
      Uint8Array.from([...text(padded), 1, ...new Array(15).fill(0), 1, ...new Array(15).fill(0)])]) {
      refusal(() => feasibleRead(data), "OutsideDomain", { operation: "reading an answer for rows with strict ones" });
    }
  }
  // No single changed byte reads as an answer written in other bytes.
  for (let at = 0; at < good.length; at += 1) {
    for (const value of [0, 1, 2, 0x20, 0x30, 0x80, 0xff]) {
      if (good[at] === value) continue;
      const changed = Uint8Array.from(good);
      changed[at] = value;
      let answer;
      try { answer = feasibleRead(changed); } catch (e) { assert.equal(e.name, "OutsideDomain"); continue; }
      assert.deepEqual(feasibleBytes(answer), changed);
    }
  }
});
