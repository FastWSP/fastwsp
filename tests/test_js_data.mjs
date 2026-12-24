// make.data's naive Bayes prefix from Node, against the packed npm package: the fewest words that prove the leading
// class past given odds, or that none do, its text and digest the ones Rust and Python give, its checker, and each
// refusal by its name.
import assert from "node:assert/strict";
import { test } from "node:test";
import { make } from "@fastwsp/fastwsp";

const { BayesPrefix, NaiveBayesFold, bayesPrefix, verifyBayesPrefix } = make.data;
const TOP = 2n ** 127n - 1n;
const refused = (name) => (e) => e instanceof Error && e.name === name;

function fold(terms, classes, documents) {
  const f = new NaiveBayesFold(terms, classes);
  for (const [d, c] of documents) f.add(d, c);
  return f;
}

const FOLDS = {
  E: () => fold(4, 2, [[[0, 0, 0, 1], 0], [[2, 2, 2, 3], 1]]),
  N: () => fold(3, 2, [[[0, 0, 1], 0], [[2, 2, 1], 1]]),
  Q: () => fold(2, 2, [...Array(7).fill([[], 0]), [[], 1]]),
  T: () => fold(3, 3, [[[0, 0, 1], 0], [[1, 1, 2], 1], [[2, 2, 0], 2]]),
};

// [fold, document, odds, places, bar, [words, known, leader, runnerUp, leaderScore, runnerUpScore], size, digest]
const EXAMPLES = [
  ["E", [0, 0, 0, 0], 8, 16, "196608", [2, 2, 0, 1, "-196608", "-458752"], 131,
    "8e656b67a401f2394106c874eb21ff29ed8460051254df493442bc79bcddf2ed"],
  ["E", [0, 0, 0, 0], 16, 16, "262144", [3, 3, 0, 1, "-262144", "-655360"], 0,
    "cb8abf20e4497156e4fa465fc6626bcc715f6476da66e1eaa6d39fdd1a8c9a7d"],
  ["E", [0, 2, 0, 2], 1, 16, "0", [1, 1, 0, 1, "-131072", "-262144"], 126,
    "0af57e4feba9bfca8eb97131d71b53aeb5944c1e778a5d839457d84f2aff26e5"],
  ["E", [0, 9, 0, 0], 8, 16, "196608", [3, 2, 0, 1, "-196608", "-458752"], 0,
    "7cdc3c426c6a32b2304cd60e29f95b339e104af3e92a7e554f0eac481d308a9c"],
  ["E", [], 1, 16, "0", [undefined, 0, 0, 1, "-65536", "-65536"], 0,
    "5afd31039b569f29f55d7f298899bde5bb1b73a2cfdbc0bc7c79aeab20e01f93"],
  ["E", [0], 1, 16, "0", [1, 1, 0, 1, "-131072", "-262144"], 126,
    "cd64dee961da8c537c21a53c1b70c8a3d1309db5cf5acf228813f5fb4ccb22f0"],
  ["E", [0], 1, 0, "0", [undefined, 1, 0, 1, "-2", "-4"], 118,
    "f0bff613b9b905912e1b1df74461a593d98f7fcfc7e3a71737b71141af44e93d"],
  ["E", [0, 0, 0], 1, 0, "0", [undefined, 3, 0, 1, "-4", "-10"], 119,
    "a049b8856a08630f125a55824f5096801125343893df0e809e018e8508f624ab"],
  ["N", [0, 0, 0, 0], 19, 16, "278394", [3, 3, 0, 1, "-262144", "-573763"], 132,
    "82ea3313339213f59d009792f70ab7667d5a9db5ed68b0f1a1496f6b2ceab566"],
  ["N", [0, 0, 0, 0], 19, 48, "1195685297915090", [3, 3, 0, 1, "-1125899906842624", "-2464281755775877"], 0,
    "899026d117861965ebd0c71eb255fa0943fb47a441aeae45c77c5026dd7a211b"],
  ["N", [1, 1, 1, 1], 1, 16, "0", [undefined, 4, 0, 1, "-481028", "-481028"], 129,
    "5a60f1593f7e2d91acf7d653a1588cc31b7bdd5151e46eeb061c2830aad9284a"],
  ["N", [2, 0, 2, 2, 2], "3/2", 16, "38338", [1, 1, 1, 0, "-131072", "-234945"], 0,
    "97d2c7e576b542548fef2e4c29ff1b843d4de54576ecd8e86a462b472f4fc839"],
  ["Q", [], 4, 16, "131072", [0, 0, 0, 1, "-12626", "-196608"], 130,
    "ae8fa6f9653549a53b59e2bebf1ed8748f5b3891431f799d4dcf99fa8dfa09fe"],
  ["Q", [1, 1], 4, 16, "131072", [0, 0, 0, 1, "-12626", "-196608"], 130,
    "155fdbea3689c7e22fedcbd1713724bdeb38e61f0c841ccfa90429bfb03e62fa"],
  ["Q", [], 7, 16, "183984", [undefined, 0, 0, 1, "-12626", "-196608"], 133,
    "aca7b83a44809ad175e7c2415a131f4d456a22c7ad2fae4598b44dd8820f5a19"],
  ["Q", [0, 1], 8, 16, "196608", [undefined, 2, 0, 1, "-143698", "-327680"], 134,
    "b21fe7253e7782b436e089eb596ba607c31412463555fcda4aee2a50db0bb53d"],
  ["T", [0, 0, 0, 0, 0], 3, 16, "103874", [3, 3, 0, 2, "-300481", "-415492"], 0,
    "1dd68e15467e9f775bf3173b1d6f40a36acc7eb65acc7acda88a399d38f31196"],
  ["T", [0, 1, 2, 0, 1, 2], 1, 16, "0", [1, 1, 0, 2, "-169409", "-207746"], 126,
    "0d06cf46948ef8fa194625ebf603e584ca3ba8351f5f833da784e081eae88a6a"],
  ["N", [0, 0, 0, 0, 0], TOP, 48, "35747322042253313", [undefined, 5, 0, 1, "-1688849860263936", "-3919486275152691"],
    203, "f58b5fe57ba57e9c7bf89c8468b3fe54b7b99b9e99074e633dfeff2019bb54ca"],
  ["N", [0, 0, 0, 0, 0], `${TOP}/${TOP - 1n}`, 48, "2", [1, 1, 0, 1, "-562949953421312", "-1009077236399063"], 223,
    "6ac48e2cb46340397e52f3757293e6bb2f94aa583df45689133096546bec23a6"],
  ["E", [0, 0, 0, 0], 9, 16, "207746", [2, 2, 0, 1, "-196608", "-458752"], 131,
    "a539e3665cbda236e707099b08319ee1fdc3c71fe1903b9d319e93e40a435f6d"],
  ["E", [0, 0, 0, 0], `${9n * 2n ** 100n + 1n}/${2n ** 100n}`, 16, "207746", [2, 2, 0, 1, "-196608", "-458752"], 194,
    "1e07e995231de999f9820c2db24c5fe0387fbc5ecabfefa47a0b1c93c1ac9ba7"],
];

