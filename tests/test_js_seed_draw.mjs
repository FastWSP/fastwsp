// ground.seed from Node, against the packed npm package: a fraction rounded onto a grid by chance (Rounded, roundOnto,
// verifyRounded) and one option drawn in proportion to its weight, or to exp of it (Choice, choose, verifyChoice); a
// stream is a seed and a name, a position a BigInt, and each answer is replayed from Seed.draw.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Choice, Rounded, Seed, choose, roundOnto, verifyChoice, verifyRounded } = ground.seed;
const refused = (name, words) => (e) => e.name === name && (words === undefined || e.message.includes(words));
const U64 = 2n ** 64n - 1n;
const MAX = "170141183460469231731687303715884105727";
const MIN = "-170141183460469231731687303715884105728";

// The words of a stream from `at`, read one at a time by Seed.draw, and a uniform draw below m by their rule.
const words = (seed, name, at) => {
  const s = new Seed(seed);
  const w = { used: 0n, draws: 0 };
  w.below = (m) => {
    w.draws += 1;
    const limit = (2n ** 64n / m) * m;
    for (;;) {
      const x = s.draw(name, (BigInt(at) + w.used) % 2n ** 64n);
      w.used += 1n;
      if (x < limit) return x % m;
    }
  };
  return w;
};

test("ground.seed.roundOnto: the worked rounding to the byte, and its record rebuilt", () => {
  const r = roundOnto("7/3", "1/2", 7, "round", 0);
  assert.deepEqual([r.x, r.grid, r.low, r.high, r.chance, r.at, r.used, r.up, r.result],
    ["7/3", "1/2", "2", "5/2", "2/3", 0n, 1n, true, "5/2"]);
  assert.equal(r.text(), "seed-rounded\nx 7/3\ngrid 1/2\nlow 2\nhigh 5/2\nchance 2/3\nat 0\nused 1\nup yes\n");
  assert.equal(r.bytes().length, 73);
  assert.equal(r.digest(), "4e7d34456166371adc1d6d55e16ec4f5c173f58a9109b8ebcc62a8d35326b6e1");
  assert.deepEqual([...verifyRounded(7, "round", r)], []);
  assert.ok(new Rounded(r.x, r.grid, r.low, r.high, r.chance, r.at, r.used, r.up).equals(r));
  assert.deepEqual([1, 2, U64].map((at) => roundOnto("7/3", "1/2", 7, "round", at).up), [false, true, false]);
  const far = roundOnto("1/9223372036854775809", 1, 7, "round", 2);
  assert.deepEqual([far.used, far.up], [4n, false]);
  assert.equal(far.digest(), "1a26719be9b433017d207c3b8add96afbdf01059c4c6c9abcaf098a54b4ce37f");
  assert.deepEqual([roundOnto(MAX, 1, 7, "round", 0).result, roundOnto(MIN, 2, 7, "round", 0).used], [MAX, 0n]);
  const low = roundOnto("-170141183460469231731687303715884105727", 2, 7, "round", 0);
  assert.deepEqual([low.low, low.chance, low.up], [MIN, "1/2", true]);
});

test("ground.seed.roundOnto: each rounding replayed from Seed.draw", () => {
  for (const [seed, name] of [[0, "round"], [U64, "x"]]) {
    for (let p = -12; p <= 12; p++) {
      for (const [grid, g] of [[1, [1n, 1n]], ["1/2", [1n, 2n]], ["2/3", [2n, 3n]], ["1/10", [1n, 10n]]]) {
        for (const at of [0, 5, U64]) {
          const r = roundOnto(`${p}/7`, grid, seed, name, at);
          // t = x / grid = (p * g1) / (7 * g0) in lowest terms; its remainder decides.
          let [n, d] = [BigInt(p) * g[1], 7n * g[0]];
          const gcd = (a, b) => (b === 0n ? (a < 0n ? -a : a) : gcd(b, a % b));
          const k = gcd(n, d);
          [n, d] = [n / k, d / k];
          const a = ((n % d) + d) % d;
          if (a === 0n) {
            assert.deepEqual([r.used, r.up, r.chance], [0n, false, "0"]);
            continue;
          }
          const w = words(seed, name, at);
          const up = w.below(d) < a;
          assert.deepEqual([r.used, r.up, r.chance], [w.used, up, d === 1n ? `${a}` : `${a}/${d}`]);
          assert.equal(verifyRounded(seed, name, r).length, 0);
        }
      }
    }
  }
});

