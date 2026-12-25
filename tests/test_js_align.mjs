// ground.align from Node, against the packed npm package: the fewest edits between two token sequences and the script
// that reaches them, the longest common subsequence and its script of deletions and insertions, the maximal runs two
// sequences share and the exact overlap of their windows, and every refusal.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { dirname } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { ground } from "@fastwsp/fastwsp";

const { Overlap, Script, SharedRuns, commonLength, commonRuns, diffScript, editDistance, editScript, errorRate, overlap } =
  ground.align;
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

// The examples of shared runs and of overlaps, as tests/test_align.py states them, computed apart from the library: the
// two sequences (characters, or words where they hold a space), the runs at each least length, and at each width the
// counts firstDistinct, secondDistinct, shared and pairs with the three ratios (null where refused).
const ROSE = "a rose is a rose is a rose";
const RUN_EXAMPLES = [
  ["ABCABBA", "CBABAC",
    { 1: [[0, 2, 2], [0, 4, 1], [1, 1, 1], [2, 0, 1], [2, 5, 1], [3, 2, 2], [3, 4, 1], [4, 1, 1], [5, 1, 2], [5, 3, 2]],
      2: [[0, 2, 2], [3, 2, 2], [5, 1, 2], [5, 3, 2]], 3: [] },
    { 1: [[3, 3, 3, 14], ["1", "1", "1"]], 2: [[5, 4, 2, 4], ["2/7", "2/5", "1/2"]], 3: [[5, 4, 0, 0], ["0", "0", "0"]] }],
  ["kitten", "sitting", { 1: [[1, 1, 3], [1, 4, 1], [2, 3, 1], [3, 2, 1], [5, 5, 1]], 2: [[1, 1, 3]], 4: [] },
    { 2: [[5, 6, 2, 2], ["2/9", "2/5", "1/3"]], 3: [[4, 5, 1, 1], ["1/8", "1/4", "1/5"]] }],
  ["the cat sat on the mat", "the cat sat down on a mat", { 1: [[0, 0, 3], [3, 4, 1], [4, 0, 1], [5, 6, 1]], 2: [[0, 0, 3]] },
    { 1: [[5, 7, 5, 6], ["5/7", "1", "5/7"]], 2: [[5, 6, 2, 2], ["2/9", "2/5", "1/3"]] }],
  ["", "", { 1: [] }, { 1: [[0, 0, 0, 0], [null, null, null]] }],
  ["", "abc", { 1: [] }, { 1: [[0, 3, 0, 0], ["0", null, "0"]] }],
  ["aaa", "aa", { 1: [[0, 0, 2], [0, 1, 1], [1, 0, 2], [2, 0, 1]], 2: [[0, 0, 2], [1, 0, 2]] },
    { 1: [[1, 1, 1, 6], ["1", "1", "1"]], 3: [[1, 0, 0, 0], ["0", "0", null]] }],
  [["ab", "c"], ["a", "bc"], { 1: [] }, { 1: [[2, 2, 0, 0], ["0", "0", "0"]] }],
  ["abcabc", "abc", { 1: [[0, 0, 3], [3, 0, 3]] }, { 2: [[3, 2, 2, 4], ["2/3", "2/3", "1"]] }],
  [ROSE, ROSE, { 4: [[0, 0, 8], [0, 3, 5], [3, 0, 5]] }, { 4: [[3, 3, 3, 9], ["1", "1", "1"]] }],
  [ROSE, "a rose is a rose", { 4: [[0, 0, 5], [3, 0, 5]] }, { 4: [[3, 2, 2, 4], ["2/3", "2/3", "1"]] }],
];
// The SHA-256 of the canonical texts, as Rust and Python give them: [first, second, least or width, digest].
const RUN_DIGESTS = [
  ["ABCABBA", "CBABAC", 2, "cc281142f11cf8af3c8db484ba9af4246061d5a09e7674c1bf9d64e72ae4a547"],
  ["ABCABBA", "CBABAC", 1, "871f9a7605edd8af66bdfe936788ab8df36c8a50c0f6a415920134db48d08844"],
  ["", "", 1, "9dcfdb75964d9f2f85a9f5388b130d809b5fe6f466c0cef0d04aab21438e3feb"],
  ["a b c d e f g", "x c d e f y", 4, "55b25ccf4ac43e6e351db4cf18033ff669c50735164a5844704c9c20c338f4af"],
];
const OVERLAP_DIGESTS = [
  ["ABCABBA", "CBABAC", 2, "bd6bae26ebd12e1c435d275d3531f89d3b752e0f29576920e02185113974b812"],
  ["kitten", "sitting", 2, "6abf5613e2f624c52f6ad540c36006f8653240abf4d903abfe26fe3a76007ffd"],
  ["", "", 1, "02e379cd40c368045b82473d70a2f83a5c232f2481324210e7c4ddbb6e2b8334"],
  [ROSE, ROSE, 4, "3953b014faecdb773313992cc88b533bf994cd6f81daa68f04caf008156ccf25"],
];
const tokens = (text) => (Array.isArray(text) ? text : text.includes(" ") ? text.split(" ") : chars(text));
const plainRuns = (a, b, least) => {
  const found = [];
  for (let i = 0; i < a.length; i++) {
    for (let j = 0; j < b.length; j++) {
      if (a[i] !== b[j] || (i > 0 && j > 0 && a[i - 1] === b[j - 1])) continue;
      let n = 0;
      while (i + n < a.length && j + n < b.length && a[i + n] === b[j + n]) n++;
      if (n >= least) found.push([i, j, n]);
    }
  }
  return found;
};
const plainCounts = (a, b, w) => {
  const windows = (s) => Array.from({ length: Math.max(s.length - w + 1, 0) }, (_, i) => JSON.stringify(s.slice(i, i + w)));
  const [x, y] = [windows(a), windows(b)];
  const [xs, ys] = [new Set(x), new Set(y)];
  return [xs.size, ys.size, [...xs].filter((v) => ys.has(v)).length, x.reduce((k, v) => k + y.filter((u) => u === v).length, 0)];
};

