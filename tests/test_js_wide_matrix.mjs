// ground.wide's matrices from Node, against the packed npm package (WIDE-BAREISS): the elimination free of fractions
// under either pivot rule, the solution of a system or its refutation, and the two checkers, held to the worked
// figures, to the laws of the pivot rules and to a model on BigInt fractions.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Elimination, Matrix, Solution, WideInteger, WideRational, eliminate, solve, verifyElimination,
  verifySolution } = ground.wide;
const { Rational } = ground.num;
const RULES = ["first", "fewest_bits"];
const P127 = 2n ** 127n;
const refusal = (name, fields = {}) => (e) => {
  assert.equal(e.name, name);
  for (const [k, v] of Object.entries(fields)) assert.deepEqual(e[k], v);
  return true;
};

// Fractions on BigInt, apart from the library: [numerator, denominator], the denominator positive, in lowest terms.
const abs = (n) => (n < 0n ? -n : n);
const gcd = (a, b) => { [a, b] = [abs(a), abs(b)]; while (b) [a, b] = [b, a % b]; return a; };
const fr = (p, q = 1n) => { [p, q] = [BigInt(p), BigInt(q)]; if (q < 0n) [p, q] = [-p, -q]; const g = gcd(p, q) || 1n; return [p / g, q / g]; };
const add = (a, b) => fr(a[0] * b[1] + b[0] * a[1], a[1] * b[1]);
const mul = (a, b) => fr(a[0] * b[0], a[1] * b[1]);
const sub = (a, b) => add(a, [-b[0], b[1]]);
const div = (a, b) => fr(a[0] * b[1], a[1] * b[0]);
const of = (x) => fr(x.numerator.toBigInt(), x.denominator.toBigInt());
const text = ([p, q]) => (q === 1n ? `${p}` : `${p}/${q}`);
const texts = (values) => values.map((x) => text(of(x)));

/** The determinant by Gaussian elimination on BigInt fractions. */
function determinant(rows) {
  rows = rows.map((r) => [...r]);
  let out = fr(1);
  for (let k = 0; k < rows.length; k++) {
    const p = rows.findIndex((r, i) => i >= k && r[k][0] !== 0n);
    if (p < 0) return fr(0);
    if (p !== k) { [rows[k], rows[p]] = [rows[p], rows[k]]; out = [-out[0], out[1]]; }
    out = mul(out, rows[k][k]);
    for (let i = k + 1; i < rows.length; i++) {
      const f = div(rows[i][k], rows[k][k]);
      rows[i] = rows[i].map((x, j) => sub(x, mul(f, rows[k][j])));
    }
  }
  return out;
}

const entriesOf = (a) => Array.from({ length: a.rows }, (_, i) => Array.from({ length: a.columns }, (_, j) => of(a.entry(i, j))));
const invariants = (e) => JSON.stringify([e.rank, e.pivotColumns, texts(e.reduced), e.nullSpace().map(texts),
  e.determinant === undefined ? null : text(of(e.determinant))]);

/** The laws of an elimination, read on BigInt fractions. */
function holds(a, e) {
  const rows = entriesOf(a), r = e.rank, n = a.columns;
  const [lower, upper, reduced] = [e.lower.map(of), e.upper.map(of), e.reduced.map(of)];
  e.pivotRows.forEach((row, t) => {
    for (let j = 0; j < n; j++) {
      let s = fr(0);
      for (let k = 0; k < r; k++) s = add(s, mul(lower[t * r + k], upper[k * n + j]));
      assert.deepEqual(s, rows[row][j]);
    }
    assert.deepEqual(e.pivotColumns.map((c) => text(reduced[t * n + c])), e.pivotColumns.map((_, s) => (s === t ? "1" : "0")));
  });
  for (const v of e.nullSpace()) {
    for (const row of rows) assert.deepEqual(row.reduce((s, x, j) => add(s, mul(x, of(v[j]))), fr(0)), fr(0));
  }
  assert.equal(r + e.nullSpace().length, n);
  if (a.rows === a.columns) assert.deepEqual(of(e.determinant), determinant(rows));
  assert.deepEqual(verifyElimination(a, e), []);
}

