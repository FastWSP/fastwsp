// ground.tally on the npm package: the pair fold and the heavy fold give what Rust and Python give, byte for byte.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { PairFold, HeavyFold, checkPairs, checkHeavy } = ground.tally;
const text = (bytes) => Buffer.from(bytes).toString("latin1");
const bytes = (s) => new Uint8Array(Buffer.from(s, "latin1"));
const X1 = "record 11\ntally-pairs\nreach 1\n1\ntokens 1\n4\ncuts 1\n0\nhead 1\n1\ntoken 1\na\ntail 1\n1\ntoken 1\nb\n" +
  "ones 1\n2\ntoken 1\na\ncount 1\n2\ntoken 1\nb\ncount 1\n2\npairs 1\n2\nfirst 1\na\nsecond 1\nb\ncount 1\n2\n" +
  "first 1\nb\nsecond 1\na\ncount 1\n1\n";
const X5 = "record 11\ntally-pairs\nreach 1\n5\ntokens 1\n0\ncuts 1\n0\nhead 1\n0\ntail 1\n0\nones 1\n0\npairs 1\n0\n";
const Y1 = "record 11\ntally-heavy\ncounters 1\n2\nseen 1\n7\nheld 1\n1\ntoken 1\na\ncount 1\n1\n";
const MOST = 18446744073709551615n;
// What each whole number gives where it is not taken: below 0 or not whole is outside the domain, past 32 bits an
// overflow.
const EXTREMES = [[-1, "OutsideDomain"], [2 ** 32, "Overflow"], [2n ** 64n, "Overflow"], [-(2n ** 127n), "OutsideDomain"],
  [2n ** 127n - 1n, "Overflow"], [1.5, "OutsideDomain"], ["1", "OutsideDomain"], [true, "OutsideDomain"]];

function pairsOf(reach, marks, budget = 2 ** 32 - 1) {
  const fold = new PairFold(reach, budget);
  for (const mark of marks) {
    if (mark === null) fold.cut(); else fold.push([mark]);
  }
  return fold;
}

function heavyOf(counters, tokens) {
  const fold = new HeavyFold(counters);
  fold.push([...tokens]);
  return fold;
}

function every(alphabet, longest) {
  let last = [[]];
  const out = [[]];
  for (let n = 0; n < longest; n++) {
    last = last.flatMap((list) => alphabet.map((mark) => [...list, mark]));
    out.push(...last);
  }
  return out;
}