test("ground.align.commonRuns and overlap: the examples give their runs, counts and exact ratios", () => {
  for (const [first, second, runs, widths] of RUN_EXAMPLES) {
    const [a, b] = [tokens(first), tokens(second)];
    for (const [least, want] of Object.entries(runs)) {
      const found = commonRuns(a, b, Number(least), TOP);
      assert.deepEqual(found.runs, want, `${first} ${second} ${least}`);
      assert.ok(Object.isFrozen(found.runs) && found.runs.every(Object.isFrozen));
      assert.deepEqual([found.least, found.firstLen, found.secondLen, found.count], [Number(least), a.length, b.length, want.length]);
      assert.equal(found.longest, Math.max(0, ...want.map(([, , n]) => n)));
      assert.equal(found.check(a, b), undefined);
    }
    for (const [width, [counts, ratios]] of Object.entries(widths)) {
      const value = overlap(a, b, BigInt(width), TOP);
      assert.deepEqual([value.firstDistinct, value.secondDistinct, value.shared, value.pairs], counts);
      assert.equal(new Overlap(Number(width), a.length, b.length, ...counts).text(), value.text());
      for (const [call, want] of [["resemblance", ratios[0]], ["firstContained", ratios[1]], ["secondContained", ratios[2]]]) {
        if (want === null) assert.throws(() => value[call](), refused("OutsideDomain", "an overlap"));
        else assert.equal(value[call](), want);
      }
      assert.equal(value.check(a, b, TOP), undefined);
      for (let least = 1; least <= Number(width); least++) assert.equal(value.checkRuns(commonRuns(a, b, least, TOP)), undefined);
    }
  }
});

