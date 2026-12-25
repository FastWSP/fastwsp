// ground.wide from Node, against the packed npm package: whole numbers and fractions of any size under a budget of
// 64-bit limbs, against JavaScript's own BigInt.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground, measure } from "@fastwsp/fastwsp";

const { DigitDivision, Division, Root, WideInteger, WideRational, checkDivision, checkFraction, checkNearest, checkRoot,
  divideDigits } = ground.wide;
const MIN = -(2n ** 127n), MAX = 2n ** 127n - 1n, TOP = 2n ** 262144n - 1n;
const EXTREMES = [MIN, MIN + 1n, -(2n ** 64n), -1n, 0n, 1n, 2n ** 64n, MAX - 1n, MAX];
const abs = (n) => (n < 0n ? -n : n);
const euclid = (n, d) => { const r = ((n % abs(d)) + abs(d)) % abs(d); return [(n - r) / d, r]; };
const gcd = (a, b) => { [a, b] = [abs(a), abs(b)]; while (b) [a, b] = [b, a % b]; return a; };
const refusal = (name, fields = {}) => (e) => {
  assert.equal(e.name, name);
  for (const [k, v] of Object.entries(fields)) assert.deepEqual(e[k], v);
  return true;
};
const hex = (bytes) => Buffer.from(bytes).toString("hex");
const digits = (n, bits) => { const out = []; for (let v = BigInt(n); v; v >>= BigInt(bits)) out.push(v & ((1n << BigInt(bits)) - 1n)); return BigUint64Array.from(out); };

test("ground.wide.WideInteger: arithmetic agrees with BigInt at the extremes", () => {
  for (const a of [...EXTREMES, TOP, -TOP]) {
    const x = new WideInteger(a, 4096);
    assert.equal(x.toBigInt(), a);
    if (abs(a) < TOP || a > 0n) assert.equal(x.toString(), a.toString());
    assert.equal(WideInteger.parse(a.toString(), 4096).toBigInt(), a);
    assert.deepEqual([x.signum, x.bits, x.limbs, x.budget],
      [Number(a > 0n) - Number(a < 0n), abs(a).toString(2).length * Number(a !== 0n), Math.ceil(abs(a).toString(2).length * Number(a !== 0n) / 64), 4096]);
    assert.equal(x.neg().toBigInt(), -a);
    for (const b of EXTREMES) {
      const y = new WideInteger(b.toString(), 4096);
      assert.equal(x.gcd(y).toBigInt(), gcd(a, b));
      assert.equal(x.compare(y), Number(a > b) - Number(a < b));
      assert.equal(x.equals(y), a === b);
      if (abs(a) < TOP) {
        assert.equal(x.add(y).toBigInt(), a + b);
        assert.equal(x.sub(y).toBigInt(), a - b);
        assert.equal(x.mul(y).toBigInt(), a * b);
      }
      if (b !== 0n) {
        const d = x.divRem(y);
        assert.deepEqual([d.quotient.toBigInt(), d.remainder.toBigInt()], euclid(a, b));
        if (abs(a) < TOP) assert.equal(checkDivision(x, y, d), true);
      }
    }
  }
});

test("ground.wide.WideInteger: every pair of small values divides as Euclid says, and a wrong pair is refused", () => {
  const one = new WideInteger(1);
  for (let a = -20; a <= 20; a++) {
    for (let b = -20; b <= 20; b++) {
      const [x, y] = [new WideInteger(a), new WideInteger(BigInt(b))];
      assert.deepEqual([x.add(y).toString(), x.sub(y).toString(), x.mul(y).toString()], [`${a + b}`, `${a - b}`, `${a * b}`]);
      if (b === 0) {
        assert.throws(() => x.divRem(y), refusal("OutsideDomain", { operation: "wide division" }));
        continue;
      }
      const d = x.divRem(y);
      assert.deepEqual([d.quotient.toBigInt(), d.remainder.toBigInt()], euclid(BigInt(a), BigInt(b)));
      assert.equal(checkDivision(x, y, d), true);
      assert.equal(checkDivision(x, y, new Division(d.quotient.add(one), d.remainder.sub(y))), false);
      assert.equal(checkDivision(x, y, new Division(d.quotient, d.remainder.add(one))), false);
    }
  }
  assert.throws(() => checkDivision(one, new WideInteger(0), new Division(one, one)), refusal("OutsideDomain", { operation: "wide division" }));
});

test("ground.wide.WideInteger: a budget is stated and never passed", () => {
  for (const budget of [0, 4097]) {
    assert.throws(() => new WideInteger(1, budget), refusal("OutsideDomain", { operation: "wide budget" }));
    assert.throws(() => new WideInteger(1).withBudget(budget), refusal("OutsideDomain", { operation: "wide budget" }));
  }
  assert.throws(() => new WideInteger(1, -1), refusal("OutsideDomain"));
  assert.throws(() => new WideInteger(MAX, 1), refusal("BudgetSpent", { budget: 1 }));
  assert.throws(() => new WideInteger(MAX, 2).withBudget(1), refusal("BudgetSpent", { budget: 1 }));
  assert.throws(() => WideInteger.parse(MAX.toString(), 1), refusal("BudgetSpent", { budget: 1 }));
  assert.throws(() => new WideInteger(TOP + 1n, 4096), refusal("BudgetSpent", { budget: 4096 }));
  assert.throws(() => new WideInteger(TOP, 4096).add(new WideInteger(1, 4096)), refusal("BudgetSpent", { budget: 4096 }));
  const narrow = new WideInteger(2n ** 64n, 2);
  assert.throws(() => narrow.mul(narrow), refusal("BudgetSpent", { budget: 2 }));
  const wide = narrow.withBudget(3);
  assert.equal(wide.mul(wide).toString(), "340282366920938463463374607431768211456");
  assert.deepEqual([new WideInteger(1).budget, wide.mul(narrow.withBudget(5)).budget, new WideInteger(5, 3).add(new WideInteger(1, 1)).budget], [64, 3, 1]);
  // C(7785, 30), each step an exact division.
  let c = new WideInteger(1);
  for (let i = 0; i < 30; i++) c = c.mul(new WideInteger(7785 - i)).divRem(new WideInteger(i + 1)).quotient;
  assert.equal(c.toString(), "1948950396057842392681500460678181161040496324591323594173385667839390036805507218352");
  assert.deepEqual([c.bits, c.limbs], [281, 5]);
});

test("ground.wide.WideInteger: text and bytes are read strictly, and the digests are Python's", () => {
  for (const text of ["", "+1", "1.5", " 1", "1/2", "\uff11", "1\uff11"]) {
    assert.throws(() => WideInteger.parse(text), refusal("GrammarError", { errors: [[1, `${JSON.stringify(text)} is not a whole number`]] }));
  }
  assert.deepEqual([new WideInteger("-0").toString(), new WideInteger("0007").toString()], ["0", "7"]);
  const head = (text) => hex(new TextEncoder().encode(text.padEnd(23) + "\n"));
  const vectors = [
    [0n, head("wide integer 0 0"), "06fa855ad1466571f9e8611b84ebeeb0f38d1020c06b0a3d62140353bc526e0e"],
    [-1n, head("wide integer - 1") + "0100000000000000", "da267325386de507e6485c934a62073e6abfdbeb3681ce4adc8c4ec949a061b0"],
    [MIN, head("wide integer - 2") + "00000000000000000000000000000080", "7ff8bb302c89684623f36bf361e58bebb696441e8d83b6311681b14ffe3d2a3d"],
    [MAX, head("wide integer + 2") + "ffffffffffffffffffffffffffffff7f", "8753dff40f8621cf6a611ecb7e237f15e4a502ef7a593b73271ce8317861a5fc"],
  ];
  for (const [n, bytes, digest] of vectors) {
    const x = new WideInteger(n);
    assert.deepEqual([hex(x.bytes()), x.digest()], [bytes, digest]);
    const read = WideInteger.read(x.bytes(), 2);
    assert.deepEqual([read.equals(x), read.budget, read.digest()], [true, 2, digest]);
  }
  const one = new WideInteger(-1).bytes();
  for (const wrong of [new Uint8Array(0), one.slice(0, -1), Uint8Array.from([...one, 0]), Uint8Array.from([...one.slice(0, 24), 0, 0, 0, 0, 0, 0, 0, 0])]) {
    assert.throws(() => WideInteger.read(wrong), refusal("OutsideDomain", { operation: "reading a wide integer" }));
  }
  assert.throws(() => WideInteger.read(new WideInteger(MAX).bytes(), 1), refusal("BudgetSpent", { budget: 1 }));
  assert.throws(() => new WideInteger(1.5), refusal("InexactRefused"));
  assert.throws(() => new WideInteger(2 ** 60), refusal("InexactRefused"));
  assert.throws(() => new WideInteger(null), refusal("OutsideDomain"));
});

test("ground.wide.divideDigits: every division of base 4 is right, and the rare steps are counted", () => {
  const seen = [0, 0, 0, 0];
  for (let v = 4; v < 64; v++) {
    const dv = digits(v, 2);
    for (let u = 0; u < 1024; u++) {
      const d = divideDigits(digits(u, 2), dv, 2);
      assert.deepEqual([d.quotient, d.remainder], [digits(Math.floor(u / v), 2), digits(u % v, 2)]);
      seen[0] += d.addBacks > 0;
      seen[1] += d.corrections > 0;
      seen[2] = Math.max(seen[2], d.addBacks);
      seen[3] = Math.max(seen[3], d.corrections);
      d.free();
    }
  }
  assert.deepEqual(seen, [5321, 26551, 2, 7]);
});