test("ground.wide.eliminate: the worked matrices come out with their digests", () => {
  const hilbert = Array.from({ length: 16 }, (_, k) => `1/${Math.floor(k / 4) + (k % 4) + 1}`);
  const e63 = 2n ** 63n;
  const table = [
    ["M1", 3, 3, [2, 1, 1, 1, 3, 2, 1, 0, 0], 64, 3, [0, 1, 2], [0, 1, 2], "-1", "b4ac20c0cda4b695ac1eb01b120bd3ebf532eb978475c39842db01f3e50e59e8", "9cb96b35f5e19ac89711d8c5ec55fdee1e2ff55dbf4dd750202422e5dba9075b"],
    ["M2", 2, 2, [0, 1, 1, 0], 64, 2, [1, 0], [0, 1], "-1", "8f6634b01f066f282017b59cb56fbfd36563dd56a7a169fe482ab410b0c0a389", "ef7c777797b07511bcf5ec01ea3bff09e71f2ac018317df841aa7dcd51070969"],
    ["M3", 3, 3, [1, 2, 3, 4, 5, 6, 7, 8, 9], 64, 2, [0, 1], [0, 1], "0", "1d404180c9374b103f40fb784332d75d93756c47cf1d47d6617c0643d9308207", "ab26f63f0cfa967363b199ce0030d96c5dc496f85bf4d234aea449617e20a89c"],
    ["M4", 2, 2, ["1/2", "1/3", "1/4", "1/5"], 64, 2, [0, 1], [0, 1], "1/60", "6f3cac651f02e1b1476b99830da7c51cf91952eb3644191f7d24881ee854fbbc", "9f0384872935e899e73eb886a616259f2654c6eb2363c1d6c560eb50676ddee9"],
    ["M5", 3, 3, [0, 1, 2, 0, 3, 4, 5, 6, 7], 64, 3, [2, 0, 1], [0, 1, 2], "-10", "364c4df0cd30038863f1ed7a437db2b660796b80c91047d343a33693cabbe545", "e79d22f77c8612dca83a724caf06a396e2492f97be2aad26788cf98eb7830ae5"],
    ["M6", 2, 4, [1, 2, 0, 3, 2, 4, 1, 7], 64, 2, [0, 1], [0, 2], null, "1b1fcd2a94e4f173c9e1471cae3c91f8c136264a307d3d0f55be0d4caa45f2cc", "a81644287bfb001f8b8e437d38ae6ddabdec1ac30a5c8f0ab66abcc6e54ac7e6"],
    ["M7", 4, 4, hilbert, 64, 4, [0, 1, 2, 3], [0, 1, 2, 3], "1/6048000", "17bc711f57615be72c925ee16920c239d2228f364d51806eacfb283f593e9767", "e51dfaa6f9efc1f72f6c3e9065595ecfe03d0b4a8135b0996af2b22e16aa6115"],
    ["M8", 0, 0, [], 64, 0, [], [], "1", "e4064c457bf88aaea3b85b3c14804c241eee15985c43ac01f7f8a700e68e9605", "7e3a677a12698e5ba177c6c294312a6ccb6c48be3b6c9fcd4ae0784c93e975b4"],
    ["M9", 0, 3, [], 64, 0, [], [], null, "49c43dd7f98addf4ad1e75fd05c1b365686ddcf90697f41a50e6fbe2789c6b11", "b3897686142cef95fb4538338e45384b8e10a5548b89e1a8c2ebf26c38da2bcb"],
    ["M10", 3, 0, [], 64, 0, [], [], null, "04cffd26999411acd0a64f4777b2148a5bb6f6fdbe970806ba161d8828d81437", "c940ff266b583804cb85e61ed1fa6c3b1d1371703c3c04182bec86ebe0f20912"],
    ["M11", 1, 1, [0], 64, 0, [], [], "0", "d727c395643de3d434abab68e35b63c8d6e9b7475e13ea3a7ee78a1f05b63157", "2b8daf01fe04919f2fad1c05d96369dae3e650e8e6d73cf99cc26599c3352a16"],
    ["M12", 1, 1, [-P127], 64, 1, [0], [0], `${-P127}`, "5307bbe9622dcec05ec39dad1568316c7eaa8da1196c92ed568021091f8772e6", "2b5a331f0acf07ed7cfb0ece7ba729f0a54ffdeea2b423cba26107583d8f199e"],
    ["M13", 2, 2, [P127 - 1n, -P127, -P127, P127 - 1n], 2, 2, [0, 1], [0, 1], `${-(2n * P127 - 1n)}`, "9c3361bfdf460e4c05c6c6c73956323382f8e06463e30cc6deffc7df443ade9d", "7781751b1546a32cdde85210c843677a87acc086b2218829fe4488b9ddbaf0e2"],
    ["M14", 3, 2, [1, 1, 1, -1, 2, 0], 64, 2, [0, 1], [0, 1], null, "a7fb4b87af63f4a0aff5f0ee274b19994b49bd54adcbb2a48340209e88b87989", "69ebc6d18af9203457bc0b8bd8674f640eaaf73aa6f79bcd885b0b9ec3620223"],
    ["M15", 2, 2, [e63, e63, e63, -e63], 2, 2, [0, 1], [0, 1], `${-P127}`, "1c97aa0590a1cab3155509959493dbbd97f8ce32c0adf5b21773befd90e7b66b", "780d29dbf41c8974c02b8e90884b0bc7c95d1853f357b700cf5433f55f62565b"],
  ];
  for (const [name, m, n, entries, budget, rank, rows, columns, det, matrixDigest, digest] of table) {
    const a = new Matrix(m, n, entries, budget);
    const e = eliminate(a);
    assert.deepEqual([e.rank, e.pivotRows, e.pivotColumns], [rank, rows, columns], name);
    assert.equal(e.determinant === undefined ? null : e.determinant.toString(), det, name);
    assert.deepEqual([a.digest(), e.digest()], [matrixDigest, digest], name);
    assert.ok(Object.isFrozen(e.lower) && Object.isFrozen(e.pivotRows) && Object.isFrozen(e.nullSpace()), name);
    holds(a, e);
    for (const rule of RULES) assert.equal(invariants(eliminate(a, rule)), invariants(e), name);
    assert.equal(invariants(eliminate(a, null)), invariants(e), name);
    const rebuilt = new Elimination(m, n, e.pivotRows, e.pivotColumns, e.lower, e.upper, e.reduced, e.determinant, budget);
    assert.deepEqual([rebuilt.equals(e), rebuilt.budget, rebuilt.digest()], [true, budget, digest], name);
  }
  const m15 = new Matrix(2, 2, [e63, e63, e63, -e63], 1);
  assert.throws(() => eliminate(m15), refusal("BudgetSpent", { budget: 1 }));
  assert.throws(() => solve(m15, [1, 0]), refusal("BudgetSpent", { budget: 1 }));
});