test("ground.align.SharedRuns and Overlap: the texts and digests are Rust's and Python's, and read back", () => {
  for (const [first, second, least, digest] of RUN_DIGESTS) {
    const found = commonRuns(tokens(first), tokens(second), least, TOP);
    assert.equal(found.digest(), digest);
    assert.deepEqual(found.bytes(), new TextEncoder().encode(found.text()));
    assert.equal(SharedRuns.read(found.text()).text(), found.text());
  }
  for (const [first, second, width, digest] of OVERLAP_DIGESTS) {
    const value = overlap(tokens(first), tokens(second), width, TOP);
    assert.equal(value.digest(), digest);
    assert.equal(Overlap.read(value.text()).digest(), digest);
  }
  assert.equal(commonRuns(chars("ABCABBA"), chars("CBABAC"), 2, TOP).text(),
    "shared-runs\nleast 2\nfirst 7\nsecond 6\nrun 0 2 2\nrun 3 2 2\nrun 5 1 2\nrun 5 3 2\n");
  assert.equal(overlap(ROSE.split(" "), ROSE.split(" "), 4, TOP).text(),
    "overlap\nwidth 4\nfirst 8\nsecond 8\nfirst-distinct 3\nsecond-distinct 3\nshared 3\npairs 9\n");
  assert.equal(overlap(ROSE.split(" "), ROSE.split(" "), 4, TOP).firstWindows, 5);
  assert.throws(() => SharedRuns.read("shared-runs\nleast 1\nfirst 3\nsecond 3\nrun 1 0 1\nrun 0 1 1\n"),
    (e) => e.name === "GrammarError" && JSON.stringify(e.errors.map(([line]) => line)) === "[6]");
  assert.throws(() => Overlap.read("overlap\nwidth 01\nfirst 1\nsecond 1\nfirst-distinct 1\nsecond-distinct 1\nshared 1\npairs 1\n"),
    (e) => e.name === "GrammarError" && JSON.stringify(e.errors.map(([line]) => line)) === "[2]");
});

test("ground.align.commonRuns and overlap: every pair of short sequences against the definitions and each other", () => {
  const all = every("ab", 4);
  for (const a of all) {
    for (const b of all) {
      const runs = [1, 2, 3].map((k) => commonRuns(a, b, k, TOP));
      runs.forEach((found, k) => assert.deepEqual(found.runs, plainRuns(a, b, k + 1), `${a} ${b} ${k + 1}`));
      for (const w of [1, 2, 3]) {
        const value = overlap(a, b, w, TOP);
        assert.deepEqual([value.firstDistinct, value.secondDistinct, value.shared, value.pairs], plainCounts(a, b, w));
        assert.equal(value.pairs, runs[0].windowPairs(w));
        assert.equal(value.checkRuns(runs[w - 1]), undefined);
        assert.equal(value.shared === 0, runs[w - 1].count === 0);
      }
    }
  }
});

test("ground.align.commonRuns and overlap: refused in order, by name and in their words", () => {
  const says = (name, operation, reason) => (e) => refused(name, operation)(e) && e.reason === reason;
  assert.throws(() => commonRuns(["a"], ["a"], 0, 0),
    says("OutsideDomain", "shared runs", "the least length is 0, and a shared run has at least 1 token"));
  assert.deepEqual(commonRuns(["a"], ["a"], 1, 4).runs, [[0, 0, 1]]);
  assert.throws(() => commonRuns(["a"], ["a"], 1, 3),
    says("OutsideDomain", "shared runs", "sequences of 1 and 1 tokens make a table of 4 cells, and the limit is 3"));
  assert.throws(() => commonRuns([], [], 1, 0),
    says("OutsideDomain", "shared runs", "sequences of 0 and 0 tokens make a table of 1 cell, and the limit is 0"));
  // The table is refused before a token is read, and the least length before the table.
  assert.throws(() => commonRuns([1], [1], 1, 3), refused("OutsideDomain", "shared runs"));
  assert.throws(() => commonRuns([1], [1], 0, 3), says("OutsideDomain", "shared runs", "the least length is 0, and a shared run has at least 1 token"));
  assert.equal(commonRuns(["a"], ["a"], TOP, TOP).count, 0);
  // Exactly the most runs, and one more: (ab)^1024 against (ac)^1024, then each with d at its end.
  const [first, second] = [Array.from({ length: 2048 }, (_, i) => (i % 2 ? "b" : "a")), Array.from({ length: 2048 }, (_, i) => (i % 2 ? "c" : "a"))];
  assert.equal(commonRuns(first, second, 1, TOP).count, 1048576);
  assert.throws(() => commonRuns([...first, "d"], [...second, "d"], 1, TOP), (e) => refused("OutsideDomain", "shared runs")(e)
    && e.reason === "the sequences share more than 1048576 runs of a length of at least 1, the most a value holds; a greater least length gives fewer");
  assert.throws(() => overlap(["a"], ["a"], 0, 9), says("OutsideDomain", "an overlap", "a window has at least 1 token, and the width is 0"));
  assert.equal(overlap(["a"], ["a"], 1, 2).shared, 1);
  assert.throws(() => overlap(["a"], ["a"], 1, 1),
    says("OutsideDomain", "an overlap", "the count of windows, 2, times the width, 1, is 2, and the limit is 1"));
  assert.throws(() => overlap([1], ["a"], 1, 1), says("OutsideDomain", "an overlap", "the count of windows, 2, times the width, 1, is 2, and the limit is 1"));
  assert.equal(overlap([], [], 1, 0).either, 0);
  assert.equal(overlap(["a", "b"], ["a"], TOP, 0).firstWindows, 0);
  // The most windows that are read, and one more, refused before a token is copied.
  const half = Array(2097152).fill("a");
  assert.throws(() => overlap(half, [...half, "a"], 1, TOP), says("OutsideDomain", "an overlap",
    "the count of windows of width 1 in the two sequences, 4194305, passes 4194304, the most that is read"));
  assert.throws(() => overlap(half, [...half, 1], 1, TOP), says("OutsideDomain", "an overlap",
    "the count of windows of width 1 in the two sequences, 4194305, passes 4194304, the most that is read"));
  const most = overlap(half, half, 1, TOP);
  assert.deepEqual([most.firstDistinct, most.shared, most.pairs, most.resemblance()], [1, 1, 2 ** 42, "1"]);
  for (const call of [(x) => commonRuns(["a"], ["a"], x, 9), (x) => commonRuns(["a"], ["a"], 1, x), (x) => overlap(["a"], ["a"], x, 9),
    (x) => overlap(["a"], ["a"], 1, x), (x) => new SharedRuns(x, 1, 1, []), (x) => new SharedRuns(1, 1, 1, [[0, 0, x]]),
    (x) => new Overlap(1, 1, 1, 1, 1, 1, x), (x) => new SharedRuns(1, 1, 1, []).windowPairs(x)]) {
    for (const bad of [-1, -1n, -(2n ** 127n), 1.5, "1", null, undefined, Number.MAX_SAFE_INTEGER + 1]) {
      assert.throws(() => call(bad), refused("OutsideDomain"), String(bad));
    }
    for (const bad of [2n ** 64n, 2n ** 127n - 1n]) assert.throws(() => call(bad), refused("Overflow"), String(bad));
  }
});

