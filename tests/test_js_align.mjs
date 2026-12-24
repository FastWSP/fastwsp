// ground.align from Node, against the packed npm package: the fewest edits between two token sequences and the script
// that reaches them, the longest common subsequence and its script of deletions and insertions, and every refusal.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { dirname } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { ground } from "@fastwsp/fastwsp";

const { Script, commonLength, diffScript, editDistance, editScript, errorRate } = ground.align;
const TOP = 2n ** 64n - 1n;
const CEILING = 67108864;
const chars = (text) => [...text];
const written = (script) => script.runs.map(([step, count]) => `${step} ${count}`).join(", ");
const refused = (name, operation) => (e) => e.name === name && (operation === undefined || e.operation === operation);

// first, second, the edit script's cost and runs, the diff script's cost and runs: computed apart from the library.
const VECTORS = [
  ["kitten", "sitting", 3, "substitute 1, keep 3, substitute 1, keep 1, insert 1",
    5, "insert 1, delete 1, keep 3, insert 1, delete 1, keep 1, insert 1"],
  ["Sunday", "Saturday", 3, "keep 1, insert 2, keep 1, substitute 1, keep 3",
    4, "keep 1, insert 2, keep 1, insert 1, delete 1, keep 3"],
  ["flaw", "lawn", 2, "delete 1, keep 3, insert 1", 2, "delete 1, keep 3, insert 1"],
  ["uninformed", "uniformed", 1, "keep 3, delete 1, keep 6", 1, "keep 3, delete 1, keep 6"],
  ["", "", 0, "", 0, ""],
  ["", "abc", 3, "insert 3", 3, "insert 3"],
  ["abc", "", 3, "delete 3", 3, "delete 3"],
  ["abc", "abc", 0, "keep 3", 0, "keep 3"],
  ["ABCABBA", "CBABAC", 4, "substitute 1, keep 1, delete 1, keep 2, substitute 2",
    5, "insert 1, delete 1, keep 1, delete 1, keep 1, delete 1, keep 2, insert 1"],
  ["ab", "ba", 2, "substitute 2", 2, "insert 1, keep 1, delete 1"],
  ["a", "bcd", 3, "insert 2, substitute 1", 4, "insert 3, delete 1"],
  ["aa", "a", 1, "delete 1, keep 1", 1, "delete 1, keep 1"],
];
const REFERENCE = "the cat sat on the mat".split(" ");
const HYPOTHESIS = "the cat sat down on a mat".split(" ");
// The SHA-256 of the canonical text of the edit script and of the diff script, as Rust and Python give them.
const DIGESTS = [
  ["kitten", "sitting", "acb83bc0dd0e671cd6a1b8e45f5dffb5c7c2ccef18d6211c6bb7a609591495c7",
    "f532e53511f0fce7e9240a6c15417a3faddbb43b650c8e0869437bb1c39e1988"],
  ["", "", "2c1c8c6ea379028af9a628c2818ba430d4e20395c64d9f4bd974f2c3313b99dd",
    "52ce7216c4d73685c4923e876951c92c78b0e9f3b8e293d5a2bac32f7b965898"],
  ["ABCABBA", "CBABAC", "661b4671075877de4f9f0269413a98e5c141554e0fea41e507b0537ff118fffe",
    "b9433d5e91e5c5a693215eb03356036fed0b5f6d1ffad94aa92dfa7146c27d17"],
  ["ab", "ba", "730b89b52d3f272adfbf3994fc34c7aeb3acb9b29783c951c5c0b2c762aa3621",
    "ea29649be3f0251fb2b70ba4d2995dd398aefc67db968b99d9c6d2c8b77f8e0f"],
];

