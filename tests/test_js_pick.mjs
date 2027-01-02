// ground.pick from Node, against the packed npm package: a decision that can say nothing, or these tie, and whole
// seats shared out by claims, a tie given as the set of fair answers; exact numbers as text, each refusal by its name.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Decision, Rule, Shares, apportion, decide, verifyDecision, verifyShares } = ground.pick;
const TOP = 2n ** 127n - 1n, LOW = -(2n ** 127n);
const METHODS = ["hamilton", "jefferson", "webster", "adams", "dean", "huntington"];
const refused = (name) => (e) => e instanceof Error && e.name === name;
// What is not a count, with the refusal the reader of a whole number gives it.
const NOT_COUNTS = [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], ["1", "OutsideDomain"],
  [2n ** 64n, "Overflow"], [TOP, "Overflow"], [LOW, "OutsideDomain"]];

function decided(scores, rule) {
  const d = decide(scores, rule);
  assert.deepEqual(verifyDecision(scores, d), []);
  return d;
}

function shared(claims, seats, method) {
  const s = apportion(claims, seats, method);
  assert.deepEqual(verifyShares(claims, s), []);
  assert.deepEqual([s.method, s.seats], [method, seats]);
  return [s.sure, s.tied, s.open];
}

test("ground.pick.Rule: its floors, its margin and its text; a negative margin is refused", () => {
  const rule = new Rule("1/2", 0);
  assert.ok(rule instanceof Rule);
  assert.deepEqual([rule.margin, rule.above, rule.atLeast], ["1/2", "0", undefined]);
  assert.equal(rule.text(), "pick-rule\nabove 0\nat-least none\nmargin 1/2\n");
  assert.deepEqual([...rule.bytes()], [...new TextEncoder().encode(rule.text())]);
  assert.equal(rule.bytes().length, 43);
  assert.equal(rule.digest(), "e218b33b72963faa783f7a060f52058e807459a2e48a2cb8ec9b9f08165525a8");
  assert.deepEqual([new Rule().margin, new Rule().above, new Rule(0, null, "1/3").atLeast], ["0", undefined, "1/3"]);
  assert.equal(new Rule(0).text(), new Rule().text());
  for (const margin of [-1, "-1/3", LOW]) assert.throws(() => new Rule(margin), refused("OutsideDomain"));
  for (const bad of [[0.5], [0, 0.5], [0, null, 0.5]]) assert.throws(() => new Rule(...bad), refused("InexactRefused"));
});

test("ground.pick.decide: the best options tie, one leader is chosen, a failed floor says nothing", () => {
  let d = decided([3, 5, 5, 1], new Rule());
  assert.ok(d instanceof Decision);
  assert.deepEqual([d.options, d.best, d.tied, d.gap, d.verdict, d.choice], [4, "5", [1, 2], "2", "tied", undefined]);
  assert.ok(Object.isFrozen(d.tied));
  const text = "pick-decision\nabove none\nat-least none\nmargin 0\noptions 4\nbest 5\nverdict tied\ntied 1 2\ngap 2\n";
  assert.deepEqual([d.text(), d.bytes().length], [text, 93]);
  assert.equal(d.digest(), "2e7166319c7cb5a9a310ba17eefe7c9ca49e7093092d0eea1140dbb7a04a3b8f");
  assert.equal(new Decision(new Rule(), 4, 5, [1, 2], 2).text(), text);
  assert.equal(d.rule.text(), new Rule().text());
  d = decided(["1/2", "1/3"], new Rule());
  assert.deepEqual([d.best, d.tied, d.gap, d.verdict, d.choice], ["1/2", [0], "1/6", "chosen", 0]);
  d = decided([0, 0], new Rule(0, 0));
  assert.deepEqual([d.best, d.tied, d.gap, d.verdict, d.choice], ["0", [], undefined, "nothing", undefined]);
  d = decided([], new Rule());
  assert.deepEqual([d.options, d.best, d.tied, d.gap, d.verdict], [0, undefined, [], undefined, "nothing"]);
  d = decided([5, 2], new Rule(0, undefined, 5));
  assert.deepEqual([d.tied, d.gap, d.choice], [[0], "3", 0]);
  assert.equal(decided([5, 2], new Rule(0, 5)).verdict, "nothing");
  assert.equal(decided([7], new Rule()).choice, 0);
});