test("ground.align.SharedRuns and Overlap: held to their forms, counts past 2^32 and 2^53, and forgeries refused", () => {
  for (const [args, reason] of [
    [[2, 3, 3, [[0, 0, 1]]], "run 1 has a length of 1, less than the least length, 2"],
    [[1, 3, 3, [[2, 0, 2]]], "run 1 ends at 4 of the first sequence and 2 of the second, past the lengths of the sequences, 3 and 3"],
    [[1, 3, 3, [[1, 0, 1], [0, 1, 1]]], "run 2 does not come after run 1 in the order of the two positions"],
    [[1, 3, 3, [[0, 0, 1], [0, 0, 1]]], "run 2 does not come after run 1 in the order of the two positions"],
  ]) {
    assert.throws(() => new SharedRuns(...args), (e) => refused("OutsideDomain", "shared runs")(e) && e.reason === reason, reason);
  }
  for (const runs of [[[0, 0]], [[0, 0, 1, 1]], "run 0 0 1", [["0", 0, 1]]]) {
    assert.throws(() => new SharedRuns(1, 3, 3, runs), refused("OutsideDomain"), JSON.stringify(runs));
  }
  assert.throws(() => new SharedRuns(1, TOP, TOP, [[TOP, 0, 1]]), refused("Overflow", "a shared run's end"));
  // A 32-bit WebAssembly memory holds counts of 64 bits: past 2^32 and past 2^53, as numbers and then BigInts.
  const wide = new SharedRuns(1, 2 ** 40, 2 ** 40, [[2 ** 33, 0, 5], [2 ** 33, 7, 2 ** 32 + 1]]);
  assert.deepEqual([wide.count, wide.longest, wide.windowPairs(2)], [2, 2 ** 32 + 1, 2 ** 32 + 4]);
  const longest = new SharedRuns(1, TOP, TOP, [[0, 0, TOP]]);
  assert.deepEqual([longest.longest, longest.windowPairs(1), longest.windowPairs(TOP), longest.runs], [TOP, TOP, 1, [[0, 0, TOP]]]);
  assert.equal(SharedRuns.read(longest.text()).digest(), longest.digest());
  assert.throws(() => new SharedRuns(1, TOP, TOP, [[0, 0, TOP], [0, 1, TOP - 1n]]).windowPairs(1), refused("Overflow"));
  assert.throws(() => new SharedRuns(2, 5, 5, []).windowPairs(1), refused("OutsideDomain"));
  const top = new Overlap(1, TOP, TOP, TOP, TOP, TOP, TOP);
  assert.deepEqual([top.either, top.firstWindows, top.resemblance()], [TOP, TOP, "1"]);
  const past = new Overlap(1, 2 ** 33, 2 ** 33, 2 ** 32 + 1, 2 ** 32 + 1, 2 ** 32 + 1, 2 ** 34);
  assert.deepEqual([past.either, past.pairs, past.firstContained()], [2 ** 32 + 1, 2 ** 34, "1"]);
  assert.throws(() => new Overlap(1, TOP, TOP, TOP, TOP, 0, 0), refused("Overflow", "an overlap's counts"));
  assert.throws(() => new Overlap(1, 2, 2, 3, 1, 1, 1), (e) => refused("OutsideDomain")(e)
    && e.reason === "the first sequence's count of different windows, 3, passes its count of windows, 2");
  // A forged run of the paper's sequences is refused, and a true one taken out passes.
  const [a, b] = [chars("ABCABBA"), chars("CBABAC")];
  const truth = commonRuns(a, b, 1, TOP);
  truth.runs.forEach(([i, j, n], at) => {
    const rest = truth.runs.filter((_, k) => k !== at);
    for (const forged of [[i, j, n + 1], [i + 1, j, n], [i, j + 1, n]]) {
      const runs = [...rest, forged].sort(([p, q], [r, t]) => p - r || q - t);
      assert.throws(() => new SharedRuns(1, 7, 6, runs).check(a, b), refused("OutsideDomain"), JSON.stringify(forged));
    }
    assert.equal(new SharedRuns(1, 7, 6, rest).check(a, b), undefined);
  });
  assert.throws(() => new SharedRuns(1, 2, 2, [[1, 1, 1]]).check(["a", "b"], ["a", "b"]), (e) => refused("OutsideDomain")(e)
    && e.reason === "run 1, at 1 of the first sequence and 1 of the second, can be extended on the left");
  const value = overlap(a, b, 2, TOP);
  assert.throws(() => value.check(a, b, 241), (e) => refused("OutsideDomain")(e)
    && e.reason === "the count of windows, 11, squared and times the width, 2, is 242, and the limit is 241");
  assert.equal(value.check(a, b, 242), undefined);
  assert.throws(() => new Overlap(2, 7, 6, 5, 4, 1, 4).check(a, b, TOP), (e) => refused("OutsideDomain")(e)
    && e.reason === "the overlap's shared is 1, and a direct count gives 2");
  assert.throws(() => new Overlap(2, 7, 6, 5, 4, 2, 3).checkRuns(commonRuns(a, b, 2, TOP)), (e) => refused("OutsideDomain")(e)
    && e.reason === "the overlap's count of window pairs is 3, and the runs give 4");
  assert.throws(() => value.checkRuns(commonRuns(a, b, 3, TOP)), refused("OutsideDomain"));
  assert.throws(() => value.check([1], ["a"], TOP), refused("OutsideDomain"));
});