test("ground.tally.PairFold: the worked folds are the ones written", () => {
  const x1 = new PairFold(1, 9);
  x1.push(["a", "b", "a", "b"]);
  assert.deepEqual([x1.reach(), x1.budget(), x1.tokens(), x1.cuts(), x1.entries()], [1, 9, 4, 0, 4]);
  assert.deepEqual([x1.head(), x1.tail()], [["a"], ["b"]]);
  assert.deepEqual(x1.ones(), [["a", 2], ["b", 2]]);
  assert.deepEqual(x1.pairs(), [["a", "b", 2], ["b", "a", 1]]);
  assert.deepEqual([x1.count("a"), x1.count("c"), x1.pair("a", "b"), x1.pair("a", "a")], [2, 0, 2, 0]);
  assert.ok(x1.bytes() instanceof Uint8Array);
  assert.equal(text(x1.bytes()), X1);
  assert.equal(x1.bytes().length, 211);
  assert.equal(x1.digest(), "481f0d12a747ba301857244f1fb4f25b3efdd4507f3ae0013e3dfc6809d14091");
  const x2 = new PairFold(2, 9);
  x2.push(["a", "b", "a", "b"]);
  assert.deepEqual(x2.pairs(), [["a", "a", 1], ["a", "b", 2], ["b", "a", 1], ["b", "b", 1]]);
  assert.deepEqual([x2.head(), x2.tail(), x2.entries(), x2.bytes().length], [["a", "b"], ["a", "b"], 6, 293]);
  assert.equal(x2.digest(), "fa0a02116de756d44c4c43fba56804ea93ba28142a721359a933b379f347a198");
  const x3 = pairsOf(2, ["a", "b", null, "a", "b"]);
  assert.deepEqual([x3.pairs(), x3.cuts(), x3.bytes().length], [[["a", "b", 2]], 1, 200]);
  assert.equal(x3.digest(), "fe5c64ffa61ae9c51b4cacf8850909492a1fa3323998dc4269d9b36a5e878f94");
  const left = pairsOf(2, ["a", "b"], 9);
  left.merge(pairsOf(2, ["a", "b"], 9));
  assert.equal(left.digest(), x2.digest());
  const x5 = new PairFold(5, 0);
  assert.equal(text(x5.bytes()), X5);
  assert.equal(x5.digest(), "81eb1ab2b64dc088d09b3a1c5b51fef5cdcbe7198d406e77a8341e4f75469422");
  const x6 = new PairFold(3, 9);
  x6.push(["x", "x", "x", "x", "x"]);
  assert.deepEqual([x6.pair("x", "x"), x6.count("x"), x6.head(), x6.tail()], [9, 5, ["x", "x", "x"], ["x", "x", "x"]]);
  const x7 = pairsOf(4, ["a", null, null, "b"]);
  assert.deepEqual([x7.cuts(), x7.pairs(), x7.head(), x7.tail()], [2, [], ["a"], ["b"]]);
  assert.equal(x7.digest(), "0094376b8be67490affdb3e03edc0e59d4e38890c5f524b67a76176d3a958a4d");
});

test("ground.tally.PairFold: cut anywhere and merged it is the whole, and checkPairs accepts it", () => {
  for (const reach of [1, 2, 3]) {
    for (const marks of every(["a", "b", null], 5)) {
      const whole = pairsOf(reach, marks);
      assert.equal(checkPairs(marks, reach, whole), true);
      assert.equal(checkPairs(marks, reach + 1, whole), false);
      assert.equal(text(PairFold.read(whole.bytes(), whole.budget()).bytes()), text(whole.bytes()));
      for (let at = 0; at <= marks.length; at++) {
        const left = pairsOf(reach, marks.slice(0, at));
        left.merge(pairsOf(reach, marks.slice(at)));
        assert.equal(left.digest(), whole.digest(), `${JSON.stringify(marks)} cut at ${at}, reach ${reach}`);
      }
      if (!marks.includes(null)) {
        const once = new PairFold(reach, 99);
        once.push(marks);
        assert.equal(once.digest(), whole.digest());
      }
    }
  }
  // Associative, with the empty fold as its identity.
  for (const marks of every(["a", "b", null], 4)) {
    const whole = pairsOf(2, marks);
    for (let i = 0; i <= marks.length; i++) {
      for (let j = i; j <= marks.length; j++) {
        const [a, b, c] = [marks.slice(0, i), marks.slice(i, j), marks.slice(j)];
        const first = pairsOf(2, a);
        first.merge(pairsOf(2, b));
        first.merge(pairsOf(2, c));
        const rest = pairsOf(2, b);
        rest.merge(pairsOf(2, c));
        const second = pairsOf(2, a);
        second.merge(rest);
        assert.deepEqual([first.digest(), second.digest()], [whole.digest(), whole.digest()]);
      }
    }
    const empty = new PairFold(2, 99);
    empty.merge(whole);
    whole.merge(new PairFold(2, 0));
    assert.equal(empty.digest(), whole.digest());
  }
});