test("ground.wide.solve: the worked systems come out with their digests", () => {
  const m1 = [2, 1, 1, 1, 3, 2, 1, 0, 0], m3 = [1, 2, 3, 4, 5, 6, 7, 8, 9], m6 = [1, 2, 0, 3, 2, 4, 1, 7];
  const table = [
    ["S1", 2, 2, [2, 1, 1, 3], [3, 5], true, ["4/5", "7/5"], "da971adb784091e48e9b3d9be0cc1fd4f613be3876aa0291d41e0ae709aa99be"],
    ["S2", 2, 2, [1, 2, 2, 4], [1, 3], false, ["-2", "1"], "41c943fcd521743c6a5d2ffe1bd40f2b00c7de748d1b5b951ed217309f63feb8"],
    ["S3", 2, 4, m6, [1, 2], true, ["1", "0", "0", "0"], "f236ba52e236a487516cb2bfec7de18b890b575f9dd39d6dd170605578074230"],
    ["S4", 2, 2, ["1/2", "1/3", "1/4", "1/5"], [1, 1], true, ["-8", "15"], "4df255b7a2fcf7f9aed7f1708b2c477e87a92e55107dac40bf107f2d4f200717"],
    ["S5", 0, 2, [], [], true, ["0", "0"], "44111eabb99ade402e151b2d81412c768cc384009a96f4a67cae0956991653e3"],
    ["S6", 2, 0, [], [0, 5], false, ["0", "1/5"], "0deca1144419e247d8429392f7c7ab80fc6404f52e252fa9c2733867f4c32090"],
    ["S7", 2, 0, [], [0, 0], true, [], "62e8927965d1c395690879fb8954b8a17923b4e580bebd891d8bdf224965ee02"],
    ["S8", 2, 2, [0, 0, 0, 0], [0, 3], false, ["0", "1/3"], "4dd44d63f6942c0d76ce6d569b9cb2f1a1f3817de78836c00be75315dc6828a9"],
    ["S9", 3, 3, m1, [4, 6, 1], true, ["1", "1", "1"], "733caf68efc872ca2c341c40a2dcb204f8eaa9cee2e4b427c858db0414c67c97"],
    ["S10", 3, 3, m3, [6, 15, 24], true, ["0", "3", "0"], "52b5a75f07c055cca7988a1cd2a71589664658967bc78e11f8b9cf6fdf00b0ef"],
    ["S11", 3, 3, m3, [1, 1, 2], false, ["1", "-2", "1"], "2d26ef35f5c0255544b409dd41040077383f071c5bcf7417ebc237fb31cabe5f"],
    ["S12", 2, 3, [1, 1, 1, 1, 1, 1], [5, 4], false, ["1", "-1"], "1376ae669f9a00118b54747aa8e14034716aa9ba183c23f7d46774df7c206d2c"],
    ["S13", 2, 3, [1, -1, 1, 2, 1, -1], [2, 7], true, ["3", "1", "0"], "54844784fc50ff259bd918e12e4c71edc309b991ab9812962c415520c2aa67b5"],
  ];
  for (const [name, m, n, entries, b, solved, v, digest] of table) {
    const a = new Matrix(m, n, entries);
    const got = solve(a, b);
    const want = solved ? Solution.solved(v) : Solution.refuted(v);
    assert.deepEqual([got.equals(want), got.digest(), got.isSolved], [true, digest, solved], name);
    assert.deepEqual([got.point === undefined, got.combination === undefined], [!solved, solved], name);
    assert.deepEqual(texts(solved ? got.point : got.combination), v, name);
    assert.deepEqual(verifySolution(a, b, got), [], name);
    const other = solve(a, b, "fewest_bits");
    assert.deepEqual([other.isSolved, verifySolution(a, b, other)], [solved, []], name);
    if (solved) assert.ok(other.equals(got), name);
    const flipped = solved ? Solution.refuted(v) : Solution.solved(v);
    assert.equal(verifySolution(a, b, flipped).length, 1, name);
  }
  const three = new Matrix(3, 0, []);
  const refuted = solve(three, [0, 5, 0]);
  assert.deepEqual([texts(refuted.combination), refuted.bytes().length, refuted.digest()],
    [["0", "1/5", "0"], 128, "1e7e24d46c8d612e448e705743721539353417e5648054cdff9e121e6cd2b79d"]);
  assert.deepEqual([solve(three, [0, 0, 0]).point, Solution.solved([]).budget], [[], 4096]);
  assert.equal(Solution.solved([new WideRational(1, 2, 3), 1]).budget, 4096);
});