const row = (p) => [p.words, p.known, p.leader, p.runnerUp, p.leaderScore, p.runnerUpScore];
const again = (p, changed = {}) => {
  const f = { odds: p.odds, fracBits: p.fracBits, bar: p.bar, total: p.total, words: p.words, known: p.known,
    leader: p.leader, runnerUp: p.runnerUp, leaderScore: p.leaderScore, runnerUpScore: p.runnerUpScore, ...changed };
  return new BayesPrefix(f.odds, f.fracBits, f.bar, f.total, f.words, f.known, f.leader, f.runnerUp, f.leaderScore,
    f.runnerUpScore);
};

test("make.data.bayesPrefix: every worked example, in the one text and digest", () => {
  for (const [name, document, odds, places, bar, want, size, digest] of EXAMPLES) {
    const f = FOLDS[name]();
    const p = bayesPrefix(f, document, odds, places);
    assert.ok(p instanceof BayesPrefix);
    assert.deepEqual(row(p), want, `${name} ${document} ${odds} ${places}`);
    assert.deepEqual([p.bar, p.total, p.fracBits], [bar, document.length, places]);
    if (size) assert.equal(p.bytes().length, size);
    assert.equal(p.digest(), digest);
    assert.deepEqual(verifyBayesPrefix(f, document, p), []);
    assert.equal(again(p).digest(), digest);
  }
  const p = bayesPrefix(FOLDS.E(), [0, 0, 0, 0], 8, 16);
  assert.equal(p.text(), "bayes-prefix\nodds 8\nplaces 16\nbar 196608\ntotal 4\nwords 2\nknown 2\nleader 0\n" +
    "runner-up 1\nleader-score -196608\nrunner-up-score -458752\n");
  assert.deepEqual([p.odds, p.at, p.width, p.provedLead], ["8", 2, "6", "262138"]);
  assert.equal(bayesPrefix(FOLDS.N(), [2, 0, 2, 2, 2], "3/2", 16).odds, "3/2");
  assert.equal(bayesPrefix(FOLDS.E(), [0, 0, 0, 0], 8n, 16).digest(), p.digest());
});