test("ground.pick.decide: a margin ties what it reaches; raising it removes nothing; a shift moves the best alone", () => {
  const scores = [10, 9, 7];
  let d = decided(scores, new Rule(1));
  assert.deepEqual([d.best, d.tied, d.gap, d.verdict], ["10", [0, 1], "3", "tied"]);
  let last = [];
  for (const margin of [0, "1/2", 1, 2, 3, 100]) {
    d = decided(scores, new Rule(margin));
    assert.ok(last.every((i) => d.tied.includes(i)), `${margin}`);
    last = d.tied;
  }
  assert.deepEqual(last, [0, 1, 2]);
  const rule = new Rule(0, 3, 9);
  const moved = decided([9, 2, 4, 9], rule);
  d = decided([4, 9, 9, 2], rule);
  assert.deepEqual([d.tied, moved.tied, d.best, d.gap], [[1, 2], [0, 3], moved.best, moved.gap]);
  const shifted = decided([11, 16, 16, 9], new Rule(0, 10, 16));
  assert.deepEqual([shifted.tied, shifted.gap, shifted.best], [d.tied, d.gap, "16"]);
});

test("ground.pick.decide: the extreme integers decide or are refused, and so are too many options", () => {
  let d = decided([TOP, TOP - 1n], new Rule());
  assert.deepEqual([d.choice, d.gap], [0, "1"]);
  d = decided([LOW, LOW], new Rule());
  assert.deepEqual([d.tied, d.gap], [[0, 1], undefined]);
  for (const [scores, margin] of [[[TOP, LOW], 0], [[LOW], 1], [[LOW + 1n, LOW], 0]]) {
    assert.throws(() => decide(scores, new Rule(margin)), refused("Overflow"));
  }
  assert.deepEqual(decided([TOP], new Rule(1)).tied, [0]);
  assert.equal(decided([TOP, 0], new Rule(1)).choice, 0);
  assert.throws(() => decide([0.5], new Rule()), refused("InexactRefused"));
  assert.throws(() => verifyDecision([0.5], decide([1], new Rule())), refused("InexactRefused"));
  const scores = new Array(2 ** 20 + 1).fill(1);
  assert.throws(() => decide(scores, new Rule()), refused("OutsideDomain"));
  d = decide(scores.slice(1), new Rule());
  assert.deepEqual([d.tied.length, d.gap], [2 ** 20, undefined]);
  assert.throws(() => verifyDecision(scores, d), refused("OutsideDomain"));
  assert.deepEqual(verifyDecision(scores.slice(1), d), []);
});

test("ground.pick.Decision: refused where its parts cannot stand, and a forged one is found", () => {
  const plain = new Rule();
  for (const parts of [[2 ** 20 + 1, 1, [], null], [3, 1, [1, 1], null], [3, 1, [2, 1], null], [3, 1, [3], null],
    [0, 1, [], null], [2, null, [], null], [2, 1, [], 1]]) {
    assert.throws(() => new Decision(plain, ...parts), refused("OutsideDomain"), JSON.stringify(parts));
  }
  assert.equal(new Decision(plain, 0, null, [], null).verdict, "nothing");
  assert.equal(new Decision(plain, 2 ** 20, 1, [2 ** 20 - 1]).choice, 2 ** 20 - 1);
  for (const [bad, name] of NOT_COUNTS) {
    assert.throws(() => new Decision(plain, bad, 1, [], null), refused(name), `${bad}`);
    assert.throws(() => new Decision(plain, 3, 1, [bad], null), refused(name), `${bad}`);
  }
  assert.throws(() => new Decision(plain, 2, 1, 0, null), refused("OutsideDomain"));
  assert.throws(() => new Decision(plain, 2, 0.5, [0], null), refused("InexactRefused"));
  assert.throws(() => new Decision(plain, 2, 1, [0], 0.5), refused("InexactRefused"));
  const scores = [10, 9, 7], rule = new Rule(1);
  const real = decided(scores, rule);
  for (const parts of [[4, 10, [0, 1], 3], [2, 10, [0, 1], 3], [3, 11, [0, 1], 3], [3, 9, [0, 1], 3], [3, 10, [0], 3],
    [3, 10, [0, 1, 2], null], [3, 10, [0, 2], 3], [3, 10, [], null], [3, 10, [0, 1], 2], [3, 10, [0, 1], null]]) {
    const forged = new Decision(rule, ...parts);
    assert.notEqual(forged.text(), real.text());
    const reasons = verifyDecision(scores, forged);
    assert.ok(reasons.length > 0 && reasons.every((r) => typeof r === "string"), JSON.stringify(parts));
  }
  assert.ok(verifyDecision(scores, new Decision(new Rule(0, 10), 3, 10, [0], null)).length > 0);
  assert.ok(verifyDecision([4, 4], new Decision(plain, 2, 4, [0, 1], 1)).length > 0);
});