test("ground.tally.PairFold: the sentence Church and Hanks work is counted as they print it", () => {
  // Church & Hanks (1990), p. 24, at their window of five words, a reach of 4: f(prohibited) = 1 and
  // f(prohibited, from) = 2.
  const sentence = "Library workers were prohibited from saving books from this heap of ruins".split(" ");
  const fold = new PairFold(4, 47);
  fold.push(sentence);
  assert.deepEqual([fold.count("prohibited"), fold.count("from")], [1, 2]);
  assert.deepEqual([fold.pair("prohibited", "from"), fold.pair("from", "prohibited")], [2, 0]);
  assert.deepEqual([fold.tokens(), fold.cuts(), fold.entries(), fold.bytes().length], [12, 0, 47, 1895]);
  // The digest Rust and Python give, and the plain reference written apart from the library.
  assert.equal(fold.digest(), "87f01141ca048be68256c9140b35fbb40691202aa0c4ad1120a8a3c14c041f66");
  assert.equal(checkPairs(sentence, 4, fold), true);
  assert.equal(checkPairs(sentence, 3, fold), false);
  // One entry short and the sentence is refused whole.
  const short = new PairFold(4, 46);
  assert.throws(() => short.push(sentence), { name: "BudgetSpent", budget: 46 });
  assert.equal(short.tokens(), 0);
  // The second "from" stands four places after "prohibited": a reach of 3 counts the pair once.
  assert.equal(pairsOf(3, sentence).pair("prohibited", "from"), 1);
  // Counted exactly, n tokens with no cut hold r·n − r(r + 1)/2 pairs at reach r.
  for (let reach = 1; reach <= 7; reach++) {
    const all = pairsOf(reach, sentence).pairs().reduce((sum, [, , count]) => sum + count, 0);
    assert.equal(all, reach * 12 - (reach * (reach + 1)) / 2);
  }
  // Cut anywhere and merged, it is the fold of the whole.
  for (let at = 0; at <= sentence.length; at++) {
    const left = new PairFold(4, 47);
    left.push(sentence.slice(0, at));
    const right = new PairFold(4, 47);
    right.push(sentence.slice(at));
    left.merge(right);
    assert.equal(left.digest(), fold.digest());
  }
});

test("ground.tally.PairFold: bytes written elsewhere go on as the fold would", () => {
  const fold = PairFold.read(bytes(X1), 9);
  fold.push(["a"]);
  fold.cut();
  fold.push(["c", "a"]);
  assert.equal(fold.digest(), pairsOf(1, ["a", "b", "a", "b", "a", null, "c", "a"]).digest());
  // The digest Rust and Python give for the same steps.
  assert.equal(fold.digest(), "9c023077b07bda12e0a59c6a8238ecc9612235b938b0a39931fa669d9e81a00a");
});