test("make.data.bayesPrefix: every count at the largest, and a token far outside the vocabulary", () => {
  const doubled = [fold(2, 2, [[[0], 0], [[1], 1]])];
  for (let i = 1; i < 64; i++) {
    const g = fold(2, 2, []);
    g.merge(doubled[i - 1]);
    g.merge(doubled[i - 1]);
    doubled.push(g);
  }
  const m = fold(2, 2, []);
  for (const g of doubled) m.merge(g);
  const p = bayesPrefix(m, [0, 0], 2, 48);
  assert.deepEqual(row(p), [1, 1, 0, 1, "-281474976710657", "-18295873486192641"]);
  assert.equal(p.digest(), "f90c20f3e2c7330ebd036bd00bd430abb2cd2c0bcf5f6bf60d98fd2a40745769");
  assert.equal(bayesPrefix(m, [0], 2, 48).digest(), "52c18eeddaaa6defc1e1da662330a6bebec3df0ddb5af5db2d4baab845294a62");
  const far = bayesPrefix(FOLDS.E(), [2 ** 32 - 1, 0, 0], 8, 16);
  assert.deepEqual([far.words, far.known, far.total], [3, 2, 3]);
});

test("make.data.verifyBayesPrefix: every field changed is refused unless it is the answer too", () => {
  for (const [name, document, odds, places] of EXAMPLES.slice(0, 18)) {
    const f = FOLDS[name]();
    const p = bayesPrefix(f, document, odds, places);
    const changes = [
      { odds: `${BigInt(p.odds.split("/")[0]) * 2n}${p.odds.includes("/") ? "/" + p.odds.split("/")[1] : ""}` },
      { fracBits: p.fracBits + 1 }, { bar: `${BigInt(p.bar) + 1n}` }, { total: p.total + 1 },
      { words: p.words === undefined ? p.total : undefined }, { known: p.known + 1 },
      { leader: p.runnerUp, runnerUp: p.leader }, { leaderScore: `${BigInt(p.leaderScore) + 1n}` },
      { runnerUpScore: `${BigInt(p.runnerUpScore) - 1n}` },
    ];
    for (const changed of changes) {
      let v;
      try {
        v = again(p, changed);
      } catch (e) {
        assert.ok(refused("OutsideDomain")(e));
        continue;
      }
      const truth = bayesPrefix(f, document, v.odds, v.fracBits);
      assert.equal(verifyBayesPrefix(f, document, v).length === 0, truth.digest() === v.digest(),
        `${name} ${JSON.stringify(changed)}`);
    }
  }
});

test("make.data.bayesPrefix: each refusal by its name, in its order", () => {
  const e = FOLDS.E();
  assert.throws(() => bayesPrefix(e, [0], 0, 49), refused("OutsideDomain"));
  for (const odds of [0, "1/2", -3, -TOP - 1n, `1/${TOP}`]) {
    assert.throws(() => bayesPrefix(e, [0], odds, 16), refused("OutsideDomain"));
  }
  assert.throws(() => bayesPrefix(e, [0], 2.5, 16), refused("InexactRefused"));
  assert.throws(() => bayesPrefix(new NaiveBayesFold(3, 1), [0], 2, 16), /one class/);
  assert.throws(() => bayesPrefix(new NaiveBayesFold(1, 65537), [], 2, 16), /at most 65536/);
  assert.throws(() => bayesPrefix(e, new Array(2 ** 23 + 1).fill(9), 2, 16), /at most 16777216/);
  assert.throws(() => bayesPrefix(new NaiveBayesFold(3, 2), [0], 2, 16), /no documents/);
  assert.throws(() => bayesPrefix(fold(3, 3, [[[0], 0]]), [0], 2, 16), /class 1 has no documents/);
  const p = bayesPrefix(e, [0, 0], 2, 16);
  for (const bad of [new NaiveBayesFold(3, 1), new NaiveBayesFold(3, 2), fold(3, 3, [[[0], 0]])]) {
    assert.throws(() => verifyBayesPrefix(bad, [0, 0], p), refused("OutsideDomain"));
  }
  const top = new BayesPrefix(1, 48, `${2n ** 100n}`, 2 ** 24, null, 2 ** 24, 0, 1, `${2n ** 100n}`, `${-(2n ** 100n)}`);
  assert.equal(top.words, undefined);
  assert.equal(top.provedLead, `${2n ** 101n - 2n * (1n + 2n ** 24n)}`);
});