test("ground.pick.apportion: the methods on the worked tables, and the records' own quotients", () => {
  let claims = [1500, 1500, 900, 500, 500, 200];
  assert.deepEqual(shared(claims, 25, "hamilton"), [[7, 7, 4, 3, 3, 1], [], 0]);
  assert.deepEqual(shared(claims, 26, "hamilton"), [[8, 8, 5, 2, 2, 1], [], 0]);
  const s = apportion(claims, 26, "hamilton");
  assert.ok(s instanceof Shares);
  const text = "pick-shares\nmethod hamilton\nseats 26\nsure 8 8 5 2 2 1\ntied none\nopen 0\n";
  assert.deepEqual([s.text(), s.bytes().length], [text, 71]);
  assert.equal(s.digest(), "008d33182af5fcf95dc808bbc1d3581586ae36fb60ee851917d3a86878c65dd7");
  assert.deepEqual([s.only, s.open, s.tied], [[8, 8, 5, 2, 2, 1], 0, []]);
  assert.ok(Object.isFrozen(s.sure) && Object.isFrozen(s.tied) && Object.isFrozen(s.only));
  claims = [47000, 16000, 15800, 12000, 6100, 3100];
  assert.deepEqual(shared(claims, 11, "hamilton")[0], [5, 2, 2, 1, 1, 0]);
  assert.deepEqual(shared(claims, 10, "hamilton")[0], [5, 2, 1, 1, 1, 0]);
  assert.deepEqual(shared([6, 6, 2], 10, "hamilton")[0], [4, 4, 2]);
  assert.deepEqual(shared([6, 6, 2], 11, "hamilton")[0], [5, 5, 1]);
  claims = [46000, 25100, 12210, 8350, 8340];
  assert.deepEqual(shared(claims, 21, "jefferson"), [[11, 6, 2, 1, 1], [], 0]);
  assert.deepEqual(shared(claims, 21, "webster"), [[9, 5, 3, 2, 2], [], 0]);
  assert.deepEqual(shared(claims, 21, "hamilton"), [[10, 5, 2, 2, 2], [], 0]);
  assert.equal(apportion(claims, 21, "webster").digest(), "6b539a08a8c2a3a3918f12db7c970360c7a6b028ea4fd4a7215c021e1f340d91");
  // Quotients 3.99 and 3.01 round down to three each; 3.51 and 3.49 round at one half to four and three.
  assert.deepEqual(shared([399, 301], 6, "jefferson")[0], [3, 3]);
  assert.deepEqual(shared([351, 349], 7, "webster")[0], [4, 3]);
  // Huntington (1928): Example 9 under his five methods (p. 101), a tie of equal proportions (p. 99), and the
  // divisor of no seats, 0 for the last three, the larger claim first.
  const five = { adams: [7, 5, 4], dean: [7, 6, 3], huntington: [7, 6, 3], webster: [7, 6, 3], jefferson: [8, 5, 3] };
  for (const [m, seats] of Object.entries(five)) assert.deepEqual(shared([726, 539, 335], 16, m), [seats, [], 0], m);
  assert.equal(apportion([726, 539, 335], 16, "huntington").digest(), "9b739ed85e8119e3a8fe0ce34b40d79f189fc5b8df7c4b81530b7520e7465eca");
  assert.deepEqual(shared([10, 1], 27, "huntington"), [[24, 2], [0, 1], 1]);
  for (const m of ["adams", "dean", "huntington"]) {
    assert.deepEqual(shared([5, 3, 3, 1], 2, m), [[1, 0, 0, 0], [1, 2], 1], m);
    assert.deepEqual(shared([2n ** 100n - 1n, 1], 2 ** 20, m), [[2 ** 20 - 1, 1], [], 0], m);
  }
  for (const m of METHODS.slice(1)) assert.deepEqual(shared([2n ** 99n, 2n ** 99n - 1n], 2 ** 20, m), [[2 ** 19, 2 ** 19], [], 0], m);
});

