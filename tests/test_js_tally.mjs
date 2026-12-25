// ground.tally on the npm package: the pair fold, the heavy fold and the association ratio give what Rust and
// Python give, byte for byte.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Association, PairFold, HeavyFold, checkAssociation, checkEnclosure, checkPairs, checkHeavy, order } = ground.tally;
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

// The association ratio.

const SENTENCE = "Library workers were prohibited from saving books from this heap of ruins".split(" ");
const V1 = "record 17\ntally-association\nreach 1\n4\npair 1\n2\nfirst 1\n1\nsecond 1\n2\ntokens 2\n12\n";
const V1_DIGEST = "1caedc450f96e8242a8f4535afb04538a31f272d8f901e88ae2ec6ddb7c7955e";
const OP = "the association";
const SCALE = 2n ** 48n;

// An exact text, p or p/q, in units of 2^-48.
function units(end) {
  const [p, q = "1"] = end.split("/");
  assert.equal(SCALE % BigInt(q), 0n, end);
  return BigInt(p) * (SCALE / BigInt(q));
}
const unitEnds = (ends) => ends.map(units);
const five = (v) => [v.pair(), v.first(), v.second(), v.tokens(), v.reach()];

function foldOf(reach, marks) {
  const fold = new PairFold(reach, 2 ** 20);
  let run = [];
  for (const mark of marks) {
    if (mark === null) {
      fold.push(run);
      fold.cut();
      run = [];
    } else {
      run.push(mark);
    }
  }
  fold.push(run);
  return fold;
}

// The five numbers of two words in the marks, counted position by position; null where either does not occur.
function plainCounts(marks, first, second, reach) {
  const tokens = marks.filter((m) => m !== null);
  if (!tokens.includes(first) || !tokens.includes(second)) return null;
  let pair = 0;
  marks.forEach((mark, start) => {
    if (mark !== first) return;
    for (let end = start + 1; end < marks.length && end - start <= reach; end++) {
      if (marks[end] === null) break;
      pair += marks[end] === second ? 1 : 0;
    }
  });
  const count = (w) => tokens.filter((t) => t === w).length;
  return [pair, count(first), count(second), tokens.length, reach];
}

test("ground.tally.Association: the sentence of page 24, its bytes, its digest and its ends", () => {
  const at4 = Association.of(foldOf(4, SENTENCE), "prohibited", "from");
  assert.deepEqual(five(at4), [2, 1, 2, 12, 4]);
  assert.equal(Association.of(foldOf(3, SENTENCE), "prohibited", "from").pair(), 1);
  assert.equal(at4.ratio(), "12");
  assert.deepEqual([at4.exceeds(3), at4.exceeds(4)], [true, false]);
  assert.deepEqual(unitEnds(at4.information()), [1009077236399061n, 1009077236399065n]);
  assert.deepEqual(unitEnds(at4.adjusted()), [446127282977749n, 446127282977753n]);
  assert.ok(Object.isFrozen(at4.information()));
  assert.equal(text(at4.bytes()), V1);
  assert.equal(at4.digest(), V1_DIGEST);
  assert.equal(Association.read(bytes(V1)).digest(), V1_DIGEST);
  assert.equal(new Association(2, 1, 2, 12, 4).digest(), V1_DIGEST);
  assert.equal(checkAssociation(SENTENCE, "prohibited", "from", at4), true);
  assert.equal(checkAssociation(SENTENCE, "prohibited", "from", new Association(1, 1, 2, 12, 4)), false);
  assert.equal(order(at4, at4), 0);
  assert.equal(checkEnclosure(at4, false, ...at4.information()), true);
  assert.equal(checkEnclosure(at4, true, ...at4.information()), false);
  assert.equal(checkEnclosure(at4, false, 3, 4), true);
});