test("ground.align: the vectors give their costs and their canonical scripts", () => {
  for (const [first, second, editCost, editRuns, diffCost, diffRuns] of VECTORS) {
    const [a, b] = [chars(first), chars(second)];
    const [edit, diff] = [editScript(a, b, TOP), diffScript(a, b, TOP)];
    assert.deepEqual([edit.cost, written(edit)], [editCost, editRuns], `${first} ${second}`);
    assert.deepEqual([diff.cost, written(diff)], [diffCost, diffRuns], `${first} ${second}`);
    assert.equal(editDistance(a, b, TOP), editCost);
    assert.equal(diffCost, a.length + b.length - 2 * commonLength(a, b, TOP));
    assert.deepEqual([edit.kind, diff.kind], ["edit", "diff"]);
    assert.deepEqual([edit.firstLen, edit.secondLen, diff.firstLen, diff.secondLen], [a.length, b.length, a.length, b.length]);
    assert.equal(diff.substituted, 0);
    assert.equal(diff.kept, commonLength(a, b, TOP));
    assert.equal(edit.cost, edit.substituted + edit.deleted + edit.inserted);
    assert.equal(edit.check(a, b), undefined);
    assert.equal(diff.check(a, b), undefined);
    assert.equal(editDistance(b, a, TOP), editCost);
    edit.free();
    diff.free();
  }
});

test("ground.align: words are tokens, tokens are compared whole, and the digests are Rust's and Python's", () => {
  const [edit, diff] = [editScript(REFERENCE, HYPOTHESIS, 56), diffScript(REFERENCE, HYPOTHESIS, 56)];
  assert.equal(written(edit), "keep 3, insert 1, keep 1, substitute 1, keep 1");
  assert.equal(written(diff), "keep 3, insert 1, keep 1, insert 1, delete 1, keep 1");
  assert.equal(edit.digest(), "17e333c59f048161e66900c234ab897f5c073cdb22f4f143a465d1a614104e77");
  assert.equal(diff.digest(), "f2b7cbe7a757414580fb407961252f0585054be3e3238218b3d4465ea39d84a5");
  assert.equal(editDistance(["ab", "c"], ["a", "bc"], 9), 2);
  assert.equal(commonLength(["ab", "c"], ["a", "bc"], 9), 0);
  const apart = diffScript(["ab", "c"], ["a", "bc"], 9);
  assert.equal(written(apart), "insert 2, delete 2");
  assert.equal(apart.digest(), "68bfae5b6b0c6ec0f4ea8e2cf043670c7b0d09e84e14336a11ebf48482bd8226");
  for (const [first, second, editDigest, diffDigest] of DIGESTS) {
    assert.equal(editScript(chars(first), chars(second), TOP).digest(), editDigest);
    assert.equal(diffScript(chars(first), chars(second), TOP).digest(), diffDigest);
  }
  const kitten = editScript(chars("kitten"), chars("sitting"), TOP);
  const text = "alignment\nkind edit\nsubstitute 1\nkeep 3\nsubstitute 1\nkeep 1\ninsert 1\n";
  assert.equal(kitten.text(), text);
  assert.deepEqual([...kitten.bytes()], [...new TextEncoder().encode(text)]);
  assert.equal(diffScript([], [], 1).text(), "alignment\nkind diff\n");
});

test("ground.align.errorRate: the distance over the reference, exact, refused where the reference is empty", () => {
  assert.equal(errorRate(REFERENCE, HYPOTHESIS, 56), "1/3");
  assert.equal(errorRate(["a"], chars("bcd"), 8), "3");
  assert.equal(errorRate(chars("abc"), [], 4), "1");
  assert.equal(errorRate(chars("abc"), chars("abc"), 16), "0");
  assert.throws(() => errorRate([], ["a"], 10), (e) => refused("OutsideDomain", "an alignment")(e)
    && e.reason.includes("the reference is empty"));
});

