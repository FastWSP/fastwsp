// ground.wide from Node, against the packed npm package: whole numbers and fractions of any size under a budget of
// 64-bit limbs, against JavaScript's own BigInt.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { DigitDivision, Division, WideInteger, WideRational, checkDivision, checkFraction, divideDigits } = ground.wide;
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