test("ground.tally.Association: the tables of pages 24 to 27 and the extremes, as Rust and Python give them", () => {
  const set = [[64601, 2713, 2014607218940403n, 2014607218940419n], [20693, 463, 1758917807693099n, 1758917807693115n],
    [47956, 301, 1242744148951105n, 1242744148951121n], [258170, 162, 307597636773270n, 307597636773286n],
    [739932, 795, 525991177703575n, 525991177703591n], [82319, 16, -168327571934397n, -168327571934385n]];
  for (const [second, pair, lo, hi] of set) {
    const v = new Association(pair, 13046, second, 44344077, 1);
    assert.deepEqual(unitEnds(v.information()), [lo, hi]);
    assert.equal(checkEnclosure(v, false, ...v.information()), true);
  }
  const off = new Association(463, 13046, 20693, 44344077, 1);
  assert.deepEqual([off.bytes().length, off.digest(), off.ratio()],
    [96, "a791ad94e0c1e36cf45b5a7bd614bdbff9c69c413b4676d15a1827445afe7893", "20531307651/269960878"]);
  assert.deepEqual([off.exceeds(6), off.exceeds(7)], [true, false]);
  const v4 = new Association(7, 84, 481, 4112943, 1);
  assert.deepEqual([v4.ratio(), ...unitEnds(v4.information())], ["1370981/1924", 2667505720907643n, 2667505720907651n]);
  const w = new Association(29, 660, 195, 4112943, 1);
  assert.deepEqual([w.ratio(), ...unitEnds(w.information())], ["39758449/42900", 2774236543007371n, 2774236543007387n]);
  assert.deepEqual(unitEnds(new Association(6, 621, 73785, 15000000, 1).information()),
    [274137563607526n, 274137563607538n]);
  assert.deepEqual(unitEnds(new Association(6, 621, 73785, 15000000, 4).adjusted()),
    [-288812389813786n, -288812389813774n]);
  for (const [v, e] of [[new Association(1, 2, 2, 8, 1), "1"], [new Association(1, 2, 4, 8, 1), "0"],
    [new Association(1, 4, 4, 8, 1), "-1"], [new Association(MOST, MOST, MOST, MOST, 1), "0"]]) {
    assert.deepEqual(v.information(), [e, e]);
  }
  assert.deepEqual(unitEnds(new Association(1, 1, 1, MOST, 1).information()), [18014398509481982n, 18014398509481986n]);
  assert.deepEqual(unitEnds(new Association(1, MOST, MOST, MOST, 1).information()),
    [-18014398509481986n, -18014398509481982n]);
  assert.deepEqual(unitEnds(new Association(1, MOST, MOST, MOST, 1024).adjusted()),
    [-20829148276588546n, -20829148276588542n]);
  const huge = new Association(MOST, 2n ** 63n, 2n ** 63n, MOST, 1024);
  assert.throws(() => huge.ratio(), { name: "Overflow", operation: OP });
  assert.deepEqual(unitEnds(huge.adjusted()), [-2251799813685252n, -2251799813685244n]);
  assert.deepEqual([huge.exceeds(1), huge.exceeds(2), order(huge, huge)], [true, false, 0]);
  assert.deepEqual([huge.pair(), huge.first(), huge.tokens()], [MOST, 2n ** 63n, MOST]);
  const longest = new Association(MOST, MOST, MOST, MOST, 1024);
  assert.deepEqual([longest.bytes().length, longest.digest()],
    [162, "5fc5568295cfea3ab41bdea97c54b5a06a89513043f7034577cd73384566bac3"]);
  const left = new Association(2n ** 50n - 1n, 2n ** 50n, 2n ** 50n, 2n ** 62n, 1);
  const right = new Association(2n ** 50n - 2n, 2n ** 50n, 2n ** 50n, 2n ** 62n, 1);
  assert.deepEqual(unitEnds(left.information()), [3377699720527870n, 3377699720527874n]);
  assert.deepEqual(left.information(), right.information());
  assert.deepEqual([order(left, right), order(right, left)], [1, -1]);
  const spare = new Association(1, 1, 1, 12146769, 1);
  assert.deepEqual(unitEnds(spare.information()), [6624251601652713n, 6624251601652717n]);
  assert.deepEqual([spare.bytes().length, spare.digest()],
    [86, "a78f1b8b9d52e1469c3b2fbd700a6bdc3df375478679c8840ea384d6eb518b06"]);
  const lone = Association.of(foldOf(1, ["x"]), "x", "x");
  assert.deepEqual([...five(lone), lone.bytes().length, lone.ratio()], [0, 1, 1, 1, 1, 79, "0"]);
  assert.throws(() => lone.information(), { name: "OutsideDomain", operation: OP });
  assert.throws(() => lone.adjusted(), { name: "OutsideDomain", operation: OP });
  assert.equal(order(lone, new Association(0, 5, 5, 9, 3)), 0);
  assert.throws(() => Association.of(new PairFold(1, 10), "x", "x"), { name: "OutsideDomain", operation: OP });
  assert.equal(checkAssociation([], "x", "x", new Association(1, 1, 1, 1, 1)), false);
});