test("ground.align.Script: runs joined and counted, a value that reads back, the largest count and one more", () => {
  const script = new Script("edit", [["keep", 2], ["keep", 3n], ["substitute", 1], ["delete", 4], ["insert", 6]]);
  assert.deepEqual(script.runs, [["keep", 5], ["substitute", 1], ["delete", 4], ["insert", 6]]);
  assert.ok(Object.isFrozen(script.runs) && Object.isFrozen(script.runs[0]));
  assert.deepEqual([script.kept, script.substituted, script.deleted, script.inserted], [5, 1, 4, 6]);
  assert.deepEqual([script.cost, script.firstLen, script.secondLen, script.kind], [11, 10, 12, "edit"]);
  const again = Script.read(script.text());
  assert.equal(again.text(), script.text());
  assert.equal(again.digest(), script.digest());
  assert.equal(new Script(script.kind, script.runs).text(), script.text());
  assert.equal(new Script("diff", []).text(), "alignment\nkind diff\n");
  // A count past 2^53 - 1 is a BigInt, in and out; the largest is 2^64 - 1.
  for (const step of ["keep", "substitute", "delete", "insert"]) {
    const most = new Script("edit", [[step, TOP]]);
    assert.deepEqual(most.runs, [[step, TOP]]);
    assert.equal(most.cost, step === "keep" ? 0 : TOP);
    assert.equal(Script.read(most.text()).text(), most.text());
  }
  const most = new Script("edit", [["insert", TOP]]);
  assert.deepEqual([most.cost, most.firstLen, most.secondLen, most.inserted], [TOP, 0, TOP, TOP]);
  assert.equal(most.text(), "alignment\nkind edit\ninsert 18446744073709551615\n");
  for (const runs of [[["delete", TOP], ["keep", 1]], [["insert", TOP], ["insert", 1]], [["delete", TOP], ["insert", 1]],
    [["keep", TOP], ["insert", 1]], [["keep", 2n ** 64n]], [["keep", 2n ** 127n - 1n]]]) {
    assert.throws(() => new Script("edit", runs), refused("Overflow"), String(runs));
  }
  for (const [kind, runs] of [["edit", [["keep", 0]]], ["diff", [["substitute", 1]]], ["merge", []], ["edit", [["merge", 1]]],
    ["Edit", []], [1, []], ["edit", [["keep", -1]]], ["edit", [["keep", -(2n ** 127n)]]], ["edit", [["keep", 1.5]]],
    ["edit", [["keep"]]], ["edit", [["keep", 1, 1]]], ["edit", "keep 1"], ["edit", [[1, 1]]]]) {
    assert.throws(() => new Script(kind, runs), refused("OutsideDomain"), `${kind} ${JSON.stringify(runs, (_, v) => typeof v === "bigint" ? `${v}n` : v)}`);
  }
});

test("ground.align.Script.read: only the canonical text is read, every wrong line named", () => {
  const cases = [
    ["alignment\nkind edit\nkeep 03\n", [3]],
    ["alignment\nkind diff\nsubstitute 1\n", [3]],
    ["alignment\nkind edit\nkeep 1\nkeep 1\n", [4]],
    ["alignment\nkind edit\ninsert 18446744073709551616\n", [3]],
    ["alignment\nkind edit\nkeep 0\n", [3]],
    ["alignment\nkind edit\nkeep +1\n", [3]],
    ["alignment\nkind edit\nkeep 1 \n", [3]],
    ["alignment\nkind edit\nmerge 1\n", [3]],
    ["alignment\nkind edit\nkeep 1\n\n", [4]],
    ["alignment\nkind edit\nkeep 1\r\n", [3]],
    ["alignment\nkind edit\nkeep 1", [3]],
    ["alignment\nkind merge\nkeep 1\n", [2]],
    ["pieces\nkind edit\nkeep 0\ninsert x\n", [1, 3, 4]],
    ["", [1, 1, 2]],
    ["alignment\nkind edit\ndelete 18446744073709551615\nkeep 1\ninsert 5\n", [4]],
  ];
  for (const [text, lines] of cases) {
    assert.throws(() => Script.read(text), (e) => e.name === "GrammarError"
      && JSON.stringify(e.errors.map(([line]) => line)) === JSON.stringify(lines), JSON.stringify(text));
  }
  const relabelled = editScript(chars("kitten"), chars("sitting"), TOP).text().replace("kind edit", "kind diff");
  assert.throws(() => Script.read(relabelled), (e) => e.name === "GrammarError" && e.errors.length === 2);
});