test("make.data.BayesPrefix: what is not a count or a score is refused by its reader", () => {
  const p = bayesPrefix(FOLDS.E(), [0, 0, 0, 0], 8, 16);
  for (const key of ["fracBits", "total", "known", "leader", "runnerUp"]) {
    for (const [bad, name] of [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"]]) {
      assert.throws(() => again(p, { [key]: bad }), refused(name), `${key} ${bad}`);
    }
  }
  for (const key of ["bar", "leaderScore", "runnerUpScore"]) {
    for (const [bad, name] of [["12a", "OutsideDomain"], ["", "OutsideDomain"], [`${2n ** 128n}`, "Overflow"],
      [`${2n ** 100n + 1n}`, "OutsideDomain"], [1.5, "OutsideDomain"]]) {
      assert.throws(() => again(p, { [key]: bad }), refused(name), `${key} ${bad}`);
    }
  }
  assert.throws(() => again(p, { odds: 8.5 }), refused("InexactRefused"));
  assert.throws(() => again(p, { words: 5 }), refused("OutsideDomain"));
  assert.throws(() => again(p, { leader: 1 }), refused("OutsideDomain"));
});

test("make.data.bayesPrefix: refusals in their order, counts past their width, and reasons in figures", () => {
  const e = FOLDS.E();
  // Too many places before the odds, the odds before the fold.
  assert.throws(() => bayesPrefix(e, [0], 0, 49), /binary places/);
  assert.throws(() => bayesPrefix(new NaiveBayesFold(3, 1), [0], 0, 16), /odds of 0/);
  assert.throws(() => bayesPrefix(new NaiveBayesFold(3, 2), [0], 0, 16), /odds of 0/);
  // The caps name their classes in the plural.
  assert.throws(() => bayesPrefix(new NaiveBayesFold(1, 65537), [], 2, 16), /65537 classes; at most 65536/);
  const many = new NaiveBayesFold(1, 65536);
  for (let c = 0; c < 65536; c++) many.add([], c);
  assert.equal(bayesPrefix(many, new Array(256).fill(7), 2, 16).total, 256);
  assert.throws(() => bayesPrefix(many, new Array(257).fill(7), 2, 16), /257 words times 65536 classes/);
  // A count or an index past its width, as the reader of a whole number refuses it.
  const p = bayesPrefix(e, [0, 0, 0, 0], 8, 16);
  for (const key of ["fracBits", "total", "words", "known", "leader", "runnerUp"]) {
    assert.throws(() => again(p, { [key]: 2n ** 64n }), refused("Overflow"), key);
  }
  assert.throws(() => bayesPrefix(e, [0, 2n ** 64n], 8, 16), refused("Overflow"));
  assert.throws(() => bayesPrefix(e, [0], 8, 2n ** 64n), refused("Overflow"));
  for (const key of ["bar", "leaderScore", "runnerUpScore"]) {
    assert.throws(() => again(p, { [key]: `${-(2n ** 127n) - 1n}` }), refused("Overflow"), key);
    assert.throws(() => again(p, { [key]: true }), refused("OutsideDomain"), key);
  }
  // A forged bar is named by its figures; the true value passes.
  assert.deepEqual(verifyBayesPrefix(e, [0, 0, 0, 0], again(p, { bar: "196609" })),
    ["a bar of 196609, where the odds give 196608"]);
  assert.deepEqual(verifyBayesPrefix(e, [0, 0, 0, 0], again(p)), []);
});