test("ground.tally.PairFold: every refusal, the whole numbers at their extremes, and the fold left as it was", () => {
  const taken = new PairFold(1024, 2 ** 32 - 1);
  assert.deepEqual([taken.reach(), taken.budget(), new PairFold(1n, 0n).budget()], [1024, 2 ** 32 - 1, 0]);
  for (const reach of [0, 1025, 2 ** 32 - 1]) {
    assert.throws(() => new PairFold(reach, 1), { name: "OutsideDomain", operation: "the pair tally" });
  }
  const x1 = PairFold.read(bytes(X1), 9);
  for (const [value, name] of EXTREMES) {
    assert.throws(() => new PairFold(value, 1), { name }, String(value));
    assert.throws(() => new PairFold(1, value), { name }, String(value));
    assert.throws(() => PairFold.read(bytes(X1), value), { name }, String(value));
    assert.throws(() => checkPairs(["a"], value, x1), { name }, String(value));
    assert.throws(() => new HeavyFold(value), { name }, String(value));
  }
  assert.equal(checkPairs(["a", "b", "a", "b"], 0, x1), false);
  const fold = new PairFold(1, 3);
  fold.push(["a", "b"]);
  const before = fold.digest();
  assert.throws(() => fold.push(["c"]), { name: "BudgetSpent", budget: 3 });
  fold.push([]);
  const long = "x".repeat(65536);
  assert.throws(() => fold.push(["a", long]), { name: "OutsideDomain", operation: "the pair tally" });
  assert.throws(() => fold.merge(new PairFold(2, 3)), { name: "OutsideDomain" });
  assert.throws(() => fold.merge(pairsOf(1, ["c"])), { name: "BudgetSpent" });
  assert.throws(() => fold.push("ab"), { name: "OutsideDomain" });
  assert.throws(() => fold.push(["a", 1]), { name: "OutsideDomain" });
  assert.deepEqual([fold.digest(), fold.entries()], [before, 3]);
  const longest = new PairFold(1, 1);
  longest.push([long.slice(1)]);
  assert.equal(longest.count(long.slice(1)), 1);
  assert.throws(() => new PairFold(1, 0).push(["a"]), { name: "BudgetSpent", budget: 0 });
  assert.throws(() => PairFold.read(bytes(X1), 3), { name: "BudgetSpent", budget: 3 });
  // The cuts at their largest cross as a BigInt, and one more is refused.
  const most = PairFold.read(bytes(X5.replace("cuts 1\n0\n", `cuts 20\n${MOST}\n`)), 0);
  assert.equal(most.cuts(), MOST);
  assert.throws(() => most.cut(), { name: "Overflow", operation: "the pair tally" });
  assert.equal(most.cuts(), MOST);
  for (const bad of ["", "not fields", Y1, X1.slice(0, -1), X1 + "extra 1\nx\n", X1.replace("reach 1\n1\n", "reach 2\n01\n"),
    X1.replace("tokens 1\n4\n", "tokens 1\n5\n"), X1.replace("token 1\na\ntail", "token 1\nc\ntail")]) {
    assert.throws(() => PairFold.read(bytes(bad), 9), { name: "OutsideDomain" }, bad);
  }
});

test("ground.tally.checkPairs: the fold of the marks and no other", () => {
  const marks = ["a", "b", "a", "b"];
  assert.equal(checkPairs(marks, 1, PairFold.read(bytes(X1), 4)), true);
  assert.equal(checkPairs([], 5, new PairFold(5, 0)), true);
  assert.equal(checkPairs(["a", null, "b"], 2, pairsOf(2, ["a", null, "b"])), true);
  assert.equal(checkPairs(marks, 2, PairFold.read(bytes(X1), 9)), false);
  assert.equal(checkPairs(marks.slice(0, 3), 1, PairFold.read(bytes(X1), 9)), false);
  assert.equal(checkPairs(["a", "b", null, "a", "b"], 1, PairFold.read(bytes(X1), 9)), false);
  assert.throws(() => checkPairs("abab", 1, PairFold.read(bytes(X1), 9)), { name: "OutsideDomain" });
  assert.throws(() => checkPairs(["a", 1], 1, PairFold.read(bytes(X1), 9)), { name: "OutsideDomain" });
  for (const [from, to] of [["cuts 1\n0\n", "cuts 1\n1\n"], ["head 1\n1\ntoken 1\na\n", "head 1\n1\ntoken 1\nb\n"],
    ["second 1\nb\ncount 1\n2\n", "second 1\nb\ncount 1\n3\n"],
    ["pairs 1\n2\n", "pairs 1\n3\nfirst 1\na\nsecond 1\na\ncount 1\n1\n"],
    ["pairs 1\n2\nfirst 1\na\nsecond 1\nb\ncount 1\n2\n", "pairs 1\n1\n"]]) {
    let forged;
    try {
      forged = PairFold.read(bytes(X1.replace(from, to)), 9);
    } catch (e) {
      assert.equal(e.name, "OutsideDomain");
      continue;
    }
    assert.equal(checkPairs(marks, 1, forged), false, from);
  }
});