test("ground.align.Script.check: a forged script is refused and a true one passes", () => {
  const [first, second] = [["a", "b", "c"], ["a", "x", "c", "d"]];
  assert.equal(editScript(first, second, TOP).check(first, second), undefined);
  // A true script that is not the least: delete all, insert all.
  assert.equal(new Script("diff", [["delete", 3], ["insert", 4]]).check(first, second), undefined);
  const forged = [
    [[["keep", 3], ["insert", 1]], "step 2 is `keep` over two unequal tokens, at 1 of the first sequence and 1 of the second"],
    [[["substitute", 3], ["insert", 1]], "step 1 is `substitute` over two equal tokens, at 0"],
    [[["delete", 1], ["insert", 2], ["keep", 2]], "step 4 is `keep` over two unequal tokens, at 1 of the first sequence and 2 of the second"],
    [[["keep", 1], ["substitute", 1], ["keep", 2], ["insert", 1]], "the sequences have 3 and 4"],
    [[["keep", 1], ["substitute", 1], ["keep", 1], ["delete", 1]], "the sequences have 3 and 4"],
  ];
  for (const [runs, reason] of forged) {
    assert.throws(() => new Script("edit", runs).check(first, second),
      (e) => refused("OutsideDomain", "a script")(e) && e.reason.includes(reason), reason);
  }
  assert.equal(new Script("edit", []).check([], []), undefined);
  assert.throws(() => new Script("edit", []).check(["a"], []), refused("OutsideDomain", "a script"));
  assert.throws(() => new Script("edit", [["keep", 1]]).check([1], [1]), refused("OutsideDomain"));
  assert.throws(() => new Script("edit", [["keep", 1]]).check("a", "a"), refused("OutsideDomain"));
});

test("ground.align: a table past the stated product is refused, and the product is a whole number inside 64 bits", () => {
  // One token against one token is four cells.
  assert.equal(editDistance(["a"], ["b"], 4), 1);
  assert.equal(commonLength(["a"], ["b"], 4), 0);
  assert.equal(errorRate(["a"], ["b"], 4), "1");
  assert.equal(editScript(["a"], ["b"], 4).cost, 1);
  assert.equal(diffScript(["a"], ["b"], 4n).cost, 2);
  const calls = [editDistance, commonLength, errorRate, editScript, diffScript];
  for (const call of calls) {
    for (const cells of [0, 3, 3n]) {
      assert.throws(() => call(["a"], ["b"], cells), (e) => refused("OutsideDomain", "an alignment")(e)
        && e.reason.includes(`4 cells, and the limit is ${cells}`), `${call.name} ${cells}`);
    }
    for (const cells of [-1, -1n, -(2n ** 127n), 4.5, "4", null, undefined, Number.MAX_SAFE_INTEGER + 1]) {
      assert.throws(() => call(["a"], ["b"], cells), refused("OutsideDomain"), `${call.name} ${cells}`);
    }
    for (const cells of [2n ** 64n, 2n ** 127n - 1n]) {
      assert.throws(() => call(["a"], ["b"], cells), refused("Overflow"), `${call.name} ${cells}`);
    }
    assert.throws(() => call([1], ["b"], 4), refused("OutsideDomain"));
    assert.throws(() => call("a", ["b"], 4), refused("OutsideDomain"));
  }
  assert.throws(() => commonLength([], [], 0), refused("OutsideDomain"));
  assert.equal(commonLength([], [], 1), 0);
  assert.deepEqual(editScript([], [], 1).runs, []);
  assert.equal(editDistance(["a"], [], 2), 1);
});

