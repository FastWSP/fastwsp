// Formulas over linear comparisons from Node (LOGIC-FORMULA), against the packed npm package: the worked texts give
// the canonical text, the digest, the answers, the base rows and the clauses Rust and Python pin; the digest is the
// one Node's own SHA-256 gives for the canonical text; the rows of literals are what ground.lp.feasible takes; and
// every refusal keeps its name and, for a text that does not read, the number and the reason of each line.
//
// tools/npm.sh packs the package, unpacks it beside a copy of this file and runs: node --test test_js_logic.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { canonical, clauses, digest, rows, value } = ground.logic;

const TOP = (1n << 127n) - 1n;
const LOW = -(1n << 127n);
const LIMIT = 1 << 20;
const T1 = "whole n\nreal x\nstatement p\nc1: n <= 25\nc2: n >= 32\nc3: p implies x < 100\nc4: not (2 n - 3 x = 1 or p)\n";
const T3 = "whole n\nc1: n <= 25\nc2: n >= 32\n";
const LOOSE = "real x\nreal y\n\na:  ((1 x+ 2/4 y>=0.50))";
const TIDY = "real x\nreal y\na: x + 1/2 y >= 1/2\n";
const ENDS = `real x\na: ${LOW} x <= 0\n`;

// [text, the length of its canonical text, its digest]
const DIGESTS = [
  ["", 0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"],
  [T1, 102, "e29ed5513951970af04cdbbce4121a6a08236bc17ae750adb3d943b492a22aed"],
  [TIDY, 34, "a414fee8853048875d3e791cc05d4e36210b85291397be0489f5e0d3657895bb"],
  [ENDS, 58, "8c8ac1912965d3dcc59f081216956fd8f80befcf9fb41b31b29957868231bb29"],
  [T3, 32, "79e57dc9a32d1fb975abe3cddb23c6422eef9a11c83fd03aa6f5869f8b48ae29"],
];

const T1_ROWS = [[["1", "0"], "25", false], [["1", "0"], "32", true], [["0", "1"], "100", true],
  [["2", "-3"], "1", false], [["2", "-3"], "1", true]];
const T1_CLAUSES = [[-7, -1, 4], [7, 1], [7, -4], [-8, 5], [-8, -6], [8, -5, 6], [-9, 8, 1], [9, -8], [9, -1]];

// [the line after four declarations, the reason line 5 is refused for]
const HEAD = "statement a\nstatement b\nreal x\nreal y\n";
const UNREAD = [
  ["a", "neither a declaration nor a claim"],
  ["real x", "x is declared twice"],
  ["a: x <= 1", "a is declared twice"],
  ["c: z <= 1", "z is not declared"],
  ["c: c", "c is not declared"],
  ["c: 2 a <= 1", "a is a statement, not a number"],
  ["c: 1/0 x <= 1", "1/0 is not a number"],
  ["c: x", "a comparison needs one of <= < >= > = !="],
  ["c: (x + 1) <= 2", "a comparison needs one of <= < >= > = !="],
  ["real and", "and is not a name"],
  ["real 2", "2 is not a name"],
  ["real z w", "unexpected w"],
  ["c: a iff b iff a", "unexpected iff"],
  ["c: 2 x y <= 1", "unexpected y"],
  ["c: (a", "unexpected end of line"],
  ["c: " + "not ".repeat(64) + "a", "nested deeper than 64"],
  ["c: " + "(".repeat(65) + "a" + ")".repeat(65), "nested deeper than 64"],
  ["c: a\tand b", "a control character"],
  ["c: a\r", "a control character"],
];

function refused(run, name, fields = {}) {
  assert.throws(run, (e) => {
    assert.equal(e.name, name);
    for (const [key, want] of Object.entries(fields)) assert.deepEqual(e[key], want);
    return true;
  });
}

test("ground.logic.canonical and digest: each text has its canonical text and the digest Node gives", () => {
  for (const [text, length, pinned] of DIGESTS) {
    const tidy = canonical(text);
    assert.equal(tidy, text);
    assert.equal(Buffer.from(tidy).length, length);
    assert.equal(digest(text), pinned);
    assert.equal(createHash("sha256").update(tidy).digest("hex"), pinned);
  }
  assert.equal(canonical(LOOSE), TIDY);
  assert.equal(canonical(canonical(LOOSE)), TIDY);
  assert.equal(digest(LOOSE), digest(TIDY));
  assert.equal(canonical("real x\na:0.50x>=-x+2/4"), "real x\na: 1/2 x >= -x + 1/2\n");
  assert.equal(canonical("statement p\nstatement q\nreal x\nc:(p and q)and not(x-1>=-x)\n"),
    "statement p\nstatement q\nreal x\nc: (p and q) and not x - 1 >= -x\n");
  assert.equal(canonical("statement é\nreal ２\nc: é or 3２<=1"), "statement é\nreal ２\nc: é or 3 ２ <= 1\n");
  for (const text of ["", "\n", "   \n\n  "]) assert.equal(canonical(text), "");
  assert.notEqual(digest("real x\nreal y\na: 1/2 y + x >= 1/2\n"), digest(TIDY));
  const ends = `real x\na: ${LOW} x + ${TOP} - ${TOP} x >= ${LOW}\nb: ${TOP} = ${TOP} x\n`;
  assert.equal(canonical(ends), ends);
  assert.deepEqual(value(ends, [], [0]), [true, false]);
  refused(() => canonical(`real x\na: ${TOP + 1n} x <= 0\nb: x <= ${LOW - 1n}\n`), "GrammarError",
    { errors: [[2, `${TOP + 1n} is not a number`], [3, `${LOW - 1n} is not a number`]] });
});

test("ground.logic.value: each claim's answer at a full assignment", () => {
  assert.deepEqual(value(T1, [true], [30, 50]), [false, false, true, false]);
  assert.deepEqual(value(T1, [false], [2, "1/2"]), [true, false, true, true]);
  assert.deepEqual(value(T1, [false], [2n, 1]), [true, false, true, false]);
  assert.deepEqual(value("", [], []), []);
  assert.deepEqual(value("real x\na: 2 x = 1\n", [], ["1/2"]), [true]);
  for (const [statements, numbers, reason] of [
    [[true], ["1/2", 0], "n is whole and was given 1/2"],
    [[], [1, 0], "0 truths for 1 declared statements"],
    [[true, true], [1, 0], "2 truths for 1 declared statements"],
    [[true], [1], "1 numbers for 2 declared numbers"],
  ]) {
    refused(() => value(T1, statements, numbers), "OutsideDomain", { operation: "reading claims", reason });
  }
  refused(() => value(T1, [true], [1, 0.5]), "InexactRefused");
  refused(() => value(T1, [1], [1, 0]), "OutsideDomain");
  refused(() => value(T1, true, [1, 0]), "OutsideDomain");
  refused(() => value(ENDS, [], [2]), "Overflow", { operation: "reading claims" });
  assert.deepEqual(value(ENDS, [], [1]), [true]);
});

test("ground.logic.clauses: the base rows, the definitions, the clauses and one literal a claim", () => {
  assert.deepEqual(clauses(T1), [1, T1_ROWS, 3, T1_CLAUSES, [2, -3, 7, -9]]);
  assert.deepEqual(clauses(T3), [0, [[["1"], "25", false], [["1"], "32", true]], 0, [], [1, -2]]);
  assert.deepEqual(clauses(""), [0, [], 0, [], []]);
  assert.deepEqual(clauses(LOOSE), [0, [[["2", "1"], "1", true]], 0, [], [-1]]);
  assert.deepEqual(clauses("real x\nreal y\na: -1/2 x + 1/3 y < 1/4\n"), [0, [[["3", "-2"], "-3/2", false]], 0, [], [-1]]);
  assert.deepEqual(clauses(`real x\na: ${TOP} x <= 0\n`), [0, [[["1"], "0", false]], 0, [], [1]]);
  const same = [0, [[["0"], "1", false]], 0, [], [1]];
  assert.deepEqual(clauses("real x\na: x + 1 <= x + 2\n"), same);
  assert.deepEqual(clauses("real x\na: 2 x + 2 <= 2 x + 4\n"), same);
  assert.deepEqual(clauses("real x\na: x = 1\nb: 2 != 2 x\n"),
    [0, [[["1"], "1", false], [["1"], "1", true]], 2, [[-3, 1], [-3, -2], [3, -1, 2], [-4, 2, -1], [4, -2], [4, 1]], [3, 4]]);
  assert.deepEqual(clauses("statement p\nstatement q\nreal x\na: p and q and x <= 1\nb: p iff x <= 1\n"),
    [2, [[["1"], "1", false]], 2,
      [[-4, 1], [-4, 2], [-4, 3], [4, -1, -2, -3], [-5, -1, 3], [-5, 1, -3], [5, 1, 3], [5, -1, -3]], [4, 5]]);
  for (const text of [ENDS, `real x\na: ${TOP} x + ${TOP} x <= 0\n`, `real x\na: 1/${TOP} x <= ${TOP}\n`]) {
    refused(() => clauses(text), "Overflow", { operation: "reading claims" });
  }
  const text = (claims) => Array.from({ length: 1024 }, (_, j) => `real x${j}\n`).join("")
    + Array.from({ length: claims }, (_, j) => `c${j}: x${j} <= 1\n`).join("");
  refused(() => clauses(text(1024)), "OutsideDomain", { reason: "1024 rows of 1024 numbers are over 1048576 cells" });
  const found = clauses(text(1023));
  assert.deepEqual([found[1].length, found[1][0][0].length, found[4].length], [1023, 1024, 1023]);
});

test("ground.logic.rows: the rows of literals are what ground.lp.feasible takes", () => {
  const [found, strict] = rows(T3, [1, -2]);
  assert.deepEqual([found, strict], [[[["1"], "25"], [["-1"], "-32"]], [false, false]]);
  assert.deepEqual(ground.lp.feasible(found, strict), ["none", ["1", "1"]]);
  const [other, marks] = rows(T3, [-1, 2n]);
  assert.deepEqual([other, marks], [[[["-1"], "-25"], [["1"], "32"]], [true, true]]);
  assert.equal(ground.lp.feasible(other, marks)[0], "point");
  assert.deepEqual(rows(T1, []), [[], []]);
  assert.deepEqual(rows(T1, [6, -5]), [[[["2", "-3"], "1"], [["-2", "3"], "-1"]], [true, true]]);
  for (const [literals, bad] of [[[3], 3], [[0], 0], [[1, -3], -3], [[2 ** 31], 2 ** 31], [[-(2 ** 31)], -(2 ** 31)],
    [[-(2 ** 31) - 1], -(2 ** 31) - 1], [[0, 2 ** 40], 0], [[1, 2 ** 40, 0], 2 ** 40]]) {
    refused(() => rows(T3, literals), "OutsideDomain", { operation: "reading claims", reason: `${bad} is not a base row` });
  }
  for (const literal of [1, 7, 9, 10]) refused(() => rows(T1, [literal]), "OutsideDomain");
  refused(() => rows(T3, new Array(LIMIT).fill(1)), "OutsideDomain",
    { reason: "1048576 rows of 1 numbers are over 1048576 cells" });
  refused(() => rows(T3, [1n << 127n]), "Overflow");
  refused(() => rows(T3, [1.5]), "OutsideDomain");
  refused(() => rows(T3, 1), "OutsideDomain");
  const edge = `real x\nreal y\na: x ${LOW} y <= 0\n`;
  assert.deepEqual(rows(edge, [1]), [[[["1", `${LOW}`], "0"]], [false]]);
  refused(() => rows(edge, [-1]), "Overflow", { operation: "reading claims" });
});

test("ground.logic: a text that does not read is refused with every line, and one past the limit before it is read", () => {
  refused(() => canonical("real x\nc: y <= 1\nreal x\nd: x <\n"), "GrammarError",
    { errors: [[2, "y is not declared"], [3, "a declaration after a claim"], [4, "unexpected end of line"]] });
  for (const [line, reason] of UNREAD) {
    for (const call of [canonical, digest, clauses, (t) => value(t, [], []), (t) => rows(t, [2 ** 40])]) {
      refused(() => call(`${HEAD}${line}\n`), "GrammarError", { errors: [[5, reason]] });
    }
  }
  assert.equal(canonical(" ".repeat(LIMIT)), "");
  refused(() => canonical(" ".repeat(LIMIT + 1)), "OutsideDomain",
    { operation: "reading claims", reason: "a text of 1048577 bytes is over 1048576" });
  refused(() => digest("real x\na: " + "0.1+".repeat(200_000) + "x <= 1\n"), "OutsideDomain",
    { reason: "the value's text is over 1048576 bytes" });
});