test("ground.wide.eliminate: the laws of the pivot rules on every small matrix and on seeded ones", () => {
  let [matrices, differing] = [0, 0];
  for (let m = 0; m <= 3; m++) {
    for (let n = 0; n <= 3; n++) {
      if (m * n > 6) continue;
      for (let code = 0; code < 4 ** (m * n); code++) {
        const a = new Matrix(m, n, Array.from({ length: m * n }, (_, k) => [-1, 0, 1, 2][Math.floor(code / 4 ** k) % 4]), 4);
        const [first, fewest] = [eliminate(a, "first"), eliminate(a, "fewest_bits")];
        assert.equal(invariants(first), invariants(fewest));
        differing += Number(JSON.stringify(first.pivotRows) !== JSON.stringify(fewest.pivotRows));
        matrices += 1;
        if (code % 13 === 0) { holds(a, first); holds(a, fewest); }
      }
    }
  }
  assert.deepEqual([matrices, differing], [8619, 1983]);
  // Seeded matrices of fractions up to 8 x 8, by a fixed linear congruential sequence.
  let state = 0x5eed0b4en;
  const next = () => { state = (state * 6364136223846793005n + 1442695040888963407n) & ((1n << 64n) - 1n); return state; };
  let [solved, refuted] = [0, 0];
  for (let round = 0; round < 30; round++) {
    const [m, n] = [1 + Number(next() % 8n), 1 + Number(next() % 8n)];
    const entries = Array.from({ length: m * n }, () => (next() % 10n < 3n ? 0 : `${(next() % (2n ** 70n)) - 2n ** 69n}/${1n + next() % (2n ** 40n)}`));
    if (m > 1 && next() % 10n < 3n) entries.splice(n * (m - 1), n, ...entries.slice(0, n));
    const a = new Matrix(m, n, entries);
    const [first, fewest] = [eliminate(a), eliminate(a, "fewest_bits")];
    assert.equal(invariants(first), invariants(fewest));
    holds(a, first);
    holds(a, fewest);
    const b = Array.from({ length: m }, () => Number(next() % 19n) - 9);
    const [x, y] = [solve(a, b), solve(a, b, "fewest_bits")];
    assert.equal(x.isSolved, y.isSolved);
    if (x.isSolved) {
      assert.ok(x.equals(y));
      const point = x.point.map(of);
      entriesOf(a).forEach((row, i) => assert.deepEqual(row.reduce((s, v, j) => add(s, mul(v, point[j])), fr(0)), fr(b[i])));
    }
    assert.deepEqual([verifySolution(a, b, x), verifySolution(a, b, y)], [[], []]);
    [solved, refuted] = [solved + Number(x.isSolved), refuted + Number(!x.isSolved)];
  }
  assert.ok(Math.min(solved, refuted) > 3);
});

