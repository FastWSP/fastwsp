// ground.pattern from Node, against the packed npm package: regular patterns with intersection and complement
// (Pattern), the automaton of their derivatives under a budget of states (Automaton.compile), and a second matcher
// that takes no derivative (simulate, checkSpans), held against the worked numbers of the design, the worked
// examples of Brzozowski's paper (1964), each cited by page, and the meaning of every small pattern; the bytes and
// digests are the ones Rust and Python give.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Automaton, Pattern, checkSpans, simulate } = ground.pattern;
const [A, B, C] = [97, 98, 99];
const MAX_STATES = 4096;
const U32 = 2 ** 32 - 1;
const u8 = (text) => new TextEncoder().encode(text);
const sym = (s) => Pattern.symbols([[s, s]]);
const word = (text) => Pattern.seq([...u8(text)].map(sym));
const anything = () => Pattern.nothing().complement();
const rows = (machine) => machine.text().split("\n").filter((line) => line.startsWith("state "));
const refused = (name, operation) => (e) => e.name === name && (operation === undefined || e.operation === operation);
const same = (p, q) => assert.equal(p.text(), q.text());

// The steps spans takes: the least budget it returns under.
function steps(machine, text) {
  for (let budget = 0; ; budget++) {
    try {
      machine.spans(text, budget);
      return budget;
    } catch (e) {
      if (e.name !== "BudgetSpent") throw e;
    }
  }
}

function texts(alphabet, longest) {
  const all = [[]];
  let last = [[]];
  for (let n = 0; n < longest; n++) {
    last = last.flatMap((t) => alphabet.map((s) => [...t, s]));
    all.push(...last);
  }
  return all;
}

test("ground.pattern.Pattern: example 1, a star of a seq", () => {
  const p = word("ab").star();
  assert.ok(p instanceof Pattern);
  assert.equal(p.text(), "pattern\nclass 97-97\nclass 98-98\nseq 2\nstar\n");
  assert.deepEqual([p.bytes().length, p.nodes, p.nullable, p.kind], [43, 4, true, "star"]);
  assert.deepEqual(p.bytes(), u8(p.text()));
  assert.equal(p.digest(), "f6aa237de023bb6f013250fe2ff5123db1ca6ac3e57a6570ac721549225f3bd3");
  const d = p.derivative(A);
  assert.equal(d.text(), "pattern\nclass 98-98\nclass 97-97\nclass 98-98\nseq 2\nstar\nseq 2\n");
  assert.equal(d.digest(), "d2d20647a62403122777e820dcb4ca2f43cb661b0751d679faf58a5a7cfb10c4");
  assert.equal(d.nullable, false);
  assert.equal(p.derivative(B).text(), "pattern\nnone\n");
  assert.ok(Object.isFrozen(p.parts));
  assert.deepEqual(p.parts.map((q) => q.text()), [word("ab").text()]);
  assert.deepEqual(word("ab").parts.map((q) => q.digest()), [sym(A).digest(), sym(B).digest()]);
  same(p.copy(), p);
});

test("ground.pattern.Pattern: each kind is the word of its line, and the parts given are kept by the caller", () => {
  const shown = [Pattern.nothing(), Pattern.empty(), sym(A), word("ab"), Pattern.alt([sym(A), sym(B)]),
    Pattern.both([sym(A), sym(B)]), anything(), sym(A).star()];
  assert.deepEqual(shown.map((p) => p.kind), ["none", "empty", "class", "seq", "alt", "both", "not", "star"]);
  assert.equal(Pattern.both([sym(A), anything()]).kind, "class");
  assert.deepEqual([sym(A).parts, Pattern.nothing().ranges], [[], []]);
  const a = sym(A);
  Pattern.seq([a, a, a]);
  assert.equal(a.text(), "pattern\nclass 97-97\n");
});