// Forged runs and forged counts over every pair of sequences of up to three tokens over three letters, each held to a
// rule written here from the definitions alone: a value the constructor takes is refused by its checker exactly where
// the rule finds it false, and true values pass.
const letters3 = (longest) => {
  const out = [[]];
  for (let at = 0; out[at].length < longest; at++) for (const c of "abc") out.push([...out[at], c]);
  return out;
};
const isMaximal = (a, b, [i, j, n]) => n >= 1 && i + n <= a.length && j + n <= b.length
  && Array.from({ length: n }, (_, k) => a[i + k] === b[j + k]).every(Boolean)
  && !(i > 0 && j > 0 && a[i - 1] === b[j - 1]) && !(i + n < a.length && j + n < b.length && a[i + n] === b[j + n]);
const inForm = (least, m, n, runs) => least >= 1 && runs.every(([i, j, l], k) => l >= least && i + l <= m && j + l <= n
  && (k === 0 || runs[k - 1][0] < i || (runs[k - 1][0] === i && runs[k - 1][1] < j)));
const ownCounts = (a, b, w) => {
  const win = (s) => (s.length < w ? [] : Array.from({ length: s.length - w + 1 }, (_, i) => s.slice(i, i + w).join("\u0000")));
  const [x, y] = [win(a), win(b)];
  const [xs, ys] = [new Set(x), new Set(y)];
  let pairs = 0;
  for (const u of x) for (const v of y) if (u === v) pairs++;
  return [xs.size, ys.size, [...xs].filter((u) => ys.has(u)).length, pairs];
};
const verdict = (call) => {
  try {
    call();
    return true;
  } catch (e) {
    assert.ok(e.name === "OutsideDomain" || e.name === "Overflow", e.name);
    return false;
  }
};