test("ground.align: a script stops at the ceiling of 67,108,864 cells and a value does not", () => {
  // 8,192 tokens a side make 8,193 x 8,193 = 67,125,249 cells, past the ceiling; 8,191 a side make exactly it.
  const long = Array.from({ length: 8192 }, () => "a");
  for (const call of [editScript, diffScript]) {
    assert.throws(() => call(long, long, TOP), (e) => refused("OutsideDomain", "an alignment")(e)
      && e.reason.includes(`67125249 cells, and the limit is ${CEILING}`));
  }
  const other = [...long.slice(0, -1), "b"];
  assert.equal(editDistance(long, other, TOP), 1);
  assert.equal(commonLength(long, other, TOP), 8191);
  const at = long.slice(0, 8191);
  const changed = [...at.slice(0, -1), "b"];
  const script = editScript(at, changed, CEILING);
  assert.deepEqual([script.runs, script.cost], [[["keep", 8190], ["substitute", 1]], 1]);
  assert.equal(script.check(at, changed), undefined);
  script.free();
  assert.throws(() => diffScript(at, at, CEILING - 1), refused("OutsideDomain"));
});

test("ground.align: a token with no UTF-8 form is refused, never taken for another", () => {
  // A lone surrogate has no UTF-8 form. Carried as it stands it would become U+FFFD, two different tokens would be
  // one, and a kept token over them would pass the check. So such a token is refused wherever tokens are taken.
  const lone = ["\ud800"];
  const other = ["\udfff"];
  const calls = [
    () => editDistance(lone, other, 4), () => editDistance(lone, ["\ufffd"], 4), () => commonLength(lone, other, 4),
    () => editScript(lone, other, 4), () => diffScript(other, lone, 4), () => errorRate(lone, other, 4),
    () => new Script("edit", [["keep", 1]]).check(lone, other),
    () => new Script("edit", [["keep", 1]]).check(["a\ud83d"], ["a\ud83d"]),
    () => new Script("edit", [["keep", 2]]).check(["a", "b"], ["a", "\ude00b"]),
  ];
  for (const call of calls) {
    assert.throws(call, (e) => refused("OutsideDomain", "tokens")(e) && e.reason.includes("lone surrogate"), String(call));
  }
  assert.throws(() => editDistance(["a", "b"], ["a", "\ude00"], 9), (e) => e.reason.startsWith("token 1 "));
  // Two surrogates that pair are one character, and a token as any other; so is U+FFFD itself.
  assert.equal(editDistance(["\ud83d\ude00"], ["\ud83d\ude01"], 4), 1);
  assert.equal(commonLength(["\ufffd", "\ud83d\ude00"], ["\ud83d\ude00"], 6), 1);
  assert.equal(new Script("edit", [["keep", 1]]).check(["\ud83d\ude00"], ["\ud83d\ude00"]), undefined);
});

test("ground.align.Script.check: a count past the platform's word is never cut to fit it", () => {
  // WebAssembly's word is 32 bits, and a count of 2^32 cut to it would be 0: a script of 2^32 kept tokens would then
  // pass against two empty sequences. A script's lengths are compared as whole numbers of 64 bits, so it is refused.
  const cases = [
    [[["keep", 2n ** 32n]], [], []],
    [[["keep", 2n ** 32n + 1n]], ["a"], ["a"]],
    [[["substitute", 2n ** 32n], ["keep", 1]], ["a"], ["a"]],
    [[["delete", 2n ** 32n], ["insert", 1]], [], ["a"]],
    [[["insert", 2n ** 32n], ["delete", 1]], ["a"], []],
    [[["delete", TOP]], [], []],
  ];
  for (const [runs, first, second] of cases) {
    const script = new Script("edit", runs);
    assert.throws(() => script.check(first, second), (e) => refused("OutsideDomain", "a script")(e)
      && e.reason.includes(`the sequences have ${first.length} and ${second.length}`), String(runs));
    script.free();
  }
});