test("ground.pick.apportion: a tie is given whole, and an answer takes the open seats and no others", () => {
  for (const m of METHODS) {
    assert.deepEqual(shared([1, 1], 1, m), [[0, 0], [0, 1], 1]);
    assert.deepEqual(shared([1, 1, 1], 2 ** 20, m), [[349525, 349525, 349525], [0, 1, 2], 1]);
    assert.deepEqual(shared([0, 5], 3, m), [[0, 3], [], 0]);
    assert.deepEqual(shared([5, 3, 2], 0, m), [[0, 0, 0], [], 0]);
    assert.deepEqual(shared([], 0, m), [[], [], 0]);
    assert.deepEqual(shared(["1/2", "1/3", "1/6"], 6, m), [[3, 2, 1], [], 0]);
  }
  assert.deepEqual(shared([2, 1], 2, "hamilton"), [[1, 1], [], 0]);
  assert.deepEqual(shared([2, 1], 2, "jefferson"), [[1, 0], [0, 1], 1]);
  assert.deepEqual(shared([2, 1], 2, "webster"), [[1, 1], [], 0]);
  assert.equal(apportion([2, 1], 2, "jefferson").digest(), "0ed18af63c1fec8d9f775f07b5496376e237275dfa47e19ff51c28cb6822ba83");
  assert.deepEqual(shared([3, 1], 2, "hamilton"), [[1, 0], [0, 1], 1]);
  assert.deepEqual(shared([3, 1], 2, "jefferson"), [[2, 0], [], 0]);
  assert.deepEqual(shared([3, 1], 2, "webster"), [[1, 0], [0, 1], 1]);
  const sixths = ["1/2", "1/3", "1/6"];
  assert.deepEqual(shared(sixths, 5, "hamilton"), [[2, 2, 1], [], 0]);
  assert.deepEqual(shared(sixths, 5, "webster"), [[2, 2, 1], [], 0]);
  assert.deepEqual(shared(sixths, 5, "jefferson"), [[2, 1, 0], [0, 1, 2], 2]);
  const s = apportion(sixths, 5, "jefferson");
  assert.equal(s.only, undefined);
  assert.deepEqual([s.answer([0, 2]), s.answer([1, 2])], [[3, 1, 1], [2, 2, 1]]);
  for (const chosen of [[], [0], [0, 1, 2], [1, 0], [0, 0], [0, 3]]) {
    assert.throws(() => s.answer(chosen), refused("OutsideDomain"), JSON.stringify(chosen));
  }
  assert.ok([[3, 2, 0], [3, 1, 1], [2, 2, 1]].every((a) => s.contains(a)));
  assert.ok(![[2, 1, 0], [3, 2, 1], [4, 1, 0], [2, 1, 2], [3, 2], []].some((a) => s.contains(a)));
  const one = apportion([3, 1], 2, "jefferson");
  assert.deepEqual([one.only, one.answer([])], [[2, 0], [2, 0]]);
  assert.throws(() => one.answer([0]), refused("OutsideDomain"));
  for (const [bad, name] of NOT_COUNTS) {
    assert.throws(() => s.answer([bad, 1]), refused(name), `${bad}`);
    assert.throws(() => s.contains([bad, 1, 0]), refused(name), `${bad}`);
  }
});