test("ground.seed.roundOnto: every refusal by its name, and forged records", () => {
  for (const [x, grid, name] of [["1/2", 0, "OutsideDomain"], ["1/2", -1, "OutsideDomain"], ["1/2", MAX, "Overflow"],
    [2, `1/${MAX}`, "Overflow"], [MAX, 2, "Overflow"], ["1/18446744073709551616", 1, "Overflow"]]) {
    assert.throws(() => roundOnto(x, grid, 7, "round", 0), refused(name), `${x} ${grid}`);
  }
  for (const [bad, name] of [[-1, "OutsideDomain"], [2n ** 64n, "Overflow"], [1.5, "OutsideDomain"], [true, "OutsideDomain"]]) {
    assert.throws(() => roundOnto("1/3", 1, bad, "round", 0), refused(name));
    assert.throws(() => roundOnto("1/3", 1, 7, "round", bad), refused(name));
  }
  assert.throws(() => roundOnto(0.5, 1, 7, "round", 0), refused("InexactRefused"));
  assert.throws(() => new Rounded(1, 1, 1, 1, 1, 0, 1, false), refused("OutsideDomain"));
  assert.throws(() => new Rounded(1, 1, 1, 1, 0, 0, 1, false), refused("OutsideDomain"));
  const r = roundOnto("7/3", "1/2", 7, "round", 0);
  for (const forged of [new Rounded(r.x, r.grid, "5/2", r.high, r.chance, 0n, 1n, true),
    new Rounded(r.x, r.grid, r.low, "3", r.chance, 0n, 1n, true), new Rounded(r.x, r.grid, r.low, r.high, "1/3", 0n, 1n, true),
    new Rounded(r.x, r.grid, r.low, r.high, r.chance, 0n, 2n, true), new Rounded(r.x, r.grid, r.low, r.high, r.chance, 0n, U64, true),
    new Rounded(r.x, r.grid, r.low, r.high, r.chance, 0n, 1n, false), new Rounded("7/3", "1/2", 2, "5/2", 0, 0, 0, false)]) {
    assert.notEqual(verifyRounded(7, "round", forged).length, 0);
  }
});

test("ground.seed.choose: the worked draws to the byte, and their records rebuilt", () => {
  const c = choose([1, 2, 3], "plain", 7, "choice", 0, 64);
  assert.deepEqual([c.scale, c.options, c.index, c.at, c.used, c.draws, c.refused], ["plain", 3, 0, 0n, 2n, 2, 0]);
  assert.equal(c.text(), "seed-choice\nscale plain\noptions 3\nat 0\nused 2\ndraws 2\nrefused 0\nindex 0\n");
  assert.equal(c.digest(), "998e4eca15fd6271b4dd9ce7e076390fcb101cfc82bfe46e1fa80b1d5df5f717");
  assert.ok(new Choice(c.scale, c.options, c.index, c.at, c.used, c.draws, c.refused).equals(c));
  const e = choose([0, -1, "-1/2"], "exp", 7, "choice", 0, 64);
  assert.equal(e.digest(), "bfcc84d7b99c88b690260a90c4fdcb2ced23472e6f70f7b0cf7a0ecec2772d25");
  const w = choose([1, 2, 3], "plain", 7, "choice", U64, 64);
  assert.deepEqual([w.at, w.used, w.index], [U64, 2n, 0]);
  assert.equal(w.digest(), "9e527447b29790b75181f3a3a18b272267abb31228ea3995900542a8ef383e6c");
  for (const [args, want] of [[[[0, 0, 4], "plain", 7], [2, 6, 5]], [[[0, -1, "-1/2"], "exp", 3], [1, 3, 0]],
    [[[0, -1, "-1/2"], "exp", 0], [0, 3, 1]], [[[0, "-5/2"], "exp", 7], [0, 25, 7]],
    [[[0, "-36893488147419103233/2"], "exp", 7], [0, 25, 7]], [[[MAX, MAX], "exp", 7], [1, 1, 0]],
    [[[1, "1/18446744073709551615"], "plain", 7], [0, 17, 8]]]) {
    const d = choose(args[0], args[1], args[2], "choice", 0, 64);
    assert.deepEqual([d.index, d.draws, d.refused], want, JSON.stringify(args));
    assert.equal(verifyChoice(args[0], args[2], "choice", d).length, 0);
  }
  assert.equal(choose(new Array(2 ** 20).fill(1), "plain", 7, "choice", 0, 64).index, 866739);
});

test("ground.seed.choose: each plain draw replayed from Seed.draw", () => {
  for (let seed = 0; seed < 60; seed++) {
    const c = choose([1, 2, 3], "plain", seed, "laws", seed, 1 << 16);
    const w = words(seed, "laws", seed);
    let refusedRounds = 0;
    for (;;) {
      const i = Number(w.below(3n));
      // The weight's share of the largest: (i + 1)/3, accepted by a draw below 3 under i + 1.
      if (i === 2 || w.below(3n) < BigInt(i + 1)) {
        assert.deepEqual([c.index, c.used, c.draws, c.refused], [i, w.used, w.draws, refusedRounds]);
        break;
      }
      refusedRounds += 1;
    }
    assert.equal(verifyChoice([1, 2, 3], seed, "laws", c).length, 0);
    assert.ok(choose(["7/3", "14/3", 7], "plain", seed, "laws", seed, 1 << 16).equals(c));
  }
});