test("ground.tally.Association: the likelihood is the log-likelihood ratio of the same counts, unchanged", () => {
  for (const [c, x, y, n] of [[110, 2552, 221, 31777], [29, 42, 152, 31777], [10, 10, 13, 31777]]) {
    assert.ok(new Association(c, x, y, n, 1).likelihood().equals(ground.lex.pairLikelihood(c, x, y, n)));
  }
  assert.throws(() => new Association(1, 1, 1, 2, 2).likelihood(), { name: "OutsideDomain", operation: OP });
  assert.throws(() => new Association(1, 2, 2, 2, 1).likelihood(), (e) => e.name === "OutsideDomain" && e.operation !== OP);
});

test("ground.tally.Association: every refusal in its order, and the whole numbers at their extremes", () => {
  const reason = (...numbers) => {
    try {
      new Association(...numbers);
    } catch (e) {
      assert.deepEqual([e.name, e.operation], ["OutsideDomain", OP]);
      return e.reason;
    }
    assert.fail(String(numbers));
  };
  assert.equal(reason(1, 1, 1, 1, 0), "a reach of 0; it is 1 to 1024");
  assert.equal(reason(1, 1, 1, 1, 1025), "a reach of 1025; it is 1 to 1024");
  assert.equal(reason(9, 0, 0, 0, 0), "a reach of 0; it is 1 to 1024");
  for (const numbers of [[0, 0, 1, 1, 1], [0, 1, 0, 1, 1], [0, 0, 0, 0, 1]]) {
    assert.match(reason(...numbers), /a word never occurs/);
  }
  assert.match(reason(0, 2, 1, 1, 1), /more often than there are tokens/);
  assert.match(reason(2, 1, 2, 12, 1), /more often than a reach of 1 allows/);
  assert.deepEqual(five(new Association(2, 1, 1, 12, 4)), [2, 1, 1, 12, 4]);
  // Each value in place of pair, first, second, tokens and reach of (1, 2, 2, 4, 1); null where it is taken.
  const O = "OutsideDomain", F = "Overflow";
  const rows = [[-1, [O, O, O, O, O]], [0, [null, O, O, O, O]], [2 ** 32, [O, O, O, null, F]], [2n ** 64n, [F, F, F, F, F]],
    [-(2n ** 127n), [O, O, O, O, O]], [2n ** 127n - 1n, [F, F, F, F, F]], [1.5, [O, O, O, O, O]], ["1", [O, O, O, O, O]],
    [true, [O, O, O, O, O]], [1.0, [null, null, null, O, null]]];
  for (const [value, names] of rows) {
    names.forEach((name, place) => {
      const numbers = [1, 2, 2, 4, 1];
      numbers[place] = value;
      if (name === null) {
        assert.deepEqual(five(new Association(...numbers)).map(Number), numbers.map(Number), String([value, place]));
      } else {
        assert.throws(() => new Association(...numbers), { name }, String([value, place]));
      }
    });
  }
  const even = new Association(1, 2, 2, 4, 1);
  assert.deepEqual([even.exceeds(-1), even.exceeds(0), even.exceeds(1.0)], [true, false, false]);
  for (const [value, name] of [[2 ** 32, F], [2n ** 64n, F], [-(2n ** 127n), F], [2n ** 127n - 1n, F], [1.5, O], ["1", O]]) {
    assert.throws(() => even.exceeds(value), { name }, String(value));
  }
  const text1 = V1;
  for (const bad of ["", "not fields", text1.replace("tally-association", "tally-associatioN"),
    text1.replace("reach 1\n4\n", ""), text1 + "extra 1\n1\n", text1.replace("pair 1\n2\n", "pair 2\n02\n"),
    text1.replace("reach 1\n4\n", "reach 1\n0\n"), text1.replace("first 1\n1\n", "first 1\n0\n")]) {
    assert.throws(() => Association.read(bytes(bad)), { name: "OutsideDomain" }, bad);
  }
  assert.throws(() => checkEnclosure(even, false, 0.5, 1), { name: "InexactRefused" });
});

test("ground.tally.Association: every short sequence of marks, counted again", () => {
  let taken = 0, refused = 0, zero = 0;
  const values = new Set();
  for (const marks of every(["a", "b", null], 7)) {
    for (let reach = 1; reach <= 4; reach++) {
      const fold = foldOf(reach, marks);
      for (const [first, second] of [["a", "a"], ["a", "b"], ["b", "a"], ["b", "b"]]) {
        const plain = plainCounts(marks, first, second, reach);
        if (plain === null) {
          assert.throws(() => Association.of(fold, first, second), { name: "OutsideDomain" });
          refused++;
          continue;
        }
        const v = Association.of(fold, first, second);
        assert.deepEqual(five(v), plain);
        assert.equal(checkAssociation(marks, first, second, v), true);
        v.free();
        taken++;
        zero += plain[0] === 0 ? 1 : 0;
        values.add(plain.join(" "));
      }
      fold.free();
    }
  }
  assert.deepEqual([taken + refused, taken, refused, zero, values.size], [52480, 46424, 6056, 20392, 633]);
});