test("ground.pick.apportion: the largest sizes are shared and the next are refused, as the checker refuses them", () => {
  const top = 2n ** 100n;
  assert.deepEqual(shared([top], 2 ** 20, "hamilton"), [[2 ** 20], [], 0]);
  assert.deepEqual(shared([top - 1n, 1], 2 ** 20, "webster"), [[2 ** 20, 0], [], 0]);
  assert.deepEqual(shared([`1/${top}`], 3, "jefferson"), [[3], [], 0]);
  const many = new Array(2 ** 16 + 1).fill(1);
  for (const m of METHODS) {
    const [sure, tied, open] = shared(many.slice(1), 1, m);
    assert.deepEqual([sure.length, tied.length, open], [2 ** 16, 2 ** 16, 1]);
    for (const [claims, seats] of [[many, 1], [[1], 2 ** 20 + 1], [[1, -1], 1], [[LOW], 0], [[0, 0], 1], [[], 1], [[TOP, -1], 1]]) {
      assert.throws(() => apportion(claims, seats, m), refused("OutsideDomain"), `${m} ${seats}`);
    }
    for (const [claims, seats] of [[[TOP], 1], [[top + 1n], 0], [[top, 1], 1], [[`1/${top + 1n}`], 1], [[`1/${TOP}`, `1/${TOP - 1n}`], 1]]) {
      assert.throws(() => apportion(claims, seats, m), refused("Overflow"), `${m} ${claims}`);
    }
    const s = new Shares(m, 1, [1], [], 0);
    for (const claims of [many, [-1], [0], []]) assert.throws(() => verifyShares(claims, s), refused("OutsideDomain"));
    for (const claims of [[TOP], [`1/${top + 1n}`], [top, 1]]) assert.throws(() => verifyShares(claims, s), refused("Overflow"));
    assert.throws(() => apportion([0.5], 1, m), refused("InexactRefused"));
    assert.throws(() => verifyShares([0.5], s), refused("InexactRefused"));
    for (const [bad, name] of NOT_COUNTS) assert.throws(() => apportion([1], bad, m), refused(name), `${bad}`);
  }
  for (const word of ["dhondt", "", "Hamilton", "huntington_hill"]) {
    assert.throws(() => apportion([1], 1, word), (e) => refused("OutsideDomain")(e) && e.message.endsWith("webster, adams, dean or huntington"));
    assert.throws(() => new Shares(word, 1, [1], [], 0), refused("OutsideDomain"));
  }
});

test("ground.pick.Shares: refused where its parts cannot stand, and forged shares are found", () => {
  for (const parts of [[1, new Array(2 ** 16 + 1).fill(0), [], 0], [2 ** 20 + 1, [1], [], 0], [1, [2, 0], [], 0],
    [2, [1, 1], [1, 0], 1], [2, [1, 1], [0, 0], 1], [2, [1, 1], [0, 2], 1], [2, [1, 1], [0, 1], 2], [2, [1, 1], [0, 1], 0],
    [2, [1, 1], [], 1], [2, [1, 1], [0], 1], [1, [2n ** 64n - 1n], [], 0]]) {
    assert.throws(() => new Shares("hamilton", ...parts), refused("OutsideDomain"), JSON.stringify(parts.slice(2)));
  }
  const top = new Shares("hamilton", 2 ** 20, [2 ** 20, 0], [0, 1], 1);
  assert.deepEqual(top.answer([0]), [2 ** 20 + 1, 0]);
  assert.notEqual(top.text(), new Shares("webster", 2 ** 20, [2 ** 20, 0], [0, 1], 1).text());
  for (const [bad, name] of NOT_COUNTS) {
    for (const parts of [[bad, [1], [], 0], [1, [bad], [], 0], [2, [1, 1], [bad, 1], 1], [2, [1, 1], [0, 1], bad]]) {
      assert.throws(() => new Shares("hamilton", ...parts), refused(name), `${bad}`);
    }
  }
  const claims = [2, 1];
  for (const m of METHODS) {
    const real = apportion(claims, 2, m);
    const forgeries = [[[1, 1], [], 0], [[2, 0], [], 0], [[0, 2], [], 0], [[1, 0], [0, 1], 1], [[0, 1], [0, 1], 1],
      [[1, 0], [], 0], [[1, 1, 0], [], 0], [[2], [], 0], [[0, 0], [0, 1], 1]].map((parts) => new Shares(m, 2, ...parts));
    assert.equal(forgeries.filter((f) => f.text() === real.text()).length, 1);
    for (const f of forgeries) assert.equal(verifyShares(claims, f).length === 0, f.text() === real.text(), `${m} ${f.text()}`);
    assert.ok(verifyShares(claims, new Shares(m, 3, real.sure, real.tied, real.open)).length > 0);
    assert.ok(verifyShares([0, 5], new Shares(m, 3, [1, 2], [], 0)).length > 0);
    assert.deepEqual(verifyShares([0, 0], new Shares(m, 0, [0, 0], [], 0)), []);
    assert.ok(verifyShares([0, 0], new Shares(m, 0, [0], [], 0)).length > 0);
  }
});