test("ground.pattern.Pattern: example 9, the normal form", () => {
  const [a, b, c] = [sym(A), sym(B), sym(C)];
  same(Pattern.alt([b, a, b]), Pattern.alt([a, b]));
  assert.equal(Pattern.alt([a, b]).text(), "pattern\nclass 97-97\nclass 98-98\nalt 2\n");
  for (const p of [Pattern.alt([a, Pattern.nothing()]), Pattern.both([a, anything()]), Pattern.seq([a, Pattern.empty()]),
    a.complement().complement()]) same(p, a);
  same(a.star().star(), a.star());
  same(Pattern.seq([a, Pattern.nothing()]), Pattern.nothing());
  same(Pattern.both([a, Pattern.nothing()]), Pattern.nothing());
  same(Pattern.alt([a, anything()]), anything());
  same(Pattern.nothing().star(), Pattern.empty());
  same(Pattern.seq([Pattern.seq([a, b]), c]), Pattern.seq([a, b, c]));
  same(Pattern.alt([Pattern.alt([c, a]), b]), Pattern.alt([a, b, c]));
  const merged = Pattern.symbols([[5, 9], [0, 4], [10, 10], [12, 13]]);
  assert.equal(merged.text(), "pattern\nclass 0-10 12-13\n");
  assert.deepEqual(merged.ranges, [[0, 10], [12, 13]]);
  assert.ok(Object.isFrozen(merged.ranges) && Object.isFrozen(merged.ranges[0]));
  assert.deepEqual(Pattern.symbols([[1, 1], [0, 0], [U32, U32], [U32 - 1, U32]]).ranges, [[0, 1], [U32 - 1, U32]]);
  same(Pattern.symbols([]), Pattern.nothing());
  same(Pattern.seq([]), Pattern.empty());
  same(Pattern.alt([]), Pattern.nothing());
  same(Pattern.both([]), anything());
  assert.equal(word("ab").star().complement().digest(), "bc143c2d156f6085b9b92a9f1995f42b18b2721923a68c1e2dea7b2f598140fe");
});

test("ground.pattern.Pattern: the reader reads the text back and refuses in its order", () => {
  for (const p of [word("ab").star(), Pattern.symbols([[0, U32]]), anything()]) same(Pattern.read(p.text()), p);
  const lines = (text) => {
    try {
      Pattern.read(text);
    } catch (e) {
      assert.equal(e.name, "GrammarError");
      return e.errors.map(([line]) => line);
    }
    assert.fail(text);
  };
  assert.deepEqual(lines(""), [1, 1]);
  assert.deepEqual(lines("pattern\nclass 5-4\n"), [2]);
  assert.deepEqual(lines("pattern\nclass 98-98\nclass 97-97\nalt 2\n"), [2]);
  assert.deepEqual(lines("pattern\nnone\nempty\nseq 2\n"), [3]);
  assert.deepEqual(lines("pattern\nnope\nnone\nwhat\n"), [2, 4]);
  assert.throws(() => Pattern.read("pattern\n" + "none\n".repeat(257)), refused("OutsideDomain"));
  assert.equal(Pattern.read("pattern\n" + "class 97-97\n".repeat(255) + "seq 255\n").nodes, 256);
});

test("ground.pattern.Automaton: example 1, the table and the longest match", () => {
  const p = word("ab").star();
  const machine = Automaton.compile(p, 3);
  assert.ok(machine instanceof Automaton);
  for (const [t, m] of [["", true], ["ab", true], ["abab", true], ["aba", false], ["ba", false]]) {
    assert.deepEqual([machine.matches(u8(t)), simulate(p, u8(t))], [m, m], t);
  }
  assert.equal(machine.text(), `pattern-automaton\npattern ${p.digest()}\nstates 3\ncuts 0 97 98 99\n`
    + "state 0 accept alive 1 2 1 1\nstate 1 reject dead 1 1 1 1\nstate 2 reject alive 1 1 0 1\n");
  assert.equal(machine.bytes().length, 202);
  assert.equal(machine.digest(), "a17c5cd73ac4c062b49d0ad4dfc8e417c9aeb6b7d8c25b1db0795d7ee393a4ed");
  same(machine.pattern, p);
  assert.deepEqual([machine.states, machine.cuts], [3, [0, 97, 98, 99]]);
  assert.ok(Object.isFrozen(machine.cuts));
  assert.throws(() => Automaton.compile(p, 2), (e) => e.name === "BudgetSpent" && e.budget === 2);
  assert.deepEqual([machine.longest(u8("ab"), 0), machine.longest(u8("aba"), 0), machine.longest(u8("ba"), 0),
    machine.longest(u8("ab"), 2)], [2, 2, 0, 2]);
  for (const start of [3, U32]) assert.throws(() => machine.longest(u8("ab"), start), refused("OutsideDomain"));
  assert.deepEqual([0, 1, 2, 3].map((x) => machine.next(0, x)), [1, 2, 1, 1]);
  assert.deepEqual([0, 1, 2].map((s) => machine.accepts(s)), [true, false, false]);
  assert.deepEqual([0, 1, 2].map((s) => machine.alive(s)), [true, false, true]);
  assert.deepEqual([0, 96, 97, 98, 99, U32].map((s) => machine.letter(s)), [0, 0, 1, 2, 3, 3]);
  for (const call of [() => machine.next(3, 0), () => machine.next(0, 4), () => machine.accepts(3), () => machine.alive(U32)]) {
    assert.throws(call, refused("OutsideDomain"));
  }
});