test("ground.wide.divideDigits: the add-back runs at every digit size, and what is not a digit list is refused", () => {
  const run = (u, v, bits) => {
    const d = divideDigits(BigUint64Array.from(u), BigUint64Array.from(v), bits);
    assert.ok(d instanceof DigitDivision);
    return [[...d.quotient], [...d.remainder], d.corrections, d.addBacks];
  };
  assert.deepEqual(run([3n, 0n, 1n << 63n], [1n, 0n, 1n << 61n], 64), [[3n], [0n, 0n, 1n << 61n], 0, 1]);
  assert.deepEqual(run([3n, 0n, 8n], [1n, 0n, 2n], 4), [[3n], [0n, 0n, 2n], 0, 1]);
  assert.deepEqual(run([3n, 0n, 4n], [1n, 0n, 1n], 3), [[3n], [0n, 0n, 1n], 0, 1]);
  assert.deepEqual(run([0n, 0n, 0n, 1n], [1n, 0n, 1n], 4), [[15n], [1n, 15n], 1, 1]);
  assert.deepEqual(run([0n, 0n, 0n, 1n], [2n, 0n, 1n], 4), [[15n], [2n, 14n], 2, 0]);
  assert.deepEqual(run([0n, 0n, 1n, 1n], [1n, 1n, 1n], 4), [[15n], [1n, 0n, 1n], 2, 1]);
  assert.deepEqual(run([2n ** 64n - 1n, 2n ** 64n - 1n], [2n ** 64n - 1n], 64), [[1n, 1n], [], 0, 0]);
  for (const [u, v, bits] of [[[1n], [1n], 0], [[1n], [1n], 65], [[4n], [1n], 2], [[1n], [0n, 0n], 4], [[1n], [], 4]]) {
    assert.throws(() => run(u, v, bits), refusal("OutsideDomain", { operation: "digit division" }));
  }
  assert.throws(() => divideDigits(new BigUint64Array(262145), BigUint64Array.from([1n]), 4), refusal("BudgetSpent", { budget: 262144 }));
});

test("ground.wide.WideRational: a fraction is held in lowest terms, and its arithmetic is exact", () => {
  const half = new WideRational(6, -4);
  assert.deepEqual([half.toString(), half.numerator.toString(), half.denominator.toString(), half.budget], ["-3/2", "-3", "2", 64]);
  assert.equal(half.equals(WideRational.parse("-1.5")), true);
  const third = new WideRational("1", 3n);
  assert.deepEqual([half.add(third), half.sub(third), half.mul(third), half.div(third), half.neg(), new WideRational(5)].map(String),
    ["-7/6", "-11/6", "-1/2", "-9/2", "3/2", "5"]);
  assert.deepEqual([half.compare(third), third.compare(half), half.compare(half), half.equals(third)], [-1, 1, 0, false]);
  assert.equal(checkFraction(new WideInteger(6), new WideInteger(-4), half), true);
  assert.equal(checkFraction(new WideInteger(6), new WideInteger(4), half), false);
  for (const zero of [() => new WideRational(1, 0), () => WideRational.parse("1/0"), () => half.div(new WideRational(0)),
    () => checkFraction(new WideInteger(1), new WideInteger(0), half)]) {
    assert.throws(zero, refusal("OutsideDomain", { operation: "wide rational" }));
  }
  for (const text of ["", "1/-2", "+1", "1/", ".5", "\uff11", "1/\uff11", "1.\uff11"]) {
    assert.throws(() => WideRational.parse(text), refusal("GrammarError", { errors: [[1, `${JSON.stringify(text)} is not a rational number`]] }));
  }
  assert.throws(() => new WideRational(0.5), refusal("InexactRefused"));
  // The ends of a Rational go wide and back.
  for (const n of EXTREMES) {
    for (const d of [1n, 3n, MAX]) {
      const x = WideRational.fromRational(`${n}/${d}`, 2);
      assert.equal(x.toRational().toString(), new ground.num.Rational(n, d).toString());
      assert.equal(x.budget, 2);
    }
  }
  assert.throws(() => WideRational.fromRational(MAX, 1), refusal("BudgetSpent", { budget: 1 }));
});

test("ground.wide.WideRational: the budget holds for each part of the reduced result, and the bytes are Python's", () => {
  const step = new WideRational(7, 8, 2);
  let power = new WideRational(1, 1, 2);
  for (let i = 0; i < 42; i++) power = power.mul(step);
  assert.deepEqual([power.denominator.bits, power.budget], [127, 2]);
  assert.throws(() => power.mul(step), refusal("BudgetSpent", { budget: 2 }));
  assert.deepEqual([power.div(power).toString(), power.sub(power).toString()], ["1", "0"]);
  assert.throws(() => power.withBudget(1), refusal("BudgetSpent", { budget: 1 }));
  // A part of a fraction's text is read whole before the fraction is reduced, up to 8,192 limbs: 2^524288, the first
  // number of 8,193 limbs, has 157,827 digits.
  const [fits, past] = ["9".repeat(157826), "9".repeat(157828)];
  assert.equal(WideRational.parse(`${fits}/${fits}`, 1).toString(), "1");
  assert.throws(() => WideRational.parse(`${past}/${past}`, 1), refusal("BudgetSpent", { budget: 8192 }));
  assert.throws(() => WideRational.parse(`0.${past}`, 4096), refusal("BudgetSpent", { budget: 8192 }));
  assert.throws(() => WideRational.parse(`${fits}/7`, 4096), refusal("BudgetSpent", { budget: 4096 }));
  assert.equal(WideRational.parse(`${"0".repeat(200000)}6/4`, 1).toString(), "3/2");
  let wide = power.withBudget(9);
  for (let i = 0; i < 6; i++) wide = wide.mul(step.withBudget(9));
  assert.equal(wide.toString(), "36703368217294125441230211032033660188801/22300745198530623141535718272648361505980416");
  assert.deepEqual([wide.numerator.limbs, wide.denominator.limbs, wide.bytes().length, wide.budget], [3, 3, 72, 9]);
  assert.equal(wide.digest(), "1e6ce6fbf9806bccaa4afeae876117a274f61aeb6ed39bec8ea3047d84d9098a");
  assert.throws(() => wide.toRational(), refusal("Overflow", { operation: "narrowing a wide rational" }));
  const half = new WideRational(6, -4);
  assert.equal(hex(half.bytes()), hex(new TextEncoder().encode("wide rational - 1 1    \n")) + "03000000000000000200000000000000");
  assert.equal(half.digest(), "9c1ce996c82ffa3eb2c18f8d183b6489b55fe3daec535081e46523984da2b65a");
  assert.equal(new WideRational(0).digest(), "67b4c00dbabddf259026ca974a514d7b5fb362c50659419128f01ad2d1142747");
  const read = WideRational.read(half.bytes(), 3);
  assert.deepEqual([read.equals(half), read.budget], [true, 3]);
  const bytes = half.bytes();
  for (const wrong of [new Uint8Array(0), bytes.slice(0, -1), Uint8Array.from([...bytes.slice(0, 24), 2, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0])]) {
    assert.throws(() => WideRational.read(wrong), refusal("OutsideDomain", { operation: "reading a wide rational" }));
  }
  assert.equal(new WideRational(1, 3).add(new WideRational(1, 2n ** 130n)).toString(),
    "1361129467683753853853498429727072845827/4083388403051261561560495289181218537472");
  // A check whose own product passes the ceiling is refused, never passed.
  const top = new WideInteger(TOP, 4096);
  assert.throws(() => checkFraction(top, top, wide), refusal("BudgetSpent", { budget: 4096 }));
  assert.equal(checkFraction(top, top, new WideRational(1)), true);
});

test("ground.wide.WideInteger: the worked numbers of Brent & Zimmermann (2010) come out, by the printed page", () => {
  // Page 16, the example of Algorithm 1.6 (BasecaseDivRem): A by B gives the quotient Q and the remainder R.
  const [A, B, Q, R] = [766970544842443844n, 862664913n, 889071217n, 778334723n];
  const [x, y] = [new WideInteger(A), new WideInteger(B)];
  const d = x.divRem(y);
  assert.deepEqual([d.quotient.toBigInt(), d.remainder.toBigInt()], [Q, R]);
  assert.equal(checkDivision(x, y, d), true);
  // Through the one kernel wherever the divisor holds two digits or more.
  for (let bits = 1; bits <= 29; bits++) {
    const k = divideDigits(digits(A, bits), digits(B, bits), bits);
    assert.deepEqual([k.quotient, k.remainder], [digits(Q, bits), digits(R, bits)]);
    k.free();
  }
  // Page 3, a product, and page 4, 123 by 456.
  assert.equal(new WideInteger(6006004009001003n).mul(new WideInteger(7001002001007n)).toBigInt(),
    42048046085072086042070010021n);
  assert.equal(new WideInteger(123).mul(new WideInteger(456)).toBigInt(), 56088n);
  // Page 30, the first steps of Euclid's algorithm, and the pairs that may take the place of the first.
  const [a, b] = [new WideInteger(427419669081n), new WideInteger(321110693270n)];
  const first = a.divRem(b);
  assert.deepEqual([first.quotient.toBigInt(), first.remainder.toBigInt()], [1n, 106308975811n]);
  const second = b.divRem(first.remainder);
  assert.deepEqual([second.quotient.toBigInt(), second.remainder.toBigInt()], [3n, 2183765837n]);
  assert.equal(first.remainder.divRem(second.remainder).quotient.toBigInt(), 48n);
  const s = new WideInteger(-148).mul(a).add(new WideInteger(197).mul(b));
  const t = new WideInteger(441).mul(a).sub(new WideInteger(587).mul(b));
  assert.deepEqual([s.toBigInt(), t.toBigInt()], [695550202n, 97115231n]);
  const common = a.gcd(b).toBigInt();
  assert.deepEqual([first.remainder.gcd(second.remainder).toBigInt(), s.gcd(t).toBigInt()], [common, common]);
});