test("ground.pick.apportion: the value is exactly the set of fair answers on every small case", () => {
  const fair = (claims, seats, a, m) => {
    const total = claims.reduce((t, c) => t + c, 0);
    if (a.reduce((t, x) => t + x, 0) !== seats) return false;
    if (seats === 0) return true;
    if (m === "hamilton") {
      const quotas = claims.map((c) => [Math.floor((c * seats) / total), (c * seats) % total]);
      if (a.some((x, i) => x !== quotas[i][0] && x !== quotas[i][0] + 1)) return false;
      const down = quotas.filter(([f], i) => a[i] === f).map(([, r]) => r);
      const up = quotas.filter(([f], i) => a[i] === f + 1).map(([, r]) => r);
      return down.length === 0 || up.length === 0 || Math.max(...down) <= Math.min(...up);
    }
    if (m === "jefferson" || m === "webster") {
      const d = (k) => 2 * k + (m === "webster" ? 1 : 2);
      return claims.every((ci, i) => claims.every((cj, j) => a[j] === 0 || ci * d(a[j] - 1) <= cj * d(a[i])));
    }
    // Balinski and Young's d(k) = k, 2k(k + 1)/(2k + 1) and sqrt(k(k + 1)), the last by its square, as
    // [p/0 or not, numerator, denominator], with p/0 > q/0 for p > q, and a claim of 0 at 0.
    const rank = (c, k) => {
      if (c === 0) return [false, 0, 1];
      const [n, d] = m === "adams" ? [c, k] : m === "dean" ? [c * (2 * k + 1), 2 * k * (k + 1)] : [c * c, k * (k + 1)];
      return [d === 0, n, d];
    };
    const atMost = ([x0, xn, xd], [y0, yn, yd]) => (x0 && y0 ? xn <= yn : x0 ? false : y0 ? true : xn * yd <= yn * xd);
    return claims.every((ci, i) => claims.every((cj, j) => a[j] === 0 || atMost(rank(ci, a[i]), rank(cj, a[j] - 1))));
  };
  const vectors = (n, total) => (n === 0 ? (total === 0 ? [[]] : [])
    : Array.from({ length: total + 1 }, (_, first) => vectors(n - 1, total - first).map((rest) => [first, ...rest])).flat());
  let cases = 0;
  for (const n of [1, 2, 3]) {
    for (let code = 1; code < 4 ** n; code++) {
      const claims = Array.from({ length: n }, (_, i) => Math.floor(code / 4 ** i) % 4);
      for (let seats = 0; seats < 6; seats++) {
        for (const m of METHODS) {
          const s = apportion(claims, seats, m);
          assert.deepEqual(verifyShares(claims, s), []);
          for (const a of vectors(n, seats)) assert.equal(s.contains(a), fair(claims, seats, a, m), `${claims} ${seats} ${m} ${a}`);
          assert.equal(apportion(claims.map((c) => `${7 * c}/3`), seats, m).text(), s.text());
          assert.equal(s.sure.reduce((t, x) => t + x, 0) + s.open, seats);
          assert.ok(claims.every((c, i) => c > 0 || s.sure[i] === 0));
          cases += 1;
        }
      }
    }
  }
  assert.equal(cases, (3 + 15 + 63) * 6 * 6);
});
