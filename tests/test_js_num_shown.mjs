// ground.num from Node, against the packed npm package: a decimal as shown, read as every value that rounds to it
// (Shown, verifyReading); the texts, bytes and digests are the ones Rust and Python give, each end an exact text.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Shown, verifyReading } = ground.num;
const refused = (name, words) => (e) => e.name === name && (words === undefined || e.message.includes(words));
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const MAX = "170141183460469231731687303715884105727";
const MIN = "-170141183460469231731687303715884105728";

test("ground.num.Shown: a half shown to two places, to the byte and the digest", () => {
  const s = Shown.read("0.50");
  assert.deepEqual([s.value, s.digits, s.lo, s.hi], ["1/2", 2, "99/200", "101/200"]);
  assert.deepEqual(["1/2", "101/200", "51/100", "99/200", "49/100"].map((q) => s.against(q)),
    ["cannot-tell", "cannot-tell", "below", "at-or-above", "at-or-above"]);
  assert.equal(s.text(), "num-shown\nvalue 1/2\ndigits 2\nlo 99/200\nhi 101/200\n");
  assert.equal(s.bytes().length, 50);
  assert.equal(s.digest(), "7eaa6993f80ed1e801a41c305ed97d4ea00d82483aa4542bedf60d601ebdbb90");
  assert.equal(sha(s.bytes()), s.digest());
  assert.equal(s.decimal(), "0.50");
  assert.ok(s.equals(new Shown("1/2", 2)));
  assert.ok(s.equals(new Shown("1/2", 2n)));
});

test("ground.num.Shown: the other worked readings", () => {
  const n6 = Shown.read("-1.25");
  assert.deepEqual([n6.value, n6.lo, n6.hi], ["-5/4", "-251/200", "-249/200"]);
  assert.equal(n6.digest(), "f7f0e7f2478e8eb07c31d0d9276e1bbf0dd20f86c19190c0ff2268bfeb00ce27");
  const zero = Shown.read("-0.0");
  assert.deepEqual([zero.value, zero.lo, zero.hi, zero.decimal()], ["0", "-1/20", "1/20", "0.0"]);
  const seven = Shown.read("7");
  assert.deepEqual(["13/2", "15/2", 8, MAX, MIN].map((q) => seven.against(q)),
    ["at-or-above", "cannot-tell", "below", "below", "at-or-above"]);
  assert.equal(Shown.read("0.5").against("27/50"), "cannot-tell");
  assert.equal(Shown.read("007.10").decimal(), "7.10");
  const nines = "9".repeat(36);
  assert.deepEqual([Shown.read(nines).lo, Shown.read(nines).hi],
    ["1999999999999999999999999999999999997/2", "1999999999999999999999999999999999999/2"]);
  assert.ok(new Shown("999999999999999999999999999999999999", 0).equals(Shown.read(nines)));
  const tiny = "0." + "0".repeat(34) + "1";
  assert.equal(Shown.read(tiny).against(0), "at-or-above");
  assert.equal(Shown.read(tiny).decimal(), tiny);
  assert.deepEqual([new Shown("1/4", 2).lo, new Shown(5, 0).hi], ["49/200", "11/2"]);
});

test("ground.num.Shown: every refusal by its name", () => {
  for (const t of ["", "-", "1e3", "+1", ".5", "5.", "1/2", "1,5", " 1", "1 ", "--1", "0x10", "1.2.3", "\u0661"]) {
    assert.throws(() => Shown.read(t), refused("GrammarError"), t);
    assert.throws(() => verifyReading(t, 0, 0, 0, "below"), refused("GrammarError"), t);
  }
  for (const t of ["9".repeat(37), "0." + "0".repeat(36), MAX, MIN]) {
    assert.throws(() => Shown.read(t), refused("OutsideDomain", "digits"), t);
    assert.throws(() => verifyReading(t, 0, 0, 0, "below"), refused("OutsideDomain"), t);
  }
  for (const [v, d] of [["1/3", 2], ["1/4", 1], ["1" + "0".repeat(36), 0], [MAX, 0], [MIN, 0], [0, 36]]) {
    assert.throws(() => new Shown(v, d), refused("OutsideDomain"), `${v} ${d}`);
  }
  assert.throws(() => new Shown(0.5, 1), refused("InexactRefused"));
  assert.throws(() => Shown.read("1").against(0.5), refused("InexactRefused"));
  assert.throws(() => new Shown(1, -1), refused("OutsideDomain"));
  assert.throws(() => new Shown(1, 1.5), refused("OutsideDomain"));
  assert.throws(() => new Shown(1, 2 ** 32), refused("Overflow"));
  assert.throws(() => verifyReading("1", 0, "1/2", "3/2", "above"), refused("OutsideDomain"));
});

test("ground.num.verifyReading: the true reading passes, each end and side forged does not", () => {
  for (const [t, q] of [["0.50", "1/2"], ["-1.25", "-5/4"], ["7", 8], ["-0.0", 0]]) {
    const s = Shown.read(t);
    const side = s.against(q);
    assert.deepEqual([...verifyReading(t, q, s.lo, s.hi, side)], []);
    assert.ok(Object.isFrozen(verifyReading(t, q, s.lo, s.hi, side)));
    for (const other of ["below", "at-or-above", "cannot-tell"].filter((x) => x !== side)) {
      assert.notEqual(verifyReading(t, q, s.lo, s.hi, other).length, 0);
    }
    for (const end of [MAX, MIN, s.hi]) assert.notEqual(verifyReading(t, q, end, s.hi, side).length, 0);
    for (const end of [MAX, MIN, s.lo]) assert.notEqual(verifyReading(t, q, s.lo, end, side).length, 0);
  }
});