test("ground.tally.Association: forged counts and forged ends", () => {
  const v = Association.of(foldOf(4, SENTENCE), "prohibited", "from");
  const fields = ["pair", "first", "second", "tokens", "reach"];
  let denied = 0;
  fields.forEach((name, place) => {
    for (const step of [-1, 1]) {
      const numbers = five(v);
      numbers[place] += step;
      const forged = V1.replace(`${name} ${String(five(v)[place]).length}\n${five(v)[place]}\n`,
        `${name} ${String(numbers[place]).length}\n${numbers[place]}\n`);
      let read;
      try {
        read = Association.read(bytes(forged));
      } catch (e) {
        assert.equal(e.name, "OutsideDomain");
        continue;
      }
      const holds = checkAssociation(SENTENCE, "prohibited", "from", read);
      // Reach 5 is no forgery: the second "from" is four places on, so the counts are the same there.
      assert.equal(holds, numbers.join(" ") === "2 1 2 12 5", forged);
      denied += holds ? 0 : 1;
    }
  });
  assert.equal(denied, 8);
  const [lo, hi] = v.information().map(units);
  const end = (u) => `${u}/${SCALE}`;
  for (const [a, b] of [[lo + 32n, hi + 32n], [lo - 32n, hi - 32n], [hi, lo]]) {
    assert.equal(checkEnclosure(v, false, end(a), end(b)), false);
  }
  assert.equal(checkEnclosure(v, false, `${2n * lo - 1n}/${2n * SCALE}`, end(hi)), false);
  assert.equal(checkEnclosure(v, true, ...v.information()), false);
  assert.equal(checkEnclosure(v, false, 2n ** 100n, 2n ** 101n), false);
  assert.equal(checkEnclosure(new Association(0, 1, 2, 12, 4), false, -(2n ** 100n), 2n ** 100n), false);
  assert.equal(checkEnclosure(v, false, -(2n ** 100n), 2n ** 100n), true);
  assert.equal(checkEnclosure(v, false, end(lo - 1n), end(hi + 1n)), true);
});

test("ground.tally.checkAssociation: long runs at the longest reach, cut and uncut, counted again", () => {
  // 3,000 marks of two words in a fixed pattern, cut every 700 places or never, at reaches 1, 7 and 1024.
  for (const cutEvery of [0, 700]) {
    const marks = Array.from({ length: 3000 }, (_, i) => (cutEvery && i % cutEvery === cutEvery - 1 ? null
      : (i * 7) % 5 < 2 ? "a" : "b"));
    for (const reach of [1, 7, 1024]) {
      const fold = foldOf(reach, marks);
      for (const [first, second] of [["a", "b"], ["b", "a"], ["a", "a"]]) {
        const v = Association.of(fold, first, second);
        assert.deepEqual(five(v).map(Number), plainCounts(marks, first, second, reach).map(Number));
        assert.equal(checkAssociation(marks, first, second, v), true);
        const [pair, x, y, n] = five(v).map(Number);
        for (const forged of [[pair - 1, x, y, n, reach], [pair + 1, x, y, n, reach]]) {
          if (forged[0] < 0 || forged[0] > reach * Math.min(x, y)) continue;
          assert.equal(checkAssociation(marks, first, second, new Association(...forged)), false, String(forged));
        }
      }
      fold.free();
    }
  }
});

test("ground.tally.Association.exceeds: the bits at both ends of a 32-bit signed number and just past them", () => {
  const one = new Association(1, 1, 1, 1, 1);
  const lone = new Association(0, 1, 1, 1, 1);
  for (const [bits, a, b] of [[-(2 ** 31), true, false], [-(2n ** 31n), true, false], [2 ** 31 - 1, false, false],
    [2n ** 31n - 1n, false, false], [-129, true, false], [-128, true, false], [127, false, false], [-1, true, false]]) {
    assert.deepEqual([one.exceeds(bits), lone.exceeds(bits)], [a, b], String(bits));
  }
  for (const bits of [2 ** 31, -(2 ** 31) - 1, 2n ** 31n, -(2n ** 31n) - 1n]) {
    assert.throws(() => one.exceeds(bits), { name: "Overflow", operation: OP }, String(bits));
  }
  const most = new Association(MOST, MOST, MOST, MOST, 1);
  assert.deepEqual([most.exceeds(-1), most.exceeds(0), most.exceeds(-(2 ** 31)), most.exceeds(2 ** 31 - 1)],
    [true, false, true, false]);
});