const isqrt = (n) => { if (n < 2n) return n; let x = 1n << BigInt(Math.ceil(n.toString(2).length / 2)); for (;;) { const y = (x + n / x) >> 1n; if (y >= x) return x; x = y; } };
const bitsOf = (x) => { const v = new DataView(new ArrayBuffer(8)); v.setFloat64(0, x); return v.getBigUint64(0); };
const fromBits = (b) => { const v = new DataView(new ArrayBuffer(8)); v.setBigUint64(0, BigInt.asUintN(64, b)); return v.getFloat64(0); };
const LARGEST = (2n ** 53n - 1n) * 2n ** 971n, LIMIT = 2n ** 1024n - 2n ** 970n;

test("ground.wide.WideInteger.sqrtRem: the floor of the square root with its remainder, and checkRoot", () => {
  const cases = [[0n, 0n, 0n], [1n, 1n, 0n], [2n, 1n, 1n], [3n, 1n, 2n], [4n, 2n, 0n], [2n ** 64n - 1n, 4294967295n, 8589934590n],
    [2n ** 64n, 4294967296n, 0n], [MAX, 13043817825332782212n, 9119501915260492783n], [2n ** 254n, 2n ** 127n, 0n],
    [123456789n, 11111n, 2468n], [TOP, 2n ** 131072n - 1n, 2n ** 131073n - 2n]];
  for (const [n, s, r] of cases) {
    const x = new WideInteger(n, 4096);
    const root = x.sqrtRem();
    assert.ok(root instanceof Root);
    assert.deepEqual([root.root.toBigInt(), root.remainder.toBigInt()], [s, r]);
    assert.equal(checkRoot(x, root), true);
  }
  assert.equal(new WideInteger(TOP, 4096).sqrtRem().root.limbs, 2048);
  for (let n = 0n; n < 3000n; n++) {
    const root = new WideInteger(n).sqrtRem();
    const s = isqrt(n);
    assert.deepEqual([root.root.toBigInt(), root.remainder.toBigInt()], [s, n - s * s]);
  }
  // Past 2^53, where a number is a BigInt: a square, one less and one more.
  for (const s of [2n ** 27n + 1n, 2n ** 53n + 1n, 2n ** 64n + 3n, 2n ** 1000n + 7n]) {
    for (const [n, root, rest] of [[s * s, s, 0n], [s * s - 1n, s - 1n, 2n * s - 2n], [s * s + 1n, s, 1n]]) {
      const got = new WideInteger(n, 4096).sqrtRem();
      assert.deepEqual([got.root.toBigInt(), got.remainder.toBigInt()], [root, rest]);
    }
  }
  const one = new WideInteger(2n ** 64n - 1n, 1).sqrtRem();
  assert.deepEqual([one.root.budget, one.remainder.budget], [1, 1]);
  const w = (n) => new WideInteger(n);
  assert.deepEqual([checkRoot(w(17), new Root(w(4), w(1))), checkRoot(w(17), new Root(w(3), w(8))),
    checkRoot(w(17), new Root(w(5), w(-8))), checkRoot(w(16), new Root(w(4), w(0)))], [true, false, false, true]);
  for (let n = 0; n < 60; n++) {
    const passed = [];
    for (let s = -2; s < 10; s++) for (let r = -2; r < 18; r++) if (checkRoot(w(n), new Root(w(s), w(r)))) passed.push([s, r]);
    const s = Number(isqrt(BigInt(n)));
    assert.deepEqual(passed, [[s, n - s * s]]);
  }
  for (const n of [-1n, MIN, -TOP]) {
    assert.throws(() => new WideInteger(n, 4096).sqrtRem(), refusal("OutsideDomain", { operation: "a wide square root" }));
    assert.throws(() => checkRoot(new WideInteger(n, 4096), new Root(w(0), w(0))),
      refusal("OutsideDomain", { operation: "a wide square root" }));
  }
});

test("ground.wide.WideRational.nearestF64: the nearest float bit for bit, a tie to the even one, and checkNearest", () => {
  const q = (n, d = 1n) => new WideRational(n, d, 4096);
  const cases = [[q(0n), 0n], [q(1n, 3n), 0x3fd5555555555555n], [q(1n, 10n), 0x3fb999999999999an], [q(-1n, 10n), 0xbfb999999999999an],
    [q(2n ** 53n + 1n), 0x4340000000000000n], [q(2n ** 53n + 3n), 0x4340000000000002n], [q(MAX), 0x47e0000000000000n],
    [q(MIN), 0xc7e0000000000000n], [q(2n ** 64n - 1n), 0x43f0000000000000n], [q(LARGEST), 0x7fefffffffffffffn],
    [q(LIMIT - 1n), 0x7fefffffffffffffn], [q(1n, 2n ** 1074n), 1n], [q(-1n, 2n ** 1074n), 0x8000000000000001n],
    [q(1n, 2n ** 1075n), 0n], [q(3n, 2n ** 1076n), 1n], [q(2n ** 125n + 1n, 2n ** 1200n), 1n], [q(3n, 2n ** 1075n), 2n],
    [q(5n, 2n ** 1075n), 2n], [q(-1n, 2n ** 1076n), 0x8000000000000000n], [q(1n, 2n ** 1022n), 0x0010000000000000n],
    [q(2n ** 53n - 1n, 2n ** 1075n), 0x0010000000000000n], [q(2n ** 178n - 2n ** 125n - 1n, 2n ** 1200n), 0x000fffffffffffffn],
    [q(314159n, 100000n), 0x400921f9f01b866en], [q(12345678901234567n * 10n ** 6n), 0x4484ea15b273b38an],
    [q(17976931348623158n * 10n ** 292n), 0x7fefffffffffffffn], [q(1n, TOP), 0n], [q(-1n, TOP), 1n << 63n],
    [q(TOP, TOP - 2n), 0x3ff0000000000000n]];
  for (const [x, bits] of cases) {
    const f = x.nearestF64();
    assert.equal(typeof f, "number");
    assert.equal(bitsOf(f), bits, x.toString().slice(0, 40));
    assert.equal(checkNearest(x, f), true);
  }
  for (const past of [LIMIT, TOP, -LIMIT, -TOP, 2n ** 1024n]) {
    assert.throws(() => q(past).nearestF64(), refusal("Overflow", { operation: "the nearest float" }));
  }
  // Whole numbers against Number of a BigInt, which rounds to nearest with ties to even; fractions of two safe
  // integers against their quotient, which is then the nearest float.
  let state = 0x9e3779b97f4a7c15n;
  const next = () => { state = (state * 6364136223846793005n + 1442695040888963407n) & (2n ** 64n - 1n); return state; };
  for (let i = 0; i < 2000; i++) {
    const n = (next() << 64n | next()) >> (next() % 128n);
    const shift = next() % 1000n;
    for (const v of [n, n << shift, -(n << shift)]) {
      const big = BigInt(v);
      if ((big < 0n ? -big : big) >= LIMIT) continue;
      assert.equal(bitsOf(q(big).nearestF64()), bitsOf(Number(big)), big.toString().slice(0, 40));
    }
    const [p, d] = [next() >> 11n, (next() >> 11n) | 1n];
    const x = q(p, d);
    const f = x.nearestF64();
    assert.equal(bitsOf(f), bitsOf(Number(p) / Number(d)));
    assert.equal(checkNearest(x, f), true);
    assert.equal(checkNearest(x, fromBits(bitsOf(f) + 1n)), false);
    if (p !== 0n) assert.equal(checkNearest(x, fromBits(bitsOf(f) - 1n)), false);
    assert.equal(checkNearest(x, -f), false);
    if (p !== 0n) assert.equal(bitsOf(x.neg().nearestF64()), bitsOf(f) ^ (1n << 63n));
  }
  const third = q(1n, 3n);
  const x = third.nearestF64();
  assert.deepEqual([checkNearest(third, x), checkNearest(third, fromBits(bitsOf(x) - 1n)),
    checkNearest(third, fromBits(bitsOf(x) + 1n)), checkNearest(third, -x)], [true, false, false, false]);
  const half = q(1n, 2n ** 1075n);
  assert.deepEqual([checkNearest(half, 0), checkNearest(half, fromBits(1n)), checkNearest(half, -0)], [true, false, false]);
  const largest = fromBits(0x7fefffffffffffffn);
  assert.deepEqual([checkNearest(q(LIMIT - 1n), largest), checkNearest(q(LIMIT), largest)], [true, false]);
  assert.deepEqual([checkNearest(q(0n), -0), checkNearest(q(0n), 0), checkNearest(third, NaN), checkNearest(third, Infinity),
    checkNearest(q(0n), -Infinity)], [false, true, false, false, false]);
  const nearOne = q(TOP, TOP - 2n);
  assert.deepEqual([checkNearest(nearOne, 1), checkNearest(nearOne, fromBits(0x3fefffffffffffffn)),
    checkNearest(nearOne, fromBits(0x3ff0000000000001n))], [true, false, false]);
  // A claimed float that is not a number is refused, never read as one.
  for (const wrong of [1n, "0.1", null, undefined, true]) {
    assert.throws(() => checkNearest(third, wrong), refusal("OutsideDomain", { operation: "a claimed float" }));
  }
});

test("ground.wide.WideInteger.sqrtRem: the root of Brent & Zimmermann's page 26", () => {
  // SqrtRem on m = 123 456 789 gives s = 11 111 and r = 2 468.
  const root = new WideInteger(123456789).sqrtRem();
  assert.deepEqual([root.root.toBigInt(), root.remainder.toBigInt()], [11111n, 2468n]);
  assert.equal(checkRoot(new WideInteger(123456789), root), true);
});

// ---- the square root and the nearest float, held to the rows the plain reference gives (tests/test_wide.py) ----