test("ground.seed.choose: each exp draw replayed from Seed.draw", () => {
  // Each option's gap below the largest as whole + a/b, and the coin of bias exp(-gap) from uniform draws.
  const cases = [[[0, -1, "-1/2"], [[0n, 0n, 1n], [1n, 0n, 1n], [0n, 1n, 2n]], [100, 99, "199/2"]],
    [[0, "-5/2"], [[0n, 0n, 1n], [2n, 1n, 2n]], ["7/3", "-1/6"]]];
  for (const [weights, gaps, shifted] of cases) {
    for (let seed = 0; seed < 60; seed++) {
      const c = choose(weights, "exp", seed, "laws", seed, 1 << 16);
      const w = words(seed, "laws", seed);
      const flip = (a, b, k) => (a < b && w.below(b) >= a ? false : k === 1n || w.below(k) === 0n);
      const trial = (a, b) => {
        let k = 1n;
        while (flip(a, b, k)) k += 1n;
        return k % 2n === 1n;
      };
      const coin = ([whole, a, b]) => {
        for (let i = 0n; i < whole; i++) if (!trial(1n, 1n)) return false;
        return a === 0n || trial(a, b);
      };
      let refusedRounds = 0;
      for (;;) {
        const i = Number(w.below(BigInt(weights.length)));
        if (coin(gaps[i])) {
          assert.deepEqual([c.index, c.used, c.draws, c.refused], [i, w.used, w.draws, refusedRounds]);
          break;
        }
        refusedRounds += 1;
      }
      assert.equal(verifyChoice(weights, seed, "laws", c).length, 0);
      assert.ok(choose(shifted, "exp", seed, "laws", seed, 1 << 16).equals(c));
    }
  }
});

test("ground.seed.choose: every refusal by its name, and forged records", () => {
  const record = new Choice("plain", 2, 0, 0, 1, 1, 0);
  for (const [weights, scale, name] of [[[], "plain", "OutsideDomain"], [[1, -1], "plain", "OutsideDomain"],
    [[0, 0], "plain", "OutsideDomain"], [[MIN], "plain", "OutsideDomain"], [[1, "1/18446744073709551616"], "plain", "Overflow"],
    [[0, "-1/18446744073709551616"], "exp", "Overflow"], [[MAX, MIN], "exp", "Overflow"], [[-1, MIN], "exp", "Overflow"]]) {
    assert.throws(() => choose(weights, scale, 7, "choice", 0, 0), refused(name), JSON.stringify(weights));
    assert.throws(() => verifyChoice(weights, 7, "choice", new Choice(scale, 2, 0, 0, 1, 1, 0)), refused(name));
  }
  assert.throws(() => choose(new Array(2 ** 20 + 1).fill(1), "plain", 7, "choice", 0, 64), refused("OutsideDomain"));
  assert.throws(() => choose([1, 2, 3], "plain", 3, "choice", 0, 1), (e) => e.name === "BudgetSpent" && e.budget === 1);
  assert.throws(() => choose([1], "softmax", 7, "choice", 0, 64), refused("OutsideDomain"));
  assert.throws(() => choose([1, 0.5], "plain", 7, "choice", 0, 64), refused("InexactRefused"));
  for (const [bad, name] of [[-1, "OutsideDomain"], [2n ** 64n, "Overflow"], [1.5, "OutsideDomain"], [true, "OutsideDomain"]]) {
    assert.throws(() => choose([1], "plain", bad, "choice", 0, 64), refused(name));
    assert.throws(() => verifyChoice([1], bad, "choice", record), refused(name));
  }
  assert.throws(() => choose([1], "plain", 7, "choice", 0, 2 ** 32), refused("Overflow"));
  // The WebAssembly build's usize is 32 bits: a count of options or an index past it is Overflow.
  assert.throws(() => new Choice("plain", 2 ** 32, 0, 0, 1, 1, 0), refused("Overflow"));
  assert.throws(() => new Choice("plain", 3, 2 ** 32, 0, 1, 1, 0), refused("Overflow"));
  for (const args of [["plain", 0, 0, 0, 1, 1, 0], ["plain", 3, 3, 0, 1, 1, 0], ["plain", 3, 0, 0, 1, 0, 0],
    ["plain", 3, 0, 0, 1, 2, 0], ["plain", 3, 0, 0, 4, 2, 2]]) {
    assert.throws(() => new Choice(...args), refused("OutsideDomain"), JSON.stringify(args));
  }
  const c = choose([0, -1, "-1/2"], "exp", 0, "choice", 0, 64);
  for (const f of [[(c.index + 1) % 3, c.used, c.draws, c.refused], [c.index, c.used + 1n, c.draws, c.refused],
    [c.index, U64, c.draws, c.refused], [c.index, c.used, c.draws + 1, c.refused], [c.index, c.used, c.draws, c.refused + 1]]) {
    // A forgery its constructor refuses never reaches the checker: that refusal is the answer.
    let forged;
    try {
      forged = new Choice("exp", 3, f[0], 0, f[1], f[2], f[3]);
    } catch (e) {
      assert.equal(e.name, "OutsideDomain");
      continue;
    }
    assert.notEqual(verifyChoice([0, -1, "-1/2"], 0, "choice", forged).length, 0);
  }
});