test("ground.tally.HeavyFold: the worked folds are the ones written", () => {
  const y1 = heavyOf(2, "abacabd");
  assert.deepEqual([y1.items(), y1.counters(), y1.seen(), y1.kept(), y1.slack()], [[["a", 1]], 2, 7, 1, 2]);
  assert.deepEqual([y1.floor("a"), y1.ceiling("a"), y1.floor("b"), y1.ceiling("b")], [1, 3, 0, 2]);
  assert.equal(text(y1.bytes()), Y1);
  assert.equal(y1.digest(), "58a90625ac683c1e79a4740f75ec6d17b42b5e97be9f40c48cc21b65a296ce4f");
  // Misra and Gries's bag {1,1,2,3,3} (page 146): one counter here is their k = 2.
  const y2 = heavyOf(1, ["1", "1", "2", "3", "3"]);
  assert.deepEqual([y2.items(), y2.seen(), y2.slack()], [[["3", 1]], 5, 2]);
  assert.deepEqual(heavyOf(1, ["3", "3", "1", "1", "2"]).items(), [["2", 1]]);
  assert.deepEqual(heavyOf(1, ["3", "3", "2", "1", "1"]).items(), [["1", 1]]);
  // A merge that is not the stream; both keep the bound.
  const left = heavyOf(2, "aab");
  const right = heavyOf(2, "cccd");
  assert.deepEqual([left.items(), right.items()], [[["a", 2], ["b", 1]], [["c", 3], ["d", 1]]]);
  left.merge(right);
  assert.deepEqual([left.items(), left.seen(), left.kept(), left.slack()], [[["c", 2], ["a", 1]], 7, 3, 1]);
  assert.equal(left.digest(), "0cac948dad6c755654301ff1fc5d2b936bed0d1fb5d35caec752c34afaed1f8a");
  const stream = heavyOf(2, "aabcccd");
  assert.deepEqual([stream.items(), stream.slack()], [[["c", 1]], 2]);
  assert.deepEqual([checkHeavy([..."aabcccd"], left), checkHeavy([..."aabcccd"], stream)], [true, true]);
  assert.deepEqual([heavyOf(1, "xxxxxxxxx").items(), heavyOf(1, "abcdef").items(), heavyOf(1, "abcdef").slack()],
    [[["x", 9]], [], 3]);
  const y6 = heavyOf(2, "abcabcabca");
  assert.deepEqual([y6.items(), y6.seen(), y6.slack(), y6.ceiling("a")], [[["a", 1]], 10, 3, 4]);
  // Three folds merged in two groupings hold different tokens: merging is not associative.
  const first = heavyOf(1, "a");
  first.merge(heavyOf(1, "b"));
  first.merge(heavyOf(1, "c"));
  const rest = heavyOf(1, "b");
  rest.merge(heavyOf(1, "c"));
  const second = heavyOf(1, "a");
  second.merge(rest);
  assert.deepEqual([first.items(), second.items()], [[["c", 1]], [["a", 1]]]);
  for (const fold of [first, second]) {
    assert.deepEqual([fold.seen(), fold.slack(), checkHeavy(["a", "b", "c"], fold)], [3, 1, true]);
  }
});

test("ground.tally.HeavyFold: the bound holds however the tokens are cut", () => {
  for (const k of [1, 2, 3]) {
    for (const tokens of every(["a", "b", "c"], 5)) {
      const whole = heavyOf(k, tokens);
      assert.equal(checkHeavy(tokens, whole), true);
      assert.equal((whole.seen() - whole.kept()) % (k + 1), 0);
      for (const name of ["a", "b", "c"]) {
        const truth = tokens.filter((t) => t === name).length;
        assert.ok(whole.floor(name) <= truth && truth <= whole.ceiling(name));
        assert.equal(whole.ceiling(name), whole.floor(name) + whole.slack());
      }
      const one = new HeavyFold(k);
      for (const token of tokens) one.push([token]);
      assert.equal(one.digest(), whole.digest());
      assert.equal(text(HeavyFold.read(whole.bytes()).bytes()), text(whole.bytes()));
      for (let at = 0; at <= tokens.length; at++) {
        const ab = heavyOf(k, tokens.slice(0, at));
        ab.merge(heavyOf(k, tokens.slice(at)));
        const ba = heavyOf(k, tokens.slice(at));
        ba.merge(heavyOf(k, tokens.slice(0, at)));
        assert.equal(ab.digest(), ba.digest());
        assert.equal(checkHeavy(tokens, ab), true, `${tokens} cut at ${at} with ${k}`);
      }
      const empty = new HeavyFold(k);
      empty.merge(whole);
      assert.equal(empty.digest(), whole.digest());
    }
  }
});