test("ground.wide: the rules differ where the design says, and a forgery is refused", () => {
  const a = new Matrix(4, 1, [2, -2, 0, 1]), b = [1, -3, -2, 3];
  assert.deepEqual(texts(solve(a, b).combination), ["-1/2", "-1/2", "0", "0"]);
  assert.deepEqual(texts(solve(a, b, "fewest_bits").combination), ["0", "1/3", "0", "2/3"]);
  const ahead = [1443914797n, 5597297493n, -8246471015n, -905785474n, 5, 5];
  const behind = [9, 1433162668n, 5850832888n, -3307918989n, 4, -4968346840n];
  for (const [entries, refused, answered, rows] of [[ahead, "first", "fewest_bits", [2, 0]], [behind, "fewest_bits", "first", [0, 1]]]) {
    assert.throws(() => eliminate(new Matrix(3, 2, entries, 1), refused), refusal("BudgetSpent", { budget: 1 }));
    const e = eliminate(new Matrix(3, 2, entries, 1), answered);
    assert.deepEqual([e.rank, e.pivotColumns, e.pivotRows], [2, [0, 1], rows]);
    assert.equal(invariants(eliminate(new Matrix(3, 2, entries, 2), refused)), invariants(e));
  }
  const m5 = new Matrix(3, 3, [0, 1, 2, 0, 3, 4, 5, 6, 7]);
  const e = eliminate(m5);
  const parts = () => [[...e.pivotRows], [...e.pivotColumns], [...e.lower], [...e.upper], [...e.reduced], e.determinant];
  for (const [field, at] of [[2, 7], [3, 4], [4, 8]]) {
    const forged = parts();
    forged[field][at] = forged[field][at].add(new WideRational(1));
    assert.notDeepEqual(verifyElimination(m5, new Elimination(3, 3, ...forged)), [], `${field} ${at}`);
  }
  const wrongDet = parts();
  wrongDet[5] = e.determinant.add(new WideRational(1));
  assert.notDeepEqual(verifyElimination(m5, new Elimination(3, 3, ...wrongDet)), []);
  assert.notDeepEqual(verifyElimination(new Matrix(3, 3, [1, 2, 3, 4, 5, 6, 7, 8, 9]), e), []);
  const singular = new Matrix(2, 2, [1, 2, 2, 4]), c = [1, 3];
  for (const y of [[-2, 1, 0], [0, 0], [1, 0], [1, -1]]) assert.notDeepEqual(verifySolution(singular, c, Solution.refuted(y)), [], `${y}`);
  for (const y of [[2, -1], [-4, 2], ["1/3", "-1/6"]]) assert.deepEqual(verifySolution(singular, c, Solution.refuted(y)), [], `${y}`);
  assert.equal(verifySolution(singular, c, Solution.solved([0, 0])).length, 1);
});

