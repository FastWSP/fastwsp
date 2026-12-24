// measure.rank's best match from Node, against the packed npm package: a match that can say nothing, or these tie,
// its text and digest the ones Rust and Python give, its checker, and each refusal by its name.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground, measure } from "@fastwsp/fastwsp";

const { Collection, Match, bestMatch, matchSlack, matchTerms, verifyMatch } = measure.rank;
const { Decision, Rule } = ground.pick;
const TOP = 2n ** 127n - 1n;
const refused = (name) => (e) => e instanceof Error && e.name === name;
const D3 = [[0, 1, 1], [1, 2], [2, 2, 3]];

function collection(documents) {
  const c = new Collection();
  for (const d of documents) c.add(d);
  return c;
}

test("measure.rank.bestMatch: one document leads, in the one text and digest", () => {
  const c = collection(D3);
  const m = bestMatch(c, [0], D3, "6/5", "3/4", 16, new Rule(0, 0));
  assert.ok(m instanceof Match);
  assert.equal(m.text(), "rank-match\nslack 3\npick-decision\nabove 0\nat-least none\nmargin 3\noptions 3\nbest 20885\n" +
    "verdict chosen\ntied 0\ngap 20885\ncarried 0 0:20885\n");
  assert.equal(m.bytes().length, 135);
  assert.equal(m.digest(), "99fc4ed9430db01a867287be76a560c5d1180f66cef2bccff30f0cae09a7b726");
  assert.equal(m.slack, 3);
  assert.deepEqual(m.carried, [[[0, "20885"]]]);
  assert.deepEqual(m.scores, ["20885"]);
  assert.deepEqual(m.decision.tied, [0]);
  assert.equal(m.decision.verdict, "chosen");
  assert.deepEqual(verifyMatch(c, [0], D3, "6/5", "3/4", 16, new Rule(0, 0), m), []);
});

test("measure.rank.matchTerms and matchSlack: a term in half the collection or more adds nothing", () => {
  const c = collection(D3);
  assert.equal(c.bm25([3, 1, 0], D3[0], "6/5", "3/4", 16), "-8277");
  assert.deepEqual(matchTerms(c, [3, 1, 0], D3[0], "6/5", "3/4", 16), [[0, "20885"]]);
  assert.deepEqual(matchTerms(c, [3, 1, 0], D3[1], "6/5", "3/4", 16), []);
  assert.equal(matchSlack(c, [3, 1, 0]), 6);
  assert.equal(matchSlack(c, []), 0);
  const m = bestMatch(c, [3, 1, 0], D3, "6/5", "3/4", 16, new Rule(0, null, 1));
  assert.equal(m.digest(), "ac53280fe928f2da7470a65129c335dd5b9c539d3cd3e8975725d37f4d2d3887");
  assert.deepEqual(m.carried, [[[0, "20885"]], [[3, "20885"]]]);
  assert.equal(m.decision.verdict, "tied");
});

test("measure.rank.Match: built by hand, checked, and every forged part named", () => {
  const c = collection(D3), rule = new Rule(0, 0);
  const m = bestMatch(c, [0], D3, "6/5", "3/4", 16, rule);
  const same = new Match(m.slack, m.decision, m.carried);
  assert.equal(same.digest(), m.digest());
  assert.deepEqual(verifyMatch(c, [0], D3, "6/5", "3/4", 16, rule, same), []);
  const d = m.decision;
  const forged = [new Match(6, d, m.carried), new Match(3, d, [[[0, "20884"]]]), new Match(3, d, [[[0, 20886n]]]),
    new Match(3, new Decision(new Rule(4, 0), 3, "20885", [0], "20885"), m.carried)];
  for (const f of forged) assert.ok(verifyMatch(c, [0], D3, "6/5", "3/4", 16, rule, f).length > 0, f.text());
  const wide = new Match(2n ** 64n - 1n, d, [[[0, TOP.toString()]]]);
  assert.equal(wide.slack, 2n ** 64n - 1n);
  assert.deepEqual(wide.scores, [TOP.toString()]);
});

test("measure.rank.bestMatch: no documents and an empty query are answers; each refusal by its name", () => {
  const c = collection(D3);
  assert.equal(bestMatch(c, [0], [], "6/5", "3/4", 16, new Rule(0, 0)).decision.verdict, "nothing");
  assert.equal(bestMatch(c, [], D3, "6/5", "3/4", 16, new Rule(0, 0)).decision.verdict, "nothing");
  assert.throws(() => bestMatch(new Collection(), [0], [], "6/5", "3/4", 16, new Rule()), refused("OutsideDomain"));
  assert.throws(() => bestMatch(c, [0], D3, -1, "3/4", 16, new Rule()), refused("OutsideDomain"));
  assert.throws(() => bestMatch(c, [0], D3, "6/5", "3/2", 16, new Rule()), refused("OutsideDomain"));
  assert.throws(() => bestMatch(c, [0], D3, "6/5", "3/4", 49, new Rule()), refused("OutsideDomain"));
  assert.throws(() => bestMatch(c, [0], D3, "6/5", "3/4", 16, new Rule(`1/${2n ** 120n + 1n}`, 0)), refused("Overflow"));
  assert.throws(() => bestMatch(c, [0], D3, TOP, "3/4", 16, new Rule()), refused("Overflow"));
  assert.throws(() => bestMatch(c, [0], D3, 1.5, "3/4", 16, new Rule()), refused("InexactRefused"));
  assert.throws(() => matchTerms(c, [0], [0], "6/5", "3/4", 1.5), refused("OutsideDomain"));
  assert.throws(() => matchSlack(c, new Array(65537).fill(0)), refused("OutsideDomain"));
  assert.throws(() => bestMatch(c, [0], new Array(65537).fill([]), "6/5", "3/4", 16, new Rule()), refused("OutsideDomain"));
  const d = bestMatch(c, [0], D3, "6/5", "3/4", 16, new Rule(0, 0)).decision;
  assert.throws(() => new Match(3, d, []), refused("OutsideDomain"));
  assert.throws(() => new Match(3, d, [[[0, "0"]]]), refused("OutsideDomain"));
  assert.throws(() => new Match(3, d, [[[0, "x"]]]), refused("OutsideDomain"));
  assert.throws(() => new Match(3, d, [[[0, TOP.toString()], [1, "1"]]]), refused("Overflow"));
  assert.throws(() => new Match(3, d, [[[0, (2n ** 127n).toString()]]]), refused("Overflow"));
});