test("ground.pattern.Automaton: example 2, and and not", () => {
  const p = Pattern.both([Pattern.symbols([[A, B]]).star(), Pattern.seq([anything(), sym(B), sym(B), anything()]).complement()]);
  assert.equal(p.text(), "pattern\nclass 97-98\nstar\nnone\nnot\nclass 98-98\nclass 98-98\nnone\nnot\nseq 4\nnot\nboth 2\n");
  assert.equal(p.digest(), "16092b7d125d152446233035896a21da01ef21afcad0dade4d64596c23944b7d");
  const machine = Automaton.compile(p, 3);
  assert.deepEqual(rows(machine), ["state 0 accept alive 1 0 2 1", "state 1 reject dead 1 1 1 1", "state 2 accept alive 1 0 1 1"]);
  assert.equal(machine.digest(), "9f7057032a314dba4be3d53dca748ae14069a22b5d977f8edbf69100e593bb57");
  assert.deepEqual(["abab", "abba", "abc", "bb"].map((t) => machine.deadAt(u8(t))), [undefined, 3, 3, 2]);
  const counts = Array.from({ length: 11 }, (_, n) => texts([A, B], n).filter((t) => t.length === n && machine.matches(t)).length);
  assert.deepEqual(counts, [1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144]);
});

test("ground.pattern.Automaton: example 3, leftmost-longest, and example 4, the budget of steps", () => {
  const p = Pattern.alt([sym(A), word("ab"), word("abc")]);
  assert.equal(p.digest(), "b4587167fa478730798a7f13832ce64fd73a256a9ea167e06d111aac569f83d3");
  const machine = Automaton.compile(p, 5);
  assert.deepEqual([machine.states, machine.cuts.length, machine.bytes().length], [5, 5, 274]);
  assert.equal(machine.digest(), "877e09accbe2b852129e18d99d02fb661a8eaa00029e20c05f05257db771d35d");
  for (const [t, want, taken] of [["xabcabx", [[1, 4], [4, 6]], 9], ["abcabc", [[0, 3], [3, 6]], 7],
    ["aaa", [[0, 1], [1, 2], [2, 3]], 5], ["", [], 0], ["x", [], 1], ["ab", [[0, 2]], 2]]) {
    const spans = machine.spans(u8(t), U32);
    assert.deepEqual([spans, steps(machine, u8(t))], [want, taken], t);
    assert.ok(Object.isFrozen(spans));
    assert.deepEqual(checkSpans(p, u8(t), spans), []);
  }
  const four = Automaton.compile(Pattern.seq([sym(A).star(), sym(B)]), 3);
  assert.deepEqual(four.spans(u8("aaab"), 4), [[0, 4]]);
  assert.throws(() => four.spans(u8("aaaa"), 9), (e) => e.name === "BudgetSpent" && e.budget === 9);
  for (const [n, taken] of [[0, 0], [1, 1], [2, 3], [3, 6], [8, 36], [100, 5050]]) {
    assert.equal(steps(four, new Uint8Array(n).fill(A)), taken, String(n));
  }
});