const rBits = (x) => { const v = new DataView(new ArrayBuffer(8)); v.setFloat64(0, x); return v.getBigUint64(0).toString(16).padStart(16, "0"); };
const rDouble = (hex) => { const v = new DataView(new ArrayBuffer(8)); v.setBigUint64(0, BigInt(`0x${hex}`)); return v.getFloat64(0); };
const rUp = (d) => rDouble((BigInt(`0x${rBits(d)}`) + (d >= 0 && !Object.is(d, -0) ? 1n : -1n)).toString(16).padStart(16, "0"));
const rDown = (d) => (Object.is(d, 0) ? -5e-324 : Object.is(d, -0) ? -5e-324
  : rDouble((BigInt(`0x${rBits(d)}`) + (d > 0 ? -1n : 1n)).toString(16).padStart(16, "0")));
const rT = 2n ** 262144n - 1n, rL = 2n ** 1024n - 2n ** 970n, rK = 2n ** 262089n + 1n;
const EDGES = [
  ["0", 0n, 1n, "0000000000000000"], ["1/3", 1n, 3n, "3fd5555555555555"], ["1/10", 1n, 10n, "3fb999999999999a"],
  ["-1/10", -1n, 10n, "bfb999999999999a"], ["2^53 + 1", 2n ** 53n + 1n, 1n, "4340000000000000"],
  ["2^53 + 3", 2n ** 53n + 3n, 1n, "4340000000000002"], ["2^54 - 1", 2n ** 54n - 1n, 1n, "4350000000000000"],
  ["i128::MAX", 2n ** 127n - 1n, 1n, "47e0000000000000"], ["i128::MIN", -(2n ** 127n), 1n, "c7e0000000000000"],
  ["u64::MAX", 2n ** 64n - 1n, 1n, "43f0000000000000"], ["the largest double", (2n ** 53n - 1n) * 2n ** 971n, 1n, "7fefffffffffffff"],
  ["the boundary less one", rL - 1n, 1n, "7fefffffffffffff"],
  ["the boundary less 2^-1100", rL * 2n ** 1100n - 1n, 2n ** 1100n, "7fefffffffffffff"], ["the boundary", rL, 1n, "Overflow"],
  ["the boundary and 2^-1100", rL * 2n ** 1100n + 1n, 2n ** 1100n, "Overflow"], ["-(the boundary)", -rL, 1n, "Overflow"],
  ["-(the boundary less one)", -(rL - 1n), 1n, "ffefffffffffffff"], ["2^1024", 2n ** 1024n, 1n, "Overflow"],
  ["2^262144 - 1", rT, 1n, "Overflow"], ["-(2^262144 - 1)", -rT, 1n, "Overflow"],
  ["2^-1074", 1n, 2n ** 1074n, "0000000000000001"], ["-2^-1074", -1n, 2n ** 1074n, "8000000000000001"],
  ["2^-1075", 1n, 2n ** 1075n, "0000000000000000"], ["-2^-1075", -1n, 2n ** 1075n, "8000000000000000"],
  ["2^-1075 and 2^-1200", 2n ** 125n + 1n, 2n ** 1200n, "0000000000000001"], ["3/2^1076", 3n, 2n ** 1076n, "0000000000000001"],
  ["-2^-1076", -1n, 2n ** 1076n, "8000000000000000"], ["1/(2^262144 - 1)", 1n, rT, "0000000000000000"],
  ["-1/(2^262144 - 1)", -1n, rT, "8000000000000000"], ["2^-1050", 1n, 2n ** 1050n, "0000000001000000"],
  ["the least normal less half a step", 2n ** 53n - 1n, 2n ** 1075n, "0010000000000000"],
  ["that less 2^-1200", 2n ** 178n - 2n ** 125n - 1n, 2n ** 1200n, "000fffffffffffff"],
  ["the largest subnormal", 2n ** 52n - 1n, 2n ** 1074n, "000fffffffffffff"], ["the least normal", 1n, 2n ** 1022n, "0010000000000000"],
  ["314159/100000", 314159n, 100000n, "400921f9f01b866e"],
  ["12345678901234567e6", 12345678901234567n * 10n ** 6n, 1n, "4484ea15b273b38a"],
  ["17976931348623158e292", 17976931348623158n * 10n ** 292n, 1n, "7fefffffffffffff"],
  ["a tie above 1 at 4,096 limbs", (2n ** 53n + 1n) * rK, 2n ** 53n * rK, "3ff0000000000000"],
  ["a hair above it", (2n ** 53n + 1n) * rK + 1n, 2n ** 53n * rK, "3ff0000000000001"],
  ["a hair below it", (2n ** 53n + 1n) * rK - 1n, 2n ** 53n * rK, "3ff0000000000000"],
  ["(2^262144 - 1)/(2^262144 - 3)", rT, rT - 2n, "3ff0000000000000"],
  ["-(2^262144 - 1)/(2^262144 - 3)", -rT, rT - 2n, "bff0000000000000"],
  ["(2^262144 - 3)/(2^262144 - 1)", rT - 2n, rT, "3ff0000000000000"],
  ["3/2 at 4,096 limbs", 3n * 2n ** 262142n + 1n, 2n ** 262143n + 1n, "3ff8000000000000"],
  ["2^-1075 and a hair, at 4,096 limbs", 2n ** 261069n, rT, "0000000000000001"],
  ["2^-1075 less a hair, at 4,096 limbs", 2n ** 261069n - 1n, rT, "0000000000000000"],
  ["2^-1076 and a hair, at 4,096 limbs", 2n ** 261068n, rT, "0000000000000000"],
  ["2^-1076 less a hair, at 4,096 limbs", 2n ** 261068n - 1n, rT, "0000000000000000"],
  ["2^-1074 and a hair, at 4,096 limbs", 2n ** 261070n, rT, "0000000000000001"],
  ["-(2^-1074 less a hair), at 4,096 limbs", -(2n ** 261070n - 1n), rT, "8000000000000001"],
  ["2^1025 and a hair, at 4,096 limbs", rT, 2n ** 261119n - 1n, "Overflow"],
  ["2^1100, at 4,096 limbs", rT, 2n ** 261044n, "Overflow"],
];

test("ground.wide.WideRational.nearestF64: the rows of the reference bit for bit, -0 included, and forged claims refused", () => {
  const largest = rDouble("7fefffffffffffff");
  for (const [name, p, q, want] of EDGES) {
    const x = new WideRational(p, q, 4096);
    if (want === "Overflow") {
      assert.throws(() => x.nearestF64(), refusal("Overflow", { operation: "the nearest float" }), name);
      for (const c of [largest, -largest, Infinity, -Infinity, NaN, 0, 1]) assert.equal(checkNearest(x, c), false, name);
      continue;
    }
    const d = x.nearestF64();
    assert.equal(typeof d, "number", name);
    assert.equal(rBits(d), want, name);
    assert.ok(Object.is(d, rDouble(want)), name);
    assert.equal(checkNearest(x, d), true, name);
    const forged = [rUp(d), rDown(d), -d, Object.is(d, 0) || Object.is(d, -0) ? (Object.is(d, 0) ? -0 : 0) : (d > 0 ? -0 : 0),
      5e-324, -5e-324, rDouble("000fffffffffffff"), rDouble("0010000000000000"), largest, NaN, Infinity, -Infinity];
    for (const c of forged) {
      if (rBits(c) === want) continue;
      assert.equal(checkNearest(x, c), false, `${name}: ${c}`);
    }
  }
});

test("ground.wide.checkNearest: numbers past 2^53 are the doubles they are, and the even neighbour takes a tie", () => {
  for (let k = 1n; k < 40n; k++) {
    const tie = new WideRational(2n * (2n ** 52n + k) + 1n, 2n ** (53n + k), 4096);  // halfway between two doubles
    const below = (2 ** 52 + Number(k)) * 2 ** -(52 + Number(k)), above = rUp(below);
    const even = (2n ** 52n + k) % 2n === 0n ? below : above, odd = even === below ? above : below;
    assert.ok(Object.is(tie.nearestF64(), even));
    assert.equal(checkNearest(tie, even), true);
    assert.equal(checkNearest(tie, odd), false);
    assert.equal(checkNearest(tie.neg(), -even), true);
    assert.equal(checkNearest(tie.neg(), even), false);
  }
  for (const n of [2n ** 53n + 2n, 2n ** 60n + 2n ** 8n, 2n ** 64n - 2n ** 11n, 2n ** 127n]) {
    const x = new WideRational(n, 1n, 4096);
    assert.equal(BigInt(x.nearestF64()), n);
    assert.equal(checkNearest(x, Number(n)), true);
    assert.equal(checkNearest(x, rUp(Number(n))), false);
  }
});

const rRoot = (n) => { let lo = 0n, hi = 1n << BigInt(Math.ceil(n.toString(2).length / 2) + 1); while (hi - lo > 1n) { const mid = (lo + hi) >> 1n; if (mid * mid <= n) lo = mid; else hi = mid; } return lo; };