test("ground.tally.HeavyFold and checkHeavy: every refusal, the extremes, and a forged fold", () => {
  assert.equal(new HeavyFold(1048576).counters(), 1048576);
  for (const counters of [0, 1048577, 2 ** 32 - 1]) {
    assert.throws(() => new HeavyFold(counters), { name: "OutsideDomain", operation: "the heavy tally" });
  }
  const empty = new HeavyFold(3);
  assert.equal(text(empty.bytes()), "record 11\ntally-heavy\ncounters 1\n3\nseen 1\n0\nheld 1\n0\n");
  assert.equal(empty.digest(), "36a50ab697f5453360c1fd5ce9b425ad2bf31908a2df6bbe85a0f363b95e6ec6");
  const most = HeavyFold.read(bytes(`record 11\ntally-heavy\ncounters 1\n3\nseen 20\n${MOST}\nheld 1\n0\n`));
  const before = most.digest();
  assert.throws(() => most.push(["a"]), { name: "Overflow", operation: "the heavy tally" });
  assert.throws(() => most.merge(heavyOf(3, "a")), { name: "Overflow" });
  assert.deepEqual([most.digest(), most.seen(), most.slack()], [before, MOST, MOST / 4n]);
  const fold = heavyOf(2, "a");
  fold.push(["y".repeat(65535)]);
  const kept = fold.digest();
  assert.throws(() => fold.push(["b", "x".repeat(65536)]), { name: "OutsideDomain" });
  assert.throws(() => fold.merge(heavyOf(3, "a")), { name: "OutsideDomain" });
  assert.throws(() => fold.push("ab"), { name: "OutsideDomain" });
  assert.equal(fold.digest(), kept);
  for (const bad of ["", "not fields", X1, Y1.slice(0, -1), Y1 + "extra 1\nx\n", Y1.replace("counters 1\n2\n", "counters 1\n0\n"),
    Y1.replace("held 1\n1\n", "held 1\n2\n"), Y1.replace("count 1\n1\n", "count 1\n0\n"),
    Y1.replace("count 1\n1\n", "count 1\n8\n"), Y1.replace("seen 1\n7\n", "seen 2\n07\n")]) {
    assert.throws(() => HeavyFold.read(bytes(bad)), { name: "OutsideDomain" }, bad);
  }
  const tokens = [..."abacabd"];
  assert.equal(checkHeavy(tokens, HeavyFold.read(bytes(Y1))), true);
  assert.equal(checkHeavy([], new HeavyFold(1)), true);
  assert.equal(checkHeavy(tokens.slice(0, 6), HeavyFold.read(bytes(Y1))), false);
  assert.throws(() => checkHeavy("abacabd", HeavyFold.read(bytes(Y1))), { name: "OutsideDomain" });
  for (const [from, to] of [["count 1\n1\n", "count 1\n4\n"], ["seen 1\n7\n", "seen 1\n8\n"],
    ["token 1\na\n", "token 1\ne\n"], ["counters 1\n2\n", "counters 1\n6\n"], ["token 1\na\n", "token 1\nc\n"]]) {
    assert.equal(checkHeavy(tokens, HeavyFold.read(bytes(Y1.replace(from, to)))), false, from);
  }
});