test("ground.pattern.Automaton: example 5, never 1 after 0, over a Uint32Array and an array", () => {
  const p = Pattern.seq([anything(), sym(0), anything(), sym(1), anything()]).complement();
  assert.equal(p.digest(), "ffab9f2d944a2d357419f7d9f929cd567212bf1e92b30d0065ecbb0d45c93cfe");
  const machine = Automaton.compile(p, 3);
  assert.deepEqual(machine.cuts, [0, 1, 2]);
  assert.equal(machine.digest(), "d8e371b40796cdba989f1dbfe99e28f00c1c60d5c6f10a7b16c88768c46548f8");
  for (const [t, m, dead] of [[[2, 0, 2, 1, 2], false, 4], [[1, 1, 2, 0, 0], true, undefined], [[0, 1], false, 2],
    [[1, 0], true, undefined], [[], true, undefined]]) {
    for (const given of [t, Uint32Array.from(t), Uint8Array.from(t)]) {
      assert.deepEqual([machine.matches(given), simulate(p, given), machine.deadAt(given)], [m, m, dead], String(t));
    }
  }
});

test("ground.pattern.Automaton.compile: example 6, growth meets the budget, and example 7, the three smallest", () => {
  const ab = Pattern.symbols([[A, B]]);
  const growth = (k) => Pattern.seq([ab.star(), sym(A), ...Array(k).fill(ab)]);
  assert.deepEqual(Array.from({ length: 11 }, (_, k) => Automaton.compile(growth(k), MAX_STATES).states),
    [3, 5, 9, 17, 33, 65, 129, 257, 513, 1025, 2049]);
  assert.equal(Automaton.compile(growth(3), 17).states, 17);
  assert.throws(() => Automaton.compile(growth(3), 16), refused("BudgetSpent"));
  assert.throws(() => Automaton.compile(growth(11), MAX_STATES), (e) => e.name === "BudgetSpent" && e.budget === MAX_STATES);
  const three = [Pattern.nothing(), Pattern.empty(), anything()];
  assert.deepEqual(three.map((p) => p.digest()), ["fd0ca50b1fdaa2a73795404558258165f8961f3cbef2a99f9129a103f263c331",
    "ea52651d01318dae6a4775cc3f8a9754ee781ea31cef69e41042422ff853cf57",
    "883d5297e7fc4791bbd4624ca17da3e7b52184789905a93848422f48cbab59e0"]);
  const machines = three.map((p) => Automaton.compile(p, 2));
  assert.deepEqual(machines.map((m) => m.states), [1, 2, 1]);
  assert.deepEqual(machines.map((m) => m.matches([])), [false, true, true]);
  assert.deepEqual(machines.map((m) => m.matches([7])), [false, false, true]);
  assert.deepEqual(machines.map((m) => m.deadAt([])), [0, undefined, undefined]);
  assert.deepEqual(machines.map((m) => m.deadAt([7])), [0, 1, undefined]);
  assert.deepEqual(machines.map((m) => m.spans([7, 7], 99)), [[], [], [[0, 2]]]);
  assert.deepEqual(machines.map((m) => steps(m, [7, 7])), [0, 2, 2]);
  assert.deepEqual(machines.map((m) => m.longest([7], 0)), [undefined, 0, 1]);
  assert.throws(() => Automaton.compile(Pattern.empty(), 1), (e) => e.name === "BudgetSpent" && e.budget === 1);
  for (const p of three) {
    assert.throws(() => Automaton.compile(p, 0), refused("BudgetSpent"));
    assert.equal(Automaton.compile(p, MAX_STATES).states <= 2, true);
    for (const budget of [MAX_STATES + 1, U32]) assert.throws(() => Automaton.compile(p, budget), refused("OutsideDomain"));
  }
});

test("ground.pattern.Automaton: example 8, the ends of the alphabet", () => {
  const every = Pattern.symbols([[0, U32]]);
  assert.equal(every.text(), "pattern\nclass 0-4294967295\n");
  assert.deepEqual(Automaton.compile(every, 3).cuts, [0]);
  const top = Pattern.symbols([[U32, U32]]);
  assert.deepEqual(Automaton.compile(top, 3).cuts, [0, U32]);
  const p = Pattern.seq([top, every]);
  const machine = Automaton.compile(p, 4);
  assert.equal(machine.states, 4);
  assert.ok(machine.matches([U32, 0]) && machine.matches(Uint32Array.of(U32, U32)) && !machine.matches([U32 - 1, 0]));
  assert.deepEqual([machine.spans([0, U32, U32, U32], 99), steps(machine, [0, U32, U32, U32])], [[[1, 3]], 5]);
  assert.equal(machine.letter(U32), 1);
  assert.equal(simulate(p, [U32, 0]), true);
});