test("ground.wide.WideInteger.sqrtRem: every root to 2^12 by bisection, squares at powers of two to the cap, forged roots", () => {
  for (let i = 0n; i <= 4096n; i++) {
    const r = new WideInteger(i, 1).sqrtRem(), s = rRoot(i);
    assert.deepEqual([r.root.toBigInt(), r.remainder.toBigInt(), r.root.budget, r.remainder.budget], [s, i - s * s, 1, 1]);
    assert.equal(checkRoot(new WideInteger(i, 1), r), true);
  }
  for (const k of [0n, 1n, 31n, 32n, 33n, 52n, 53n, 63n, 64n, 65n, 127n, 128n, 1000n, 4095n, 4096n, 131072n]) {
    for (const m of [2n ** k - 1n, 2n ** k, 2n ** k + 1n]) {
      for (const [n, s] of [[m * m - 1n, m - 1n], [m * m, m], [m * m + 1n, m === 0n ? 1n : m]]) {
        if (n < 0n || n > rT) continue;
        const x = new WideInteger(n, 4096), r = x.sqrtRem();
        assert.deepEqual([r.root.toBigInt(), r.remainder.toBigInt()], [s, n - s * s], `${k}`);
        assert.equal(checkRoot(x, r), true);
      }
    }
  }
  const top = new WideInteger(rT, 4096).sqrtRem();
  assert.deepEqual([top.root.toBigInt(), top.remainder.toBigInt(), top.root.limbs], [2n ** 131072n - 1n, 2n ** 131073n - 2n, 2048]);
  assert.throws(() => new WideInteger(rT + 1n, 4096), refusal("BudgetSpent", { budget: 4096 }));
  for (const n of [-1n, -(2n ** 127n), -rT]) {
    assert.throws(() => new WideInteger(n, 4096).sqrtRem(), refusal("OutsideDomain", { operation: "a wide square root" }));
    assert.throws(() => checkRoot(new WideInteger(n, 4096), new Root(new WideInteger(0n), new WideInteger(0n))),
      refusal("OutsideDomain", { operation: "a wide square root" }));
  }
  const w = (v) => new WideInteger(v, 4096);
  for (let n = 0n; n < 60n; n++) {
    const s = rRoot(n), r = n - s * s;
    const claims = [[s - 1n, r + 2n * s - 1n], [s + 1n, r - 2n * s - 1n], [-s, r], [s, -r], [0n, n], [2n * s, n - 4n * s * s]];
    for (let a = s - 3n; a <= s + 3n; a++) for (let b = -3n; b <= 2n * s + 4n; b++) claims.push([a, b]);
    for (const [a, b] of claims) {
      assert.equal(checkRoot(w(n), new Root(w(a), w(b))), a === s && b === r, `${n}: ${a}, ${b}`);
    }
  }
  const [zero, five, big, wide] = [w(0n), w(5n), w(rT), w(2n ** 130000n)];
  for (const [n, a, b] of [[zero, big, zero], [five, big, zero], [five, wide, five], [five, zero, big], [five, big.neg(), big]]) {
    assert.equal(checkRoot(n, new Root(a, b)), false);
  }
  assert.equal(checkRoot(new WideInteger((2n ** 64n - 1n) ** 2n + 5n, 2), new Root(new WideInteger(2n ** 64n - 1n, 1), new WideInteger(5n, 1))), true);
});

// ---- a wide fraction as a double in a chosen direction, and a double as a wide fraction ----

const { checkEnclosure, checkF64, checkF64Exact, checkNearestExact, f64Of, nearestF64Of } = ground.wide;
const { pairsInOrder } = measure.score;
const DIRECTIONS = ["nearest_even", "floor", "ceiling", "towards_zero"], SIDES = ["refuse", "extended", "largest"];
const TOP_DOUBLE = fromBits(0x7fefffffffffffffn), TWO_1024 = 2n ** 1024n;
const same = (a, b) => Object.is(a, b);
// The exact value of a finite double as [numerator, denominator], read from its bits here.
const valueOf = (x) => {
  const b = bitsOf(x), e = Number((b >> 52n) & 0x7ffn), f = b & (2n ** 52n - 1n);
  const [m, k] = e === 0 ? [f, -1074] : [f | 2n ** 52n, e - 1075];
  if (m === 0n) return [0n, 1n];
  const [n, d] = k >= 0 ? [m << BigInt(k), 1n] : [m, 1n << BigInt(-k)], g = gcd(n, d);
  return [(b >> 63n ? -n : n) / g, d / g];
};
const order = ([a, b], [c, d]) => { const l = a * d, r = c * b; return l < r ? -1 : l > r ? 1 : 0; };
const half = ([a, b], [c, d]) => [a * d + c * b, 2n * b * d];
// The next value above and below a double among the doubles with ±2^1024 past the largest.
const above = (x) => same(x, TOP_DOUBLE) ? [TWO_1024, 1n] : x === 0 ? valueOf(5e-324)
  : same(x, -5e-324) ? [0n, 1n] : valueOf(fromBits(bitsOf(x) + (x > 0 ? 1n : -1n)));
const below = (x) => { const [n, d] = above(-x); return [-n, d]; };
// Whether a direction passes the largest double for p/q, by the thresholds of the definitions.
const passes = ([p, q], d) => {
  const a = [p < 0n ? -p : p, q], negative = p < 0n;
  const lift = (d === "floor" && negative) || (d === "ceiling" && !negative);
  if (d === "nearest_even") return order(a, [TWO_1024 - 2n ** 970n, 1n]) >= 0;
  return lift ? order(a, [LARGEST, 1n]) > 0 : order(a, [TWO_1024, 1n]) >= 0;
};
// Whether x is the double a direction gives for p/q inside the range, by the definition: its sign, then the value
// against its neighbours, the midpoints for the nearest, a tie to the even one.
const isResult = (v, x, d) => {
  if (!Number.isFinite(x) || same(x, -0) !== (v[0] < 0n && x === 0) || (x !== 0 && (x < 0) !== (v[0] < 0n))) return false;
  const c = valueOf(x);
  if (d === "towards_zero") d = v[0] < 0n ? "ceiling" : "floor";
  if (d === "floor") return order(c, v) <= 0 && order(v, above(x)) < 0;
  if (d === "ceiling") return order(below(x), v) < 0 && order(v, c) <= 0;
  const even = (bitsOf(x) & 1n) === 0n, lo = order(half(below(x), c), v), hi = order(v, half(c, above(x)));
  return (lo < 0 || (lo === 0 && even)) && (hi < 0 || (hi === 0 && even));
};
const hair = (p, q, s) => [p * (2n ** 1100n + s), q * 2n ** 1100n];
const AT_THE_EDGES = [[0n, 1n], [1n, 2n ** 1100n], [-1n, 2n ** 1100n], [2n ** 1100n, 1n], [-(2n ** 1100n), 1n]];
for (const [p, q] of [[LARGEST, 1n], [LIMIT, 1n], [TWO_1024, 1n], [1n, 2n ** 1074n], [1n, 2n ** 1075n], [3n, 2n ** 1076n],
  [1n, 2n ** 1022n], [1n, 1n]]) {
  for (const s of [-1n, 0n, 1n]) { const [n, d] = hair(p, q, s); AT_THE_EDGES.push([n, d], [-n, d]); }
}

test("ground.wide.WideRational.toF64: every direction under every edge at the edges is the definitions", () => {
  for (const v of AT_THE_EDGES) {
    const w = new WideRational(v[0], v[1], 4096);
    for (const edge of SIDES) {
      const got = {};
      for (const d of DIRECTIONS) {
        const truncates = d === "towards_zero" || (d === "floor" && v[0] >= 0n) || (d === "ceiling" && v[0] < 0n);
        if (passes(v, d)) {
          if (edge === "refuse") {
            assert.throws(() => w.toF64(d, edge), refusal("Overflow", { operation: "the nearest float" }));
            for (const c of [TOP_DOUBLE, -TOP_DOUBLE, Infinity, -Infinity]) assert.equal(checkF64(w, c, d, edge), false);
            continue;
          }
          const m = edge === "largest" || truncates ? TOP_DOUBLE : Infinity;
          got[d] = w.toF64(d, edge);
          assert.ok(same(got[d], v[0] < 0n ? -m : m), `${d} ${edge}`);
        } else {
          got[d] = w.toF64(d, edge);
          assert.ok(isResult(v, got[d], d), `${d} ${edge} ${got[d]}`);
        }
        const x = got[d];
        // The checkers pass the result and nothing else, a zero claimed by its value matching either zero.
        for (const c of [x, 0, -0, 5e-324, -5e-324, TOP_DOUBLE, -TOP_DOUBLE, Infinity, -Infinity, NaN,
          ...(Number.isFinite(x) && x !== 0 ? [fromBits(bitsOf(x) + 1n), fromBits(bitsOf(x) - 1n)] : [])]) {
          assert.equal(checkF64(w, c, d, edge), same(c, x), `${d} ${edge} ${c}`);
          if (Number.isFinite(c)) {
            assert.equal(checkF64Exact(w, WideRational.fromF64(c, 17), d, edge), Number.isFinite(x) && c === x);
          }
        }
        // Negation: floor and ceiling trade places, the others are odd.
        if (v[0] !== 0n) {
          const other = { floor: "ceiling", ceiling: "floor" }[d] ?? d;
          assert.ok(same(w.neg().toF64(other, edge), -x));
        }
      }
      // Floor and ceiling hold the value, one double exactly when the value is one, the nearest one of them;
      // and every edge agrees where the first is given.
      if ("floor" in got && "ceiling" in got && (edge !== "largest" || !passes(v, "ceiling") && !passes(v, "floor"))) {
        const [lo, hi] = [got.floor, got.ceiling];
        assert.ok((lo === -Infinity || order(valueOf(lo), v) <= 0) && (hi === Infinity || order(v, valueOf(hi)) <= 0));
        assert.ok(!("nearest_even" in got) || same(got.nearest_even, lo) || same(got.nearest_even, hi));
        if (edge !== "largest") {
          const pair = w.encloseF64(edge);
          assert.ok(Object.isFrozen(pair) && same(pair[0], lo) && same(pair[1], hi));
          assert.equal(checkEnclosure(w, lo, hi, edge), true);
          assert.equal(checkEnclosure(w, hi, lo, edge), same(lo, hi));
          if (Number.isFinite(hi) && hi !== 0) assert.equal(checkEnclosure(w, lo, fromBits(bitsOf(hi) + 1n), edge), false);
        }
      } else if (edge !== "largest") {
        assert.throws(() => w.encloseF64(edge), refusal("Overflow", { operation: "the nearest float" }));
      }
      if (edge === "largest") {
        assert.throws(() => w.encloseF64(edge), refusal("OutsideDomain", { operation: "an enclosure" }));
        assert.equal(checkEnclosure(w, -TOP_DOUBLE, TOP_DOUBLE, edge), false);
      }
      for (const d of DIRECTIONS) {
        if (!passes(v, d)) assert.ok(same(w.toF64(d, edge), w.toF64(d, "refuse")));
      }
    }
  }
});