test("ground.align: a table refused for its size copies no token into the module's memory", () => {
  // The module's memory never shrinks, so a refusal that first copied every token would leave it grown for good. The
  // case runs in a process of its own, so that no earlier test has grown the memory already.
  const child = `
    import { createRequire } from "node:module";
    import { dirname, join } from "node:path";
    import { pathToFileURL } from "node:url";
    import { ground } from "@fastwsp/fastwsp";
    const { commonLength, diffScript, editDistance, editScript, errorRate } = ground.align;
    const dir = dirname(createRequire(join(process.cwd(), "here.js")).resolve("@fastwsp/fastwsp/package.json"));
    const wasm = await (await import(pathToFileURL(join(dir, "pkg/fastwsp.js")).href)).default();
    const bytes = () => wasm.memory.buffer.byteLength;
    const many = Array.from({ length: 1_000_000 }, (_, i) => "token " + (i % 1000));
    editDistance(["a"], ["b"], 4);
    const before = bytes();
    const reasons = [];
    for (const call of [editDistance, editScript, errorRate, commonLength, diffScript]) {
      try { call(many, many, 0); reasons.push(call.name + " was not refused"); }
      catch (e) { reasons.push(e.name + ": " + e.reason); }
    }
    console.log(JSON.stringify({ grown: bytes() - before, reasons }));
  `;
  const out = execFileSync(process.execPath, ["--input-type=module", "-e", child],
    { cwd: dirname(fileURLToPath(import.meta.url)), encoding: "utf8" });
  const { grown, reasons } = JSON.parse(out);
  assert.equal(reasons.length, 5);
  for (const reason of reasons) {
    assert.ok(reason.startsWith("OutsideDomain: ") && reason.includes("1000002000001 cells")
      && reason.includes("limit is 0"), reason);
  }
  // A million tokens a side copied would be tens of megabytes; nothing copied leaves at most a page or two.
  assert.ok(grown <= 2 * 65536, `the module grew by ${grown} bytes`);
  // The same refusals, word for word, as with tokens that fit in memory: the core's own.
  assert.throws(() => editDistance(["a", "b"], ["c"], 5), (e) => refused("OutsideDomain")(e)
    && e.reason.includes("a table of 6 cells, and the limit is 5"));
});

// Algorithm X of Wagner & Fischer 1974 (pp. 171-172) as printed: the whole table D, a change costing change(x, y)
// and a deletion or an insertion 1.
function algorithmX(a, b, change) {
  const d = Array.from({ length: a.length + 1 }, (_, i) => Array.from({ length: b.length + 1 }, (_, j) => (i === 0 ? j : j === 0 ? i : 0)));
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      d[i][j] = Math.min(d[i - 1][j - 1] + change(a[i - 1], b[j - 1]), d[i - 1][j] + 1, d[i][j - 1] + 1);
    }
  }
  return d;
}

// Algorithm Y (p. 172) as printed, read forward as runs: a deletion where its test holds, else an insertion where its
// test holds, else the pair (i, j) printed, kept or changed; the rest touched by no line once i or j is 0.
function algorithmY(a, b, d) {
  let [i, j] = [a.length, b.length];
  const [back, pairs] = [[], []];
  while (i !== 0 && j !== 0) {
    if (d[i][j] === d[i - 1][j] + 1) {
      back.push("delete");
      i--;
    } else if (d[i][j] === d[i][j - 1] + 1) {
      back.push("insert");
      j--;
    } else {
      pairs.push([i, j]);
      back.push(a[i - 1] === b[j - 1] ? "keep" : "substitute");
      i--;
      j--;
    }
  }
  back.push(...Array(i).fill("delete"), ...Array(j).fill("insert"));
  const runs = [];
  for (const step of back.reverse()) {
    if (runs.length && runs.at(-1)[0] === step) runs.at(-1)[1]++;
    else runs.push([step, 1]);
  }
  return { runs, pairs: pairs.reverse() };
}