test("ground.pattern: examples 10 to 13, the caps", () => {
  const c = Pattern.symbols(Array.from({ length: 512 }, (_, i) => [2 * i, 2 * i]));
  const machine = Automaton.compile(c, 3);
  assert.deepEqual([machine.cuts.length, machine.states], [1024, 3]);
  assert.throws(() => Pattern.symbols(Array.from({ length: 513 }, (_, i) => [2 * i, 2 * i])), refused("OutsideDomain"));
  assert.throws(() => Automaton.compile(Pattern.alt([c, sym(1023)]), 3), refused("OutsideDomain"));
  assert.throws(() => Pattern.symbols([[5, 4]]), refused("OutsideDomain"));
  const twice = (m) => {
    const w = Pattern.seq(Array(m).fill(sym(A)));
    return Pattern.seq([w.star(), w.star()]);
  };
  assert.deepEqual([twice(40).nodes, twice(40).derivative(A).nodes, Automaton.compile(twice(40), 100).states], [85, 207, 42]);
  assert.throws(() => twice(50).derivative(A), refused("OutsideDomain"));
  assert.throws(() => Automaton.compile(twice(50), MAX_STATES), refused("OutsideDomain"));
  assert.equal(Pattern.seq(Array(255).fill(sym(A))).nodes, 256);
  assert.throws(() => Pattern.seq(Array(256).fill(sym(A))), refused("OutsideDomain"));
  let deep = sym(A);
  for (let i = 0; i < 255; i++) deep = i % 2 === 0 ? deep.star() : deep.complement();
  assert.deepEqual([deep.nodes, deep.kind], [256, "star"]);
  same(deep.star(), deep);
  assert.throws(() => deep.complement(), refused("OutsideDomain"));
  assert.throws(() => Automaton.compile(deep, MAX_STATES), refused("OutsideDomain"));
  same(Pattern.read(deep.text()), deep);
  assert.deepEqual(["", "aaa", "ab"].map((t) => simulate(deep, u8(t))), [true, false, true]);
  assert.deepEqual([checkSpans(deep, u8("aaa"), []), checkSpans(deep, u8("ab"), [[0, 2]])], [[], []]);
  const a = sym(A);
  assert.equal(simulate(a, new Uint8Array(2047).fill(A)), false);
  assert.throws(() => simulate(a, new Uint8Array(2048).fill(A)), refused("OutsideDomain"));
  assert.throws(() => checkSpans(a, new Uint8Array(2048).fill(A), []), refused("OutsideDomain"));
  assert.equal(simulate(word("ab").star(), new Uint8Array(1023).fill(A)), false);
  assert.throws(() => simulate(word("ab").star(), new Uint8Array(1024).fill(A)), refused("OutsideDomain"));
});

test("ground.pattern: example 14, three words derived by their first letter, and examples 15 and 16", () => {
  const p = Pattern.alt([word("cat"), word("cow"), word("dog")]);
  assert.deepEqual([p.bytes().length, p.nodes], [152, 13]);
  assert.equal(p.digest(), "42237a60774f972d9766c7596be94498a3745e0726ead17dfd04514257942ebf");
  const d = p.derivative(99);
  same(d, Pattern.alt([word("at"), word("ow")]));
  assert.equal(d.digest(), "e824429b8769256d0b9a20f10d4f05847d8a54e807eb6f9434f0cb4ca70b3245");
  same(p.derivative(100), word("og"));
  same(p.derivative(120), Pattern.nothing());
  const machine = Automaton.compile(p, 8);
  assert.deepEqual([machine.states, machine.cuts.length], [8, 14]);
  const text = u8("a cat, a cow and a dog");
  assert.deepEqual([machine.spans(text, 1000), steps(machine, text)], [[[2, 5], [9, 12], [19, 22]], 25]);
  const w = Pattern.seq(Array(127).fill(sym(A)));
  const fifteen = Pattern.seq([w.star(), sym(B).complement()]);
  assert.deepEqual([fifteen.nodes, fifteen.bytes().length], [132, 1567]);
  assert.equal(fifteen.digest(), "f69754dfabb2f1ed91f5e832c8cd8f6717eb700fe0fdbb3d9a32e824edffce00");
  same(fifteen.derivative(A), anything());
  assert.equal(fifteen.derivative(B).text(), "pattern\nempty\nnot\n");
  assert.equal(Automaton.compile(fifteen, 3).digest(), "3af7e8c47e1f85850a26c4fb98f3c03053a7721b17f1fd28eea569f2a1773474");
  const c = Pattern.symbols(Array.from({ length: 512 }, (_, i) => [2 * i, 2 * i]));
  const sixteen = Pattern.seq([c.star(), ...Array(15).fill(c)]);
  assert.deepEqual([sixteen.nodes, sixteen.digest()], [18, "1914fb651b480f36b76d3de03a6c2482b7b3462afe5f9d296b55abeb0e1f6d00"]);
  const shared = Automaton.compile(sixteen, 17);
  assert.deepEqual([shared.states, shared.cuts.length, shared.bytes().length], [17, 1024, 43391]);
  assert.equal(shared.digest(), "72743a72649d99732e4714735bd877cb1e037b107a1d93d15d0eb2292b67e19f");
});