test("ground.wide.WideRational.toF64: the worked figures, the defaults, and an unknown choice refused by its word", () => {
  const q = (n, d = 1n) => new WideRational(n, d, 4096);
  const rows = [[q(1n, 3n), [0x3fd5555555555555n, 0x3fd5555555555555n, 0x3fd5555555555556n, 0x3fd5555555555555n]],
    [q(-1n, 3n), [0xbfd5555555555555n, 0xbfd5555555555556n, 0xbfd5555555555555n, 0xbfd5555555555555n]],
    [q(1n, 10n), [0x3fb999999999999an, 0x3fb9999999999999n, 0x3fb999999999999an, 0x3fb9999999999999n]],
    [q(1n, 2n ** 1100n), [0n, 0n, 1n, 0n]], [q(-1n, 2n ** 1100n), [1n << 63n, 0x8000000000000001n, 1n << 63n, 1n << 63n]],
    [q(0n), [0n, 0n, 0n, 0n]]];
  for (const [x, bits] of rows) {
    for (const edge of SIDES) assert.deepEqual(DIRECTIONS.map((d) => bitsOf(x.toF64(d, edge))), bits);
  }
  const big = q(2n ** 1024n - 2n ** 971n + 1n);
  assert.deepEqual(["nearest_even", "floor", "towards_zero"].map((d) => bitsOf(big.toF64(d))), Array(3).fill(0x7fefffffffffffffn));
  assert.throws(() => big.toF64("ceiling"), refusal("Overflow", { operation: "the nearest float" }));
  assert.deepEqual([big.toF64("ceiling", "extended"), big.toF64("ceiling", "largest")], [Infinity, TOP_DOUBLE]);
  assert.deepEqual(q(-(2n ** 1100n)).encloseF64("extended"), [-Infinity, -TOP_DOUBLE]);
  assert.deepEqual(q(2n ** 1100n).encloseF64("extended"), [TOP_DOUBLE, Infinity]);
  const v1 = "1252281126245216946637/9938239455012149";
  assert.deepEqual(DIRECTIONS.map((d) => bitsOf(f64Of(v1, d))), [0x40fec3655a9483fbn, 0x40fec3655a9483fan, 0x40fec3655a9483fbn, 0x40fec3655a9483fan]);
  assert.equal(bitsOf(nearestF64Of(v1)), 0x40fec3655a9483fbn);
  for (const [x, pair] of [[q(1n, 3n), [0.3333333333333333, 0.33333333333333337]], [q(-1n, 3n), [-0.33333333333333337, -0.3333333333333333]],
    [q(1n, 10n), [0.09999999999999999, 0.1]], [q(1n, 2n ** 1100n), [0, 5e-324]], [q(0n), [0, 0]], [q(-1n, 2n ** 1100n), [-5e-324, -0]]]) {
    const got = x.encloseF64();
    assert.ok(same(got[0], pair[0]) && same(got[1], pair[1]));
    assert.equal(checkEnclosure(x, pair[0], pair[1]), true);
  }
  // The defaults are the released behaviour; undefined and null take them.
  const third = q(1n, 3n);
  assert.deepEqual([third.toF64(), third.toF64(undefined, "largest"), third.toF64(null, null), f64Of("1/3")],
    Array(4).fill(third.nearestF64()));
  assert.equal(checkF64(third, 1 / 3) && checkF64Exact(third, WideRational.fromF64(1 / 3)) && checkEnclosure(third, 1 / 3, 0.33333333333333337), true);
  for (const [call, word] of [[() => third.toF64("down"), '"down"'], [() => third.toF64("Floor"), '"Floor"'],
    [() => f64Of(1, "nearest"), '"nearest"'], [() => checkF64(third, 0.5, 1), "1"], [() => checkF64Exact(third, third, 1n), "1n"]]) {
    assert.throws(call, (e) => e.name === "OutsideDomain" && e.operation === "a rounding"
      && e.message.includes(`${word} is not "nearest_even", "floor", "ceiling" or "towards_zero"`));
  }
  for (const call of [() => third.toF64("floor", "saturate"), () => third.encloseF64("saturate"),
    () => checkF64(third, 0.5, "floor", "saturate"), () => checkEnclosure(third, 0.25, 0.5, "saturate")]) {
    assert.throws(call, (e) => e.name === "OutsideDomain" && e.operation === "an edge"
      && e.message.includes('"saturate" is not "refuse", "extended" or "largest"'));
  }
  assert.throws(() => q(1n).encloseF64("largest"), (e) => e.name === "OutsideDomain" && e.operation === "an enclosure"
    && e.message.includes("a saturated end does not hold the value"));
  for (const call of [() => checkF64(third, 1n), () => checkF64(third, "0.5"), () => checkEnclosure(third, 0.25, null)]) {
    assert.throws(call, refusal("OutsideDomain", { operation: "a claimed float" }));
  }
  assert.throws(() => f64Of(0.5, "floor"), refusal("InexactRefused"));
  assert.throws(() => nearestF64Of(2n ** 127n), refusal("Overflow"));
});

test("ground.wide.WideRational.fromF64: a double as its exact fraction, the round trip, and the refusals in order", () => {
  for (const [x, n, d, budget] of [[0.1, 3602879701896397n, 36028797018963968n, 1], [5e-324, 1n, 2n ** 1074n, 17],
    [2.2250738585072014e-308, 1n, 2n ** 1022n, 16], [TOP_DOUBLE, LARGEST, 1n, 16], [-0, 0n, 1n, 1], [1, 1n, 1n, 1], [-2.5, -5n, 2n, 1]]) {
    const w = WideRational.fromF64(x, budget);
    assert.deepEqual([w.numerator.toBigInt(), w.denominator.toBigInt()], [n, d]);
    assert.equal(WideRational.fromF64(x).budget, 64);
    if (budget > 1) assert.throws(() => WideRational.fromF64(x, budget - 1), refusal("BudgetSpent", { budget: budget - 1 }));
  }
  for (const [x, budget, operation] of [[1n, 0, "a float"], ["0.5", 64, "a float"], [undefined, 64, "a float"],
    [NaN, 0, "wide budget"], [1, 4097, "wide budget"], [NaN, 64, "an exact float"], [Infinity, 64, "an exact float"],
    [-Infinity, 1, "an exact float"]]) {
    assert.throws(() => WideRational.fromF64(x, budget), refusal("OutsideDomain", { operation }));
  }
  // Every boundary double and seeded bit patterns come back bit for bit, -0 as +0, with no fraction of JavaScript's.
  let state = 0x2545f4914f6cdd1dn;
  const next = () => { state ^= state << 13n; state &= 2n ** 64n - 1n; state ^= state >> 7n; state ^= state << 17n; state &= 2n ** 64n - 1n; return state; };
  const patterns = [0n, 1n << 63n, 1n, (1n << 63n) | 1n, 2n ** 52n - 1n, 2n ** 52n, 0x3ff0000000000000n, 0x7fefffffffffffffn,
    0xffefffffffffffffn, ...Array.from({ length: 2000 }, next)];
  for (const b of patterns) {
    const x = fromBits(b);
    if (!Number.isFinite(x)) continue;
    const w = WideRational.fromF64(x, 17);
    assert.deepEqual([w.numerator.toBigInt(), w.denominator.toBigInt()], valueOf(x));
    assert.ok(same(w.nearestF64(), x === 0 ? 0 : x));
    assert.ok(DIRECTIONS.every((d) => same(w.toF64(d, "largest"), x === 0 ? 0 : x)));
    assert.equal(checkNearestExact(w, w), true);
  }
});

test("ground.wide.checkNearestExact: an exact claim and a float claim agree, and a share goes to its double and back", () => {
  const q = (n, d = 1n) => new WideRational(n, d, 4096);
  const f = (x) => WideRational.fromF64(x, 17);
  const cases = [[q(1n, 3n), q(1n, 3n), false], [q(1n, 3n), f(0.3333333333333333), true], [q(1n, 2n), q(1n), false],
    [q(1n), q(1n), true], [q(1n, 2n), q(1n, 2n), true], [q(-1n, 2n ** 1080n), q(0n), true], [q(1n, 2n ** 1080n), q(0n), true],
    [q(0n), q(0n), true], [q(LIMIT), f(TOP_DOUBLE), false], [q(LIMIT - 1n), f(TOP_DOUBLE), true], [q(1n, 2n ** 1075n), q(0n), true],
    [q(3n, 2n ** 1076n), f(5e-324), true], [q(1n, 10n), q(1n, 10n), false], [q(1n, 10n), f(0.1), true]];
  for (const [value, claim, truth] of cases) {
    assert.equal(checkNearestExact(value, claim), truth);
    assert.equal(checkF64Exact(value, claim), truth);
  }
  for (const v of AT_THE_EDGES) {
    const w = q(v[0], v[1]);
    for (const c of [0.5, 1, -1, 5e-324, TOP_DOUBLE, ...[-1n, 0n, 1n].map((s) => fromBits(bitsOf(1 / 3) + s))]) {
      assert.equal(checkNearestExact(w, f(c)), checkNearest(w, c));
    }
    assert.equal(checkNearestExact(w, q(0n)), checkNearest(w, 0) || checkNearest(w, -0));
  }
  for (const wrong of [0.5, 1n, "1/3"]) assert.throws(() => checkNearestExact(q(1n, 3n), wrong));
  // The share of the pairs a score puts in order, an exact fraction, to its nearest double and back exactly.
  const share = pairsInOrder([3, 2, 2, 1], [2, 1, 0]).share;
  assert.equal(share, "19/24");
  const w = WideRational.parse(share, 1);
  const x = w.nearestF64();
  assert.equal(x, 19 / 24);
  assert.equal(checkNearestExact(w, WideRational.fromF64(x)), true);
  const [lo, hi] = w.encloseF64();
  assert.ok(order(valueOf(lo), [19n, 24n]) < 0 && order([19n, 24n], valueOf(hi)) < 0 && bitsOf(hi) === bitsOf(lo) + 1n);
  assert.equal(checkEnclosure(w, lo, hi), true);
});