const unit = (x, y) => Number(x !== y);
const every = (letters, longest) => {
  const all = [[]];
  for (let from = 0; all.at(-1).length < longest;) {
    const until = all.length;
    for (let at = from; at < until; at++) for (const c of letters) all.push([...all[at], c]);
    from = until;
  }
  return all;
};

test("ground.align: Wagner and Fischer's trace (p. 169) and its split (p. 171)", () => {
  const [a, b] = [chars("xyzwtwxzx"), chars("ywxzxyxw")];
  // The lines (2, 1), (3, 4), (4, 5) and (6, 8): w changed to x, five positions of A deleted, four of B inserted.
  const trace = new Script("edit", [["delete", 1], ["keep", 1], ["insert", 2], ["keep", 1], ["substitute", 1],
    ["delete", 1], ["insert", 2], ["keep", 1], ["delete", 3]]);
  assert.equal(trace.check(a, b), undefined);
  assert.deepEqual([trace.cost, trace.substituted, trace.deleted, trace.inserted], [10, 1, 5, 4]);
  const first = new Script("edit", [["delete", 1], ["keep", 1], ["insert", 2]]);
  const second = new Script("edit", [["keep", 1], ["substitute", 1], ["delete", 1], ["insert", 2], ["keep", 1], ["delete", 3]]);
  assert.equal(first.check(a.slice(0, 2), b.slice(0, 3)), undefined);
  assert.equal(second.check(a.slice(2), b.slice(3)), undefined);
  assert.deepEqual([first.cost, second.cost, first.cost + second.cost], [3, 7, trace.cost]);
  // The paper draws a trace, not a least one: Algorithm X gives 6.
  assert.equal(algorithmX(a, b, unit)[9][8], 6);
  assert.deepEqual([editDistance(a, b, TOP), editScript(a, b, TOP).cost], [6, 6]);
});

test("ground.align: Algorithm Y (p. 172) reaches the least cost by another least script, and §5 (p. 173)", () => {
  const two = (x, y) => 2 * Number(x !== y);
  const all = every("ab", 4);
  assert.equal(all.length, 31);
  let parted = 0;
  for (const a of all) {
    for (const b of all) {
      const d = algorithmX(a, b, unit);
      const { runs, pairs } = algorithmY(a, b, d);
      const [paper, here] = [new Script("edit", runs), editScript(a, b, TOP)];
      assert.equal(paper.check(a, b), undefined);
      assert.deepEqual([paper.cost, here.cost, editDistance(a, b, TOP)], [d[a.length][b.length], d[a.length][b.length], d[a.length][b.length]]);
      assert.equal(paper.kept + paper.substituted, pairs.length);
      if (paper.text() !== here.text()) parted++;
      // §5: a change of two unequal symbols costs 2, and a least trace costs |A| + |B| - 2ρ.
      const lcs = algorithmX(a, b, two);
      const rho = commonLength(a, b, TOP);
      assert.equal(lcs[a.length][b.length], a.length + b.length - 2 * rho);
      assert.equal(diffScript(a, b, TOP).cost, lcs[a.length][b.length]);
      const common = algorithmY(a, b, lcs);
      assert.ok(common.pairs.every(([i, j]) => a[i - 1] === b[j - 1]) && common.pairs.length === rho);
    }
  }
  assert.ok(parted > 0);
  // A deletion is tried first by Algorithm Y, a kept token first here.
  assert.deepEqual(algorithmY(["a"], ["a", "a"], algorithmX(["a"], ["a", "a"], unit)), { runs: [["keep", 1], ["insert", 1]], pairs: [[1, 1]] });
  assert.equal(written(editScript(["a"], ["a", "a"], TOP)), "insert 1, keep 1");
});