test("ground.pattern.checkSpans: membership first, and every list of spans but one refused", () => {
  const a = sym(A);
  for (const bad of [[[0, 0]], [[1, 0]], [[0, 3]], [[0, 1], [0, 1]], [[U32, U32]]]) {
    assert.equal(checkSpans(a, u8("aa"), bad).length, 1, JSON.stringify(bad));
  }
  assert.deepEqual(checkSpans(a, u8("aa"), [[0, 1], [1, 2]]), []);
  assert.deepEqual([checkSpans(a, u8("aa"), [[0, 1]]).length, checkSpans(a, u8("aa"), []).length], [1, 2]);
  const p = Pattern.alt([sym(A), word("ab"), word("abc")]);
  const machine = Automaton.compile(p, 9);
  for (const w of texts([A, B, C], 3)) {
    let lists = [[]];
    for (let s = 0; s < w.length; s++) {
      for (let e = s + 1; e <= w.length; e++) {
        lists = lists.concat(lists.filter((l) => l.length === 0 || l[l.length - 1][1] <= s).map((l) => [...l, [s, e]]));
      }
    }
    const accepted = lists.filter((l) => checkSpans(p, w, l).length === 0);
    assert.deepEqual(accepted, [machine.spans(w, U32)], String(w));
  }
});

// Brzozowski, "Derivatives of Regular Expressions" (1964), its own worked examples, each by its page. Its alphabet is
// {0, 1}; here a third letter, every symbol from 2, stands beside the paper's two, and its universal set I is the
// complement of none.
test("ground.pattern: Brzozowski p. 486, the two states of (0 + 1)*1", () => {
  const r = Pattern.seq([Pattern.alt([sym(0), sym(1)]).star(), sym(1)]);
  const machine = Automaton.compile(r, 9);
  assert.deepEqual(machine.cuts, [0, 1, 2]);
  same(r.derivative(0), r);
  same(r.derivative(1), Pattern.alt([r, Pattern.empty()]));
  assert.deepEqual(rows(machine), ["state 0 reject alive 0 1 2", "state 1 accept alive 0 1 2", "state 2 reject dead 2 2 2"]);
});

test("ground.pattern: Brzozowski p. 488, D_1 of (0 + 1)*(01) is itself", () => {
  const r = Pattern.seq([Pattern.alt([sym(0), sym(1)]).star(), sym(0), sym(1)]);
  same(r.derivative(1), r);
});

test("ground.pattern: Brzozowski pp. 488-489, (I00I) & (I01)' has six states", () => {
  const i = anything();
  const [p, q] = [Pattern.seq([i, sym(0), sym(0), i]), Pattern.seq([i, sym(0), sym(1)])];
  const r = Pattern.both([p, q.complement()]);
  const machine = Automaton.compile(r, 9);
  assert.deepEqual(rows(machine), ["state 0 reject alive 1 0 0", "state 1 reject alive 2 3 0", "state 2 accept alive 2 4 5",
    "state 3 reject alive 1 0 0", "state 4 reject alive 2 5 5", "state 5 accept alive 2 5 5"]);
  const d = (s) => s.reduce((x, a) => x.derivative(a), r);
  same(d([0]), Pattern.both([Pattern.alt([p, Pattern.seq([sym(0), i])]), Pattern.alt([q, sym(1)]).complement()]));
  same(d([0, 0]), Pattern.alt([q, sym(1)]).complement());
  same(d([0, 1]), Pattern.both([p, Pattern.alt([q, Pattern.empty()]).complement()]));
  same(d([0, 0, 1]), Pattern.alt([q, Pattern.empty()]).complement());
  same(d([0, 0, 1, 1]), q.complement());
});