test("ground.align: forged runs and counts of every short pair refused where the definitions refuse them", () => {
  const tally = { forged: 0, control: 0, accepted: 0 };
  const all = letters3(3);
  for (const a of all) {
    for (const b of all) {
      const [m, n] = [a.length, b.length];
      const truth = commonRuns(a, b, 1, TOP).runs.map((run) => [...run]);
      truth.forEach(([i, j, l], k) => {
        const moved = [[i, j, l + 1], [i, j, l - 1], [i + 1, j + 1, l - 1], [i + 1, j, l], [i - 1, j, l], [i, j + 1, l],
          [i, j - 1, l]].filter((run) => run.every((x) => x >= 0));
        for (const run of moved) {
          const forged = [...truth.slice(0, k), run, ...truth.slice(k + 1)];
          const made = verdict(() => new SharedRuns(1, m, n, forged));
          assert.equal(made, inForm(1, m, n, forged), JSON.stringify([a, b, forged]));
          if (!made) continue;
          const holds = forged.every((r) => isMaximal(a, b, r));
          assert.equal(verdict(() => new SharedRuns(1, m, n, forged).check(a, b)), holds, JSON.stringify([a, b, forged]));
          assert.equal(holds, false);
          tally.forged++;
        }
        const rest = truth.filter((_, at) => at !== k);
        assert.equal(new SharedRuns(1, m, n, rest).check(a, b), undefined);
        tally.control++;
      });
      for (const [dm, dn] of [[1, 0], [0, 1]]) {
        assert.equal(verdict(() => new SharedRuns(1, m + dm, n + dn, truth).check(a, b)), false);
      }
      for (const w of [1, 2, 3]) {
        const counts = ownCounts(a, b, w);
        const value = overlap(a, b, w, TOP);
        assert.deepEqual([value.firstDistinct, value.secondDistinct, value.shared, value.pairs], counts);
        const seven = [w, m, n, ...counts];
        const changes = [];
        for (let at = 1; at < 7; at++) for (const step of [1, -1]) if (seven[at] + step >= 0) {
          changes.push(seven.map((x, k) => (k === at ? x + step : x)));
        }
        changes.push([w + 1, ...seven.slice(1)]);
        if (w > 1) changes.push([w - 1, ...seven.slice(1)]);
        for (const forged of changes) {
          let made;
          try {
            made = new Overlap(...forged);
          } catch (e) {
            assert.equal(e.name, "OutsideDomain", JSON.stringify(forged));
            continue;
          }
          const [fw, fm, fn] = forged;
          const right = fm === m && fn === n && JSON.stringify(ownCounts(a, b, fw)) === JSON.stringify(forged.slice(3));
          assert.equal(verdict(() => made.check(a, b, TOP)), right, JSON.stringify([a, b, forged]));
          const tie = fm === m && fn === n && ownCounts(a, b, fw)[3] === forged[6];
          assert.equal(verdict(() => made.checkRuns(commonRuns(a, b, 1, TOP))), tie, JSON.stringify([a, b, forged]));
          tally[right ? "accepted" : "forged"]++;
        }
        assert.equal(value.check(a, b, TOP), undefined);
        assert.equal(value.checkRuns(commonRuns(a, b, 1, TOP)), undefined);
      }
    }
  }
  assert.ok(tally.forged > 10000 && tally.control > 1000 && tally.accepted < tally.forged / 10, JSON.stringify(tally));
});

test("ground.align: a recount whose work passes the limit is refused before a token is compared", () => {
  const long = Array.from({ length: 2000 }, (_, i) => `t${i % 7}`);
  const value = overlap(long, long, 1, TOP);
  assert.throws(() => value.check(long, long, 15_999_999), (e) => refused("OutsideDomain", "an overlap")(e)
    && e.reason === "the count of windows, 4000, squared and times the width, 1, is 16000000, and the limit is 15999999");
});