test("ground.wide.WideRational.encloseF64: two doubles hold a wide fraction, as the nearest and one comparison give them", () => {
  let state = 0x9e3779b97f4a7c15n;
  const next = () => { state = (state * 6364136223846793005n + 1442695040888963407n) & (2n ** 64n - 1n); return state; };
  const wideBits = (n) => { let v = 0n; for (let i = 0; i < 7; i++) v = v << 64n | next(); return v >> BigInt(448 - n); };
  const up = (x) => fromBits(bitsOf(x) + (x > 0 ? 1n : -1n)), down = (x) => fromBits(bitsOf(x) + (x > 0 ? -1n : 1n));
  for (let i = 0; i < 400; i++) {
    const p = wideBits(Number(next() % 400n) + 1), q = wideBits(Number(next() % 400n) + 1) | 1n;
    if (p === 0n) continue;
    const v = [next() & 1n ? -p : p, q], w = new WideRational(v[0], v[1], 4096);
    const [lo, hi] = w.encloseF64();
    const x = w.nearestF64(), side = order(valueOf(x), v);
    const byNearest = side === 0 ? [x, x] : side < 0 ? [x, up(x)] : [down(x), x];
    assert.ok(same(lo, byNearest[0]) && same(hi, byNearest[1]), `${v[0]}/${v[1]}`);
    assert.ok(order(valueOf(lo), v) <= 0 && order(v, valueOf(hi)) <= 0);
    assert.equal(checkEnclosure(w, lo, hi), true);
    assert.equal(checkEnclosure(w, hi, lo), same(lo, hi));
  }
});

test("ground.wide.f64Of: the double of a Rational in every direction is the definition's, as WideRational's at two limbs", () => {
  let state = 0x853c49e6748fea9bn;
  const next = () => { state = (state * 6364136223846793005n + 1442695040888963407n) & (2n ** 64n - 1n); return state; };
  const I = 2n ** 127n;
  const cases = [[-I, 1n], [-I + 1n, 1n], [I - 1n, 1n], [1n, I - 1n], [-1n, I - 1n], [-I, I - 1n],
    [1252281126245216946637n, 9938239455012149n]];
  for (let i = 0; i < 1500; i++) {
    const n = BigInt.asIntN(128, next() << 64n | next()) >> (1n + next() % 127n);
    const d = ((next() << 64n | next()) >> (1n + next() % 127n)) || 1n;
    cases.push([n, d]);
  }
  let differ = 0;
  for (const [n, d] of cases) {
    const text = `${n}/${d}`, wide = new WideRational(n, d, 2);
    const x = nearestF64Of(text);
    assert.ok(isResult([n, d], x, "nearest_even"), text);
    assert.ok(same(x, wide.nearestF64()));
    for (const r of DIRECTIONS) {
      const y = f64Of(text, r);
      assert.ok(isResult([n, d], y, r) && same(y, wide.toF64(r)), `${text} ${r}`);
    }
    // Rational's own number, within three units, beside the nearest: the two paths are counted where they differ.
    if (!same(new ground.num.Rational(n, d).toNumber(), x)) differ += 1;
  }
  assert.ok(differ > 0 && differ < cases.length, `${differ} of ${cases.length}`);
});

// ---- a double in a chosen direction, held to a plain model written apart: a bisection over the ordered doubles ----

const mBits = (x) => { const v = new DataView(new ArrayBuffer(8)); v.setFloat64(0, x); return v.getBigUint64(0); };
const mDouble = (b) => { const v = new DataView(new ArrayBuffer(8)); v.setBigUint64(0, b); return v.getFloat64(0); };
const M_MAXB = 0x7fefffffffffffffn, M_SIGN = 1n << 63n;
// The exact value of an encoding, from its three fields: [numerator, denominator], the denominator above zero.
const mExact = (b) => {
  const sign = b >> 63n, ex = (b >> 52n) & 0x7ffn, f = b & (2n ** 52n - 1n);
  let n, d;
  if (ex === 0n) { n = f; d = 2n ** 1074n; } else if (ex >= 1075n) { n = (2n ** 52n + f) << (ex - 1075n); d = 1n; } else { n = 2n ** 52n + f; d = 2n ** (1075n - ex); }
  return [sign ? -n : n, d];
};
// A key orders the finite doubles: k >= 0 the encoding k, k < 0 the negation of the encoding -k.
const mKeyValue = (k) => (k >= 0n ? mExact(k) : ((v) => [-v[0], v[1]])(mExact(-k)));
const mKeyDouble = (k, v) => (k === 0n ? (v[0] < 0n ? -0 : 0) : k > 0n ? mDouble(k) : mDouble(-k | M_SIGN));
const mCmp = ([a, b], [c, d]) => { const l = a * d, r = c * b; return l < r ? -1 : l > r ? 1 : 0; };
const mFloorKey = (v) => {  // the largest key at or below v; null below -MAX
  let lo = -M_MAXB, hi = M_MAXB;
  if (mCmp(mKeyValue(lo), v) > 0) return null;
  while (lo < hi) { const mid = (lo + hi + 1n) >> 1n; if (mCmp(mKeyValue(mid), v) <= 0) lo = mid; else hi = mid - 1n; }
  return lo;
};
const mCeilKey = (v) => {  // the smallest key at or above v; null above MAX
  let lo = -M_MAXB, hi = M_MAXB;
  if (mCmp(mKeyValue(hi), v) < 0) return null;
  while (lo < hi) { const mid = (lo + hi) >> 1n; if (mCmp(mKeyValue(mid), v) >= 0) hi = mid; else lo = mid + 1n; }
  return lo;
};
const M_MAX = mExact(M_MAXB), M_TWO = [2n ** 1024n, 1n];
// The double a direction gives with the exponent unbounded, or "past" beyond the largest double; then the edge.
const mUnbounded = (v, d) => {
  if (v[0] === 0n) return 0;
  if (d === "towards_zero") d = v[0] > 0n ? "floor" : "ceiling";
  const neg = (x) => [-x[0], x[1]];
  const fk = mFloorKey(v), ck = mCeilKey(v);
  if (d === "floor") {
    if (v[0] > 0n ? mCmp(v, M_TWO) >= 0 : fk === null) return "past";
    return mKeyDouble(fk, v);
  }
  if (d === "ceiling") {
    if (v[0] > 0n ? ck === null : mCmp(v, neg(M_TWO)) <= 0) return "past";
    return mKeyDouble(ck, v);
  }
  // to nearest: the two values either side, 2^1024 standing past the largest double, a tie to the even significand
  const a = v[0] < 0n ? neg(v) : v;
  if (mCmp(a, M_TWO) >= 0) return "past";
  const lowK = mFloorKey(a), highK = mCeilKey(a);
  const low = mKeyValue(lowK), high = highK === null ? M_TWO : mKeyValue(highK);
  const down = [a[0] * low[1] - low[0] * a[1], a[1] * low[1]], rise = [high[0] * a[1] - a[0] * high[1], a[1] * high[1]];
  const c = mCmp(down, rise);
  const pick = c < 0 ? lowK : c > 0 ? highK : (lowK % 2n === 0n ? lowK : highK);
  if (pick === null) return "past";
  const x = mKeyDouble(pick, a);
  return v[0] < 0n ? -x : x;
};
const mToF64 = (v, d, e) => {
  const r = mUnbounded(v, d);
  if (r !== "past") return r;
  if (e === "refuse") return "Overflow";
  const top = mDouble(M_MAXB), pos = v[0] > 0n;
  if (e === "largest") return pos ? top : -top;
  if (d === "nearest_even") return pos ? Infinity : -Infinity;
  if (d === "floor") return pos ? top : -Infinity;
  if (d === "ceiling") return pos ? Infinity : -top;
  return pos ? top : -top;
};
const mWide = ([n, d]) => new WideRational(n, d, 4096);
const mTried = (f) => { try { return f(); } catch (e) { return e.name; } };
const mRows = () => {
  const out = [];
  for (let p = -23n; p <= 23n; p++) for (let q = 1n; q <= 23n; q++) out.push([p, q]);
  const h = 2n ** 1100n;
  const marks = [M_MAX, [2n ** 1024n - 2n ** 970n, 1n], M_TWO, [2n ** 1100n, 1n], [2n ** 1024n - 2n ** 971n + 1n, 1n],
    [1n, 2n ** 1074n], [1n, 2n ** 1075n], [3n, 2n ** 1075n], [1n, 3n * 2n ** 1074n], [1n, 2n ** 1022n], [2n ** 53n - 1n, 2n ** 1075n],
    [2n ** 53n + 1n, 1n], [2n ** 53n + 3n, 1n], [2n ** 127n - 1n, 1n], [2n ** 127n, 1n]];
  for (const [n, d] of marks) for (const s of [-1n, 0n, 1n]) { out.push([n * (h + s), d * h]); out.push([-n * (h + s), d * h]); }
  out.push([TOP, TOP - 2n], [TOP - 2n, TOP], [2n ** 261069n, TOP], [-(2n ** 261069n - 1n), TOP], [TOP, 2n ** 261119n - 1n]);
  return out;
};