test("ground.pattern: Brzozowski p. 482 and p. 493", () => {
  const [i, one] = [anything(), sym(1)];
  const r = Pattern.both([Pattern.seq([i, one, one, one, i]),
    Pattern.alt([Pattern.seq([i, sym(0), one]), Pattern.seq([one, one.star()])]).complement()]);
  const machine = Automaton.compile(r, 99);
  for (const t of texts([0, 1], 10)) {
    const said = t.join("").includes("111") && t.slice(-2).join("") !== "01" && !t.every((s) => s === 1);
    assert.equal(machine.matches(t), said, String(t));
  }
  assert.deepEqual([Pattern.nothing(), Pattern.empty(), sym(0)].map((p) => Automaton.compile(p, 9).states), [1, 2, 3]);
});

// The laws on every small pattern: every tree of at most 3 nodes over five leaves and five operators, as written,
// against every text of length 0 to 3 over 97, 98 and 99.
const LEAVES = {
  none: [() => Pattern.nothing(), () => false], empty: [() => Pattern.empty(), (w) => w.length === 0],
  a: [() => sym(A), (w) => w.length === 1 && w[0] === A], b: [() => sym(B), (w) => w.length === 1 && w[0] === B],
  ab: [() => Pattern.symbols([[A, B]]), (w) => w.length === 1 && (w[0] === A || w[0] === B)],
};

function trees(size) {
  if (size === 1) return Object.keys(LEAVES).map((k) => ["leaf", k]);
  const out = trees(size - 1).flatMap((t) => [["not", t], ["star", t]]);
  for (let left = 1; left < size - 1; left++) {
    for (const l of trees(left)) for (const r of trees(size - 1 - left)) out.push(["seq", l, r], ["alt", l, r], ["both", l, r]);
  }
  return out;
}

function build(t) {
  if (t[0] === "leaf") return LEAVES[t[1]][0]();
  if (t[0] === "not") return build(t[1]).complement();
  if (t[0] === "star") return build(t[1]).star();
  return Pattern[t[0]]([build(t[1]), build(t[2])]);
}

function means(t, w) {
  const cut = (m) => [w.slice(0, m), w.slice(m)];
  switch (t[0]) {
    case "leaf": return LEAVES[t[1]][1](w);
    case "not": return !means(t[1], w);
    case "star": return w.length === 0 || Array.from({ length: w.length }, (_, m) => cut(m + 1))
      .some(([x, y]) => means(t[1], x) && means(t, y));
    case "seq": return Array.from({ length: w.length + 1 }, (_, m) => cut(m)).some(([x, y]) => means(t[1], x) && means(t[2], y));
    case "alt": return means(t[1], w) || means(t[2], w);
    default: return means(t[1], w) && means(t[2], w);
  }
}

test("ground.pattern: the laws hold on every small pattern", () => {
  const every = [1, 2, 3].flatMap(trees);
  assert.equal(every.length, 110);
  const words = texts([A, B, C], 3);
  for (const t of every) {
    const p = build(t);
    same(Pattern.read(p.text()), p);
    const machine = Automaton.compile(p, 9);
    for (const w of words) {
      const meant = means(t, w);
      assert.deepEqual([simulate(p, w), machine.matches(w)], [meant, meant], JSON.stringify([t, w]));
      assert.equal(w.reduce((x, a) => x.derivative(a), p).nullable, meant);
      for (let s = 0; s <= w.length; s++) {
        let want;
        for (let e = w.length; e >= s && want === undefined; e--) if (means(t, w.slice(s, e))) want = e;
        assert.equal(machine.longest(w, s), want);
      }
      const want = [];
      for (let q = 0; q < w.length;) {
        let e = w.length;
        while (e > q && !means(t, w.slice(q, e))) e--;
        if (e > q) {
          want.push([q, e]);
          q = e;
        } else q++;
      }
      assert.deepEqual(machine.spans(w, U32), want, JSON.stringify([t, w]));
      assert.deepEqual(checkSpans(p, w, want), []);
    }
  }
});