test("ground.wide.Matrix: values read as the surface reads exact numbers, and every refusal is named", () => {
  const a = new Matrix(2, 2, [new WideRational(1, 3), new WideInteger(-5), new Rational(7, 2), "-1/9"], 8);
  assert.deepEqual(entriesOf(a).map((r) => r.map(text)), [["1/3", "-5"], ["7/2", "-1/9"]]);
  assert.deepEqual([a.rows, a.columns, a.budget, a.entry(2, 0), a.entry(0, 2)], [2, 2, 8, undefined, undefined]);
  assert.ok(a.equals(new Matrix(2, 2, ["1/3", -5, "3.5", "-1/9"], 64)) && !a.equals(new Matrix(2, 2, [0, 0, 0, 0])));
  const e = eliminate(a, undefined);
  assert.equal(new TextDecoder().decode(e.bytes().slice(0, 32)), "wide elimination 2 2 2 1       \n");
  assert.equal(new TextDecoder().decode(a.bytes().slice(0, 16)), "wide matrix 2 2\n");
  const x = solve(a, [1, 2n]);
  assert.deepEqual([x.budget, new TextDecoder().decode(x.bytes().slice(0, 24))], [8, "wide solution x 2      \n"]);
  assert.equal(new Elimination(2, 3, [], [], [], [], [], null, 5).budget, 5);
  const cases = [
    [() => new Matrix(1, 1, [0.5]), "InexactRefused"],
    [() => new Matrix(1, 1, [2 ** 60]), "InexactRefused"],
    [() => new Matrix(1, 1, [true]), "OutsideDomain", "an exact number"],
    [() => new Matrix(1, 1, [{}]), "OutsideDomain", "an exact number"],
    [() => new Matrix(1, 1, ["1/0"]), "OutsideDomain", "wide rational"],
    [() => new Matrix(1, 1, "1"), "OutsideDomain", "a list of exact numbers"],
    [() => new Matrix(-1, 1, []), "OutsideDomain", "a count"],
    [() => new Matrix(1.5, 1, []), "OutsideDomain", "a count"],
    [() => new Matrix(1, 1, [1], 0), "OutsideDomain", "a wide matrix"],
    [() => new Matrix(1, 1, [1], 1025), "OutsideDomain", "a wide matrix"],
    [() => new Matrix(65, 0, []), "OutsideDomain", "a wide matrix"],
    [() => new Matrix(2, 2, [1, 2, 3]), "OutsideDomain", "a wide matrix"],
    [() => new Matrix(23, 23, new Array(529).fill(0), 1024), "OutsideDomain", "a wide matrix"],
    [() => new Matrix(1, 1, [2n ** 64n], 1), "BudgetSpent"],
    [() => eliminate(new Matrix(1, 1, [1]), "last"), "OutsideDomain", "a pivot rule"],
    [() => solve(new Matrix(1, 1, [1]), [1], 1), "OutsideDomain", "a pivot rule"],
    [() => solve(new Matrix(2, 1, [1, 1]), [1]), "OutsideDomain", "a wide solution"],
    [() => solve(new Matrix(1, 1, [1], 1), [2n ** 64n]), "BudgetSpent"],
    [() => verifySolution(new Matrix(2, 1, [1, 1]), [1], Solution.solved([1])), "OutsideDomain", "a wide solution"],
    [() => Solution.solved(0), "OutsideDomain", "a list of exact numbers"],
    [() => new Elimination(2, 3, [], [], [], [], [], 1), "OutsideDomain", "a wide elimination"],
    [() => new Elimination(2, 2, [], [], [], [], [], undefined), "OutsideDomain", "a wide elimination"],
    [() => new Elimination(1, 1, [-1], [0], [1], [1], [1], 1), "OutsideDomain", "a count"],
    [() => new Elimination(1, 1, 0, [0], [1], [1], [1], 1), "OutsideDomain", "the pivot rows"],
    [() => new Elimination(1, 1, [0], [0], [1], [2n ** 64n], [1], 1, 1), "BudgetSpent"],
  ];
  cases.forEach(([call, name, operation], k) => {
    assert.throws(call, refusal(name, operation === undefined ? {} : { operation }), `${k}`);
  });
  assert.equal(new Matrix(64, 64, new Array(4096).fill(0)).bytes().length, 24 + 4096 * 32);
  assert.equal(new Matrix(22, 22, new Array(484).fill(0), 1024).budget, 1024);
});