test("ground.wide.WideRational.toF64: every direction under every edge, as a bisection over the doubles gives it", () => {
  for (const v of mRows()) {
    const x = mWide(v);
    for (const e of SIDES) {
      for (const d of DIRECTIONS) {
        const want = mToF64(v, d, e), got = mTried(() => x.toF64(d, e));
        assert.ok(same(got, want), `${v} ${d} ${e}: ${got} against ${want}`);
        if (typeof want === "number") assert.equal(checkF64(x, want, d, e), true);
      }
      const lo = mToF64(v, "floor", e), hi = mToF64(v, "ceiling", e);
      const enc = mTried(() => x.encloseF64(e));
      if (e === "largest") { assert.equal(enc, "OutsideDomain"); continue; }
      if (typeof lo === "string" || typeof hi === "string") { assert.equal(enc, "Overflow", `${v} ${e}`); continue; }
      assert.ok(same(enc[0], lo) && same(enc[1], hi), `${v} ${e}: ${enc}`);
      assert.equal(checkEnclosure(x, lo, hi, e), true);
    }
  }
});

test("ground.wide: forged claims are refused by their checkers where the model refuses them, the true one passing", () => {
  const top = mDouble(M_MAXB), next = (x, k) => { for (let i = 0; i < Math.abs(k); i++) x = k > 0 ? (Object.is(x, -0) ? 0 : x === 0 ? 5e-324 : mDouble(mBits(x) + (x > 0 ? 1n : -1n))) : -next(-x, 1); return x; };
  for (const v of mRows().filter((_, i) => i % 3 === 0)) {
    const x = mWide(v);
    for (const e of SIDES) {
      for (const d of DIRECTIONS) {
        const want = mToF64(v, d, e);
        const claims = [0, -0, 5e-324, -5e-324, top, -top, Infinity, -Infinity, NaN, 1 / 3];
        if (typeof want === "number") claims.push(want, -want, ...(Number.isFinite(want) ? [next(want, 1), next(want, -1)] : []));
        for (const c of claims) assert.equal(checkF64(x, c, d, e), same(c, want), `${v} ${d} ${e}: ${c}`);
        const exact = [[1n, 3n], [0n, 1n], [1n, 2n ** 1074n], M_MAX, M_TWO, v];
        if (typeof want === "number" && Number.isFinite(want)) {
          const t = mExact(mBits(want));
          exact.push(t, [t[0] * 2n ** 1100n + 1n, t[1] * 2n ** 1100n], [t[0] * 2n ** 1100n - 1n, t[1] * 2n ** 1100n]);
        }
        for (const c of exact) {
          const truth = typeof want === "number" && Number.isFinite(want) && mCmp(mExact(mBits(want)), c) === 0;
          assert.equal(checkF64Exact(x, mWide(c), d, e), truth, `${v} ${d} ${e}: ${c}`);
          if (d === "nearest_even" && e === "refuse") assert.equal(checkNearestExact(x, mWide(c)), truth);
        }
      }
      const lo = mToF64(v, "floor", e), hi = mToF64(v, "ceiling", e);
      const pairs = [[0, 0], [-0, 0], [-top, top], [-Infinity, Infinity]];
      if (typeof lo === "number" && typeof hi === "number" && e !== "largest") {
        pairs.push([lo, hi], [hi, lo], [lo, lo], [hi, hi], [-hi, -lo]);
        if (Number.isFinite(lo)) pairs.push([next(lo, 1), hi], [next(lo, -1), hi]);
        if (Number.isFinite(hi)) pairs.push([lo, next(hi, -1)], [lo, next(hi, 1)]);
      }
      for (const [a, b] of pairs) {
        const truth = e !== "largest" && typeof lo === "number" && typeof hi === "number" && same(a, lo) && same(b, hi);
        assert.equal(checkEnclosure(x, a, b, e), truth, `${v} ${e}: ${a}, ${b}`);
      }
    }
  }
});

test("ground.wide: the exact value of a double from its bits, numbers past 2^53, the defaults and the words of a refusal", () => {
  const top = mDouble(M_MAXB);
  for (const b of [0n, 1n, 2n, 2n ** 52n - 1n, 2n ** 52n, 0x3ff0000000000000n, M_MAXB - 1n, M_MAXB, 0x0123456789abcdefn, 0x7fe0000000000001n]) {
    for (const s of [0n, M_SIGN]) {
      const xd = mDouble(b | s), w = WideRational.fromF64(xd, 17), [n0, d0] = mExact(b | s), g = gcd(n0, d0), [n, d] = [n0 / g, d0 / g];
      assert.deepEqual([w.numerator.toBigInt(), w.denominator.toBigInt()], [n, d]);
      assert.ok(same(w.toF64("nearest_even", "refuse"), b === 0n ? 0 : xd));
    }
  }
  assert.throws(() => WideRational.fromF64(5e-324, 16), refusal("BudgetSpent", { budget: 16 }));
  for (const bad of [1n, "0.5", null, true, {}]) assert.throws(() => WideRational.fromF64(bad, 1), refusal("OutsideDomain", { operation: "a float" }));
  for (const bad of [NaN, Infinity, -Infinity]) assert.throws(() => WideRational.fromF64(bad, 1), refusal("OutsideDomain", { operation: "an exact float" }));
  assert.throws(() => WideRational.fromF64(NaN, 0), refusal("OutsideDomain", { operation: "wide budget" }));
  // past 2^53: the parts are BigInts, read exactly, in every direction
  for (const [n, want] of [[2n ** 53n + 1n, [2 ** 53, 2 ** 53, 2 ** 53 + 2, 2 ** 53]], [-(2n ** 53n + 1n), [-(2 ** 53), -(2 ** 53 + 2), -(2 ** 53), -(2 ** 53)]],
    [2n ** 53n + 3n, [2 ** 53 + 4, 2 ** 53 + 2, 2 ** 53 + 4, 2 ** 53 + 2]], [MAX, [2 ** 127, 2 ** 127 - 2 ** 74, 2 ** 127, 2 ** 127 - 2 ** 74]],
    [MIN, [-(2 ** 127), -(2 ** 127), -(2 ** 127), -(2 ** 127)]]]) {
    DIRECTIONS.forEach((d, i) => {
      assert.ok(same(f64Of(n, d), want[i]), `${n} ${d}`);
      assert.ok(same(new WideRational(n, 1n, 2).toF64(d, "refuse"), want[i]));
      assert.ok(same(f64Of(n.toString(), d), want[i]));
    });
    assert.ok(same(nearestF64Of(n), want[0]));
  }
  const one = new ground.num.Rational(1n, 1n);  // the released reader of an exact number, through Rational's add
  for (const bad of [MAX + 1n, MIN - 1n, 2 ** 53 + 2, 0.5, true, null]) {
    const kind = mTried(() => one.add(bad));
    assert.equal(typeof kind, "string");
    assert.equal(mTried(() => nearestF64Of(bad)), kind, `${bad}`);
    assert.equal(mTried(() => f64Of(bad, "floor")), kind, `${bad}`);
  }
  // defaults: an omitted choice is the released one
  const third = new WideRational(1n, 3n, 2), big = new WideRational(2n ** 1100n, 1n, 64);
  assert.ok(same(third.toF64(), third.nearestF64()));
  assert.ok(same(third.toF64(undefined, undefined), third.nearestF64()));
  assert.ok(same(third.toF64("ceiling"), 0.33333333333333337));
  assert.ok(same(f64Of(1n), 1));
  assert.deepEqual(third.encloseF64(), [1 / 3, 0.33333333333333337]);
  assert.throws(() => big.toF64("floor"), refusal("Overflow", { operation: "the nearest float" }));
  assert.throws(() => big.encloseF64(), refusal("Overflow", { operation: "the nearest float" }));
  assert.equal(checkF64(third, 1 / 3), true);
  assert.equal(checkF64Exact(third, WideRational.fromF64(1 / 3, 1)), true);
  assert.equal(checkEnclosure(third, 1 / 3, 0.33333333333333337), true);
  assert.ok(same(big.toF64("nearest_even", "extended"), Infinity) && same(big.toF64("floor", "extended"), top));
  assert.ok(same(new WideRational(-1n, 2n ** 1100n, 64).toF64("ceiling"), -0));
  assert.deepEqual(big.encloseF64("extended"), [top, Infinity]);
  assert.throws(() => third.encloseF64("largest"), (e) => e.name === "OutsideDomain" && e.operation === "an enclosure" && /a saturated end does not hold the value/.test(e.message));
  for (const word of ["down", "Nearest_even", "", "toward_zero"]) {
    for (const f of [() => third.toF64(word), () => f64Of(1n, word), () => checkF64(third, 0.5, word), () => checkF64Exact(third, third, word)]) {
      assert.throws(f, (e) => e.name === "OutsideDomain" && e.operation === "a rounding"
        && e.message.includes(`"${word}" is not "nearest_even", "floor", "ceiling" or "towards_zero"`), word);
    }
  }
  for (const word of ["saturate", "Refuse", ""]) {
    for (const f of [() => third.toF64("floor", word), () => third.encloseF64(word), () => checkF64(third, 0.5, "floor", word),
      () => checkF64Exact(third, third, "floor", word), () => checkEnclosure(third, 0.25, 0.5, word)]) {
      assert.throws(f, (e) => e.name === "OutsideDomain" && e.operation === "an edge"
        && e.message.includes(`"${word}" is not "refuse", "extended" or "largest"`), word);
    }
  }
  for (const bad of [1, 1n, true, {}]) {
    assert.throws(() => third.toF64(bad), refusal("OutsideDomain", { operation: "a rounding" }));
    assert.throws(() => third.encloseF64(bad), refusal("OutsideDomain", { operation: "an edge" }));
  }
});