test("ground.pattern: a text is a Uint8Array, a Uint32Array or an array of whole numbers, and nothing else", () => {
  const machine = Automaton.compile(word("ab").star(), 3);
  for (const t of [u8("abab"), Uint32Array.of(A, B, A, B), [A, B, A, B]]) assert.equal(machine.matches(t), true);
  for (const bad of ["abab", 7, null, undefined, [A, "b"], [A, 1.5], { length: 2 }]) {
    assert.throws(() => machine.matches(bad), refused("OutsideDomain"), String(bad));
    assert.throws(() => simulate(sym(A), bad), refused("OutsideDomain"), String(bad));
  }
  for (const bad of [[sym(A), "a"], [sym(A), 97], "ab", null, [{ copy: () => 1 }]]) {
    assert.throws(() => Pattern.seq(bad), refused("OutsideDomain"), String(bad));
  }
  for (const bad of [[[1, 2, 3]], [5], "ab", [[1]]]) assert.throws(() => Pattern.symbols(bad), refused("OutsideDomain"));
  assert.throws(() => checkSpans(sym(A), u8("a"), [[0]]), refused("OutsideDomain"));
});

test("ground.pattern: each whole number that crosses is taken or refused by name", () => {
  const p = word("ab").star();
  const machine = Automaton.compile(p, 3);
  const low = -(2n ** 127n);
  const high = 2n ** 127n - 1n;
  // 32 bits: a symbol, a state, a letter, a budget. 1.0 is the number 1 in JavaScript, taken as it.
  const small = [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], [2 ** 32, "Overflow"],
    [2n ** 64n - 1n, "Overflow"], [2 ** 64 - 1, "OutsideDomain"], [high, "Overflow"], [low, "OutsideDomain"]];
  for (const [value, name] of small) {
    for (const call of [() => Pattern.symbols([[value, 5]]), () => Pattern.symbols([[0, value]]), () => p.derivative(value),
      () => machine.letter(value), () => machine.next(value, 0), () => machine.next(0, value), () => machine.accepts(value),
      () => machine.alive(value), () => Automaton.compile(p, value), () => machine.spans(u8("ab"), value), () => machine.matches([value]),
      () => simulate(p, [value])]) {
      assert.throws(call, refused(name), String(value));
    }
  }
  // An index is 32 bits in the module's memory: a start and a span's ends.
  const wide = [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], [2 ** 32, "Overflow"],
    [2n ** 64n - 1n, "Overflow"], [high, "Overflow"], [low, "OutsideDomain"]];
  for (const [value, name] of wide) {
    for (const call of [() => machine.longest(u8("ab"), value), () => checkSpans(p, u8("ab"), [[value, 2]]),
      () => checkSpans(p, u8("ab"), [[0, value]])]) {
      assert.throws(call, refused(name), String(value));
    }
  }
  assert.throws(() => machine.longest(u8("ab"), U32), refused("OutsideDomain"));
  assert.equal(checkSpans(p, u8("ab"), [[0, U32]]).length, 1);
  assert.deepEqual([machine.letter(1.0), machine.letter(U32), Automaton.compile(p, 3n).states, machine.spans(u8("ab"), U32)],
    [0, 3, 3, [[0, 2]]]);
});

// The same digest tests/test_pattern_reference.py holds Python and the plain reference to: the texts of every distinct
// value of the trees of at most 4 nodes, in the order of the texts, each followed by its automaton's text.
test("ground.pattern: the bytes of every small value and automaton are the ones Python and the reference give", () => {
  const every = [1, 2, 3, 4].flatMap(trees);
  assert.equal(every.length, 600);
  const values = new Map();
  for (const t of every) {
    const p = build(t);
    values.set(p.text(), p);
  }
  assert.equal(values.size, 196);
  const hash = createHash("sha256");
  for (const text of [...values.keys()].sort()) {
    const p = values.get(text);
    hash.update(p.bytes()).update(Automaton.compile(p, MAX_STATES).bytes());
  }
  assert.equal(hash.digest("hex"), "eea0a4293c0e3fe689ddaf604f8dc3151fdab16b4f74914cecfd77177852ed49");
});
