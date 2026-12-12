// The npm package from Node, installed from its packed tarball: every name it places exists, the README's example
// prints what it says, the same view digests as Rust and Python, exact numbers that never pass through a float,
// refusals that keep their names, and a run kept by Python read back here.
//
// tools/npm.sh packs the package, unpacks it beside a copy of this file and runs: node --test test_js.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import * as fastwsp from "@fastwsp/fastwsp";

const { errorNames, ground, host, know, law, make, measure, version } = fastwsp;

const { Task, score, view } = host.task;
const SEED = 20261204;
const NAMES = [["fuel", "load", "dist"], ["wait", "refuel", "deliver"]];
const table = make.data.fromRule("D5", SEED);
const ref = table.reference;
const hot = make.fault.plant(ref, "hot_unit", { unit: 3 });
const bias = make.fault.plant(ref, "output_bias", { row: 0 });
const tasks = {
  write: Task.write(table, NAMES, "arch 3-6-3-3 relu relu linear", 57, 10),
  repair: Task.repair(table, hot, 10, make.data.split(table, SEED, 16)),
  grow: Task.grow(table, ref, "arch 3-7-3-3 relu relu linear", 10),
  read: Task.read(table, ref),
  healthy: Task.healthy(table, ref, 10),
  choose: Task.choose(table, [hot, ref, bias], 0),
};

const refusal = (name, fields = {}) => (e) => {
  assert.ok(e instanceof Error);
  assert.equal(e.name, name);
  for (const [k, v] of Object.entries(fields)) assert.deepEqual(e[k], v);
  return true;
};

test("the version is the package's, and the errors are the crate's", () => {
  const pkg = createRequire(import.meta.url)("@fastwsp/fastwsp/package.json");
  assert.equal(version, pkg.version);
  assert.deepEqual(errorNames, ["GrammarError", "BudgetSpent", "ReportRead", "InexactRefused",
    "Overflow", "OutsideDomain"]);
});

test("every name the namespaces place is a function of the module", () => {
  assert.deepEqual(Object.keys(fastwsp).sort(),
    ["errorNames", "ground", "host", "know", "law", "make", "measure", "version"]);
  for (const stratum of ["ground", "law", "make", "know", "host"]) {
    for (const [module, names] of Object.entries(fastwsp[stratum])) {
      for (const [name, value] of Object.entries(names)) {
        assert.equal(typeof value, "function", `${stratum}.${module}.${name}`);
      }
    }
  }
});

test("the README's example prints what it says", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const readme = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/README.md"), "utf8");
  const blocks = readme.split("```js\n").slice(1).map((part) => part.split("```")[0]);
  assert.equal(blocks.length, 1);
  const lines = blocks[0].split("\n");
  const said = lines.filter((l) => l.startsWith("// ")).map((l) => l.slice(3));
  const file = join(here, "readme_example.mjs");
  writeFileSync(file, lines.filter((l) => !l.startsWith("// ")).join("\n"));
  const out = execFileSync(process.execPath, [file], { encoding: "utf8" });
  assert.deepEqual(out.trimEnd().split("\n"), said);
});

test("each view has the digest Rust and Python pin", () => {
  const digests = Object.fromEntries(Object.entries(tasks).map(([k, t]) => [k, t.digest()]));
  assert.deepEqual(digests, {
    write: "59dbc33865b9a90b077e5e3305c05e2301c7eafb3c90cbfa72dfdc9e4764ac21",
    repair: "50d8b3829a4d19b9e266f6831ecff8ee096edebdbbbeed2fd93fd6fc99d5ea13",
    grow: "6fafd38ba97a0b13377e11a330bdb8877aa6efcd7718213bd3c78bf7125a4c0e",
    read: "c629e931c9de3403f751cc54632df803e671c00b45bbf4dc2b857b358203156c",
    healthy: "66c6f11cde38f9c873a00e36b3c0b73286511f3cbf1e7ea1c6ddc5a3ba729817",
    choose: "c356fef6692863ffcf477b23bf4ff19cbd3ed0d06e6065ce0f9d0f5eefa09f24",
  });
  const write = tasks.write;
  assert.deepEqual([write.kind, write.problem], ["write", "P1"]);
  const head = "task 5\nwrite\ninputs 46\nx0 = fuel 0..7, x1 = load 0..7, x2 = dist 0..7\n";
  assert.equal(new TextDecoder().decode(write.bytes()).slice(0, head.length), head);
  assert.deepEqual(view(tasks.healthy).map(([k]) => k),
    ["task", "network", "unchanged-allowed", "budget", "find", "allowed", "forbidden"]);
});

test("a write view names each input and class its rule uses", () => {
  const d6 = make.data.fromRule("D6", 1);
  const t = Task.write(d6, [["x1", "x2"], ["no", "yes"]], "arch 2-6-1-2 relu relu linear", 29, 3);
  const v = Object.fromEntries(view(t));
  assert.equal(v.inputs, "x0 = x1 0..15, x1 = x2 0..15");
  assert.equal(v.outputs, "0 = no, 1 = yes");
});

test("scores are exact, and a bad answer is a refused score, never an error", () => {
  assert.deepEqual(score(tasks.write, String(ref)), ["1", 26, true]);
  assert.deepEqual(score(tasks.repair, String(ground.edit.diff(hot, ref))), ["1", "2/57", true]);
  assert.deepEqual(score(tasks.choose, 1), [true, true, "1/3"]);
  assert.deepEqual(score(tasks.choose, 0), [true, false, "1/3"]);
  assert.deepEqual(score(tasks.choose, 1n), [true, true, "1/3"]);
  assert.deepEqual(score(tasks.choose, 3), ["refused", ["no such candidate"]]);
  for (const a of [-1, true, 1.5, "1", null, undefined]) {
    assert.deepEqual(score(tasks.choose, a), ["refused", ["does not read"]], String(a));
  }
});

test("an exact number is a safe integer, a BigInt or a text, and any other number is refused", () => {
  assert.deepEqual(ground.net.forward(ref, [1, 2, 3]), ["1", "10", "0"]);
  assert.deepEqual(ground.net.forward(ref, ["1", "4/2", 3n]), ["1", "10", "0"]);
  assert.deepEqual(ground.net.forward(ref, [1, 2, 3], "float"), [1, 10, 0]);
  assert.equal(ground.net.decide(ref, ["0.5", 2, 3]), ground.net.decide(ref, ["1/2", 2, 3]));
  for (const x of [0.5, 2 ** 53, NaN, Infinity]) {
    assert.throws(() => ground.net.forward(ref, [x, 2, 3]), refusal("InexactRefused"), String(x));
  }
  assert.throws(() => ground.net.forward(ref, [true, 2, 3]), refusal("OutsideDomain",
    { operation: "an exact number", reason: "true is not a number, a BigInt or a text" }));
  const { lo, hi } = ground.net.forward(ref, [1, 2, 3], "interval", "1/1000")[0];
  assert.ok(lo <= 1 && 1 <= hi);
});

test("a count is a whole number of at least 0", () => {
  assert.equal(new ground.seed.Seed(7).draw("net.random", 0), 137845189797195496n);
  assert.equal(new ground.seed.Seed(7n).value, 7n);
  assert.throws(() => new ground.seed.Seed(-1), refusal("OutsideDomain", { reason: "-1 is below 0" }));
  assert.throws(() => new ground.seed.Seed(1.5), refusal("OutsideDomain", { reason: "1.5 is not a whole number" }));
  assert.throws(() => new ground.seed.Seed(2n ** 64n), refusal("Overflow"));
  assert.throws(() => host.protocol.order(7, 3, 4), refusal("OutsideDomain"));
  assert.deepEqual(host.protocol.order(7, 2, 2).map((o) => o.slice().sort()), [[0, 1], [0, 1]]);
});

test("a refusal keeps its name and fields", () => {
  assert.throws(() => ground.text.parse("arch 1-1 linear\nL1.W = [[x]]"),
    refusal("GrammarError", { errors: [[2, "not a statement"]] }));
  assert.throws(() => make.fault.plant(ref, "hot_unit", { row: 0 }),
    refusal("OutsideDomain", { reason: "hot_unit needs {unit}" }));
  assert.throws(() => make.fault.plant(ref, "hot_unit", { unit: 3, row: 0 }),
    refusal("OutsideDomain", { reason: "hot_unit takes {unit} and nothing else" }));
});

test("a network, its text and its plain layers read alike, and the gates never throw", () => {
  const text = String(ref);
  assert.ok(ground.text.parse(text).equals(ref));
  assert.equal(ground.text.render(ref), text);
  assert.equal(ground.text.length(ref), text.length);
  assert.deepEqual(ref.widths, [3, 6, 3, 3]);
  for (const c of [ref, text, ref.layers()]) assert.deepEqual(ground.gate.check(c, 3, 3, 1000), []);
  assert.deepEqual(ground.gate.check(ref, 3, 3, 5), ["size"]);
  for (const c of [{}, null, 5, [[1, 2]], "arch"]) assert.deepEqual(ground.gate.check(c, 3, 3, 1000), ["shape"]);
  assert.equal(ref.get(new ground.net.Address("L1", 3)), ref.layers()[0][1][3]);
});

test("an edit applies whole, given as a text or an Edit", () => {
  const e = ground.edit.diff(ref, hot);
  assert.equal(e.length, 2);
  assert.ok(ground.edit.apply(ref, e).equals(hot));
  assert.ok(ground.edit.apply(ref, String(e)).equals(hot));
  assert.ok(new ground.edit.Edit(String(e)).equals(e));
  assert.equal(make.fault.isInvisible(hot, ref), false);
  assert.equal(make.fault.isInvisible(make.fault.plant(ref, "swapped_outputs", { rows: [0, 1] }), ref), true);
});

// A P5 run on D3 (seed 1, budget 3, two repeats, run seed 7), kept by fastwsp in Python with Record.bytes().
const KEPT = `record 3
run
seed 1
7
before 1
0
order 3
1 0
order 3
0 1
call 1
0
repeat 1
0
slot 1
0
position 1
0
arm 1
b
view 64
b41606a8a854328e6c9c98f9ff454554c05b32eb0e34f56f3f67211a33f090b0
answer 64
2fd808604470216675e095367e3fc392e348f48a5022bc8996dd0826857ca107
spent 1
0
call 1
1
repeat 1
0
slot 1
1
position 1
1
arm 1
a
view 64
b41606a8a854328e6c9c98f9ff454554c05b32eb0e34f56f3f67211a33f090b0
answer 1
-
spent 1
0
call 1
2
repeat 1
1
slot 1
0
position 1
2
arm 1
a
view 64
b41606a8a854328e6c9c98f9ff454554c05b32eb0e34f56f3f67211a33f090b0
answer 1
-
spent 1
0
call 1
3
repeat 1
1
slot 1
1
position 1
3
arm 1
b
view 64
b41606a8a854328e6c9c98f9ff454554c05b32eb0e34f56f3f67211a33f090b0
answer 64
2fd808604470216675e095367e3fc392e348f48a5022bc8996dd0826857ca107
spent 1
0
judgement 1
a
kind 7
verdict
tag 7
success
judgement 1
b
kind 7
verdict
tag 6
failed
unmet 9
unchanged
reason 34
2 of 2 repeats changed the network
`;

test("a run kept by Python reads back here as the same run", () => {
  const bytes = new TextEncoder().encode(KEPT);
  const rec = host.protocol.Record.read(bytes);
  assert.equal(rec.digest(), "bf6e705f37114b63d4b67dbe667628368855facbe31a82fab4f3a4f0451cd8f3");
  assert.deepEqual(rec.bytes(), bytes);
  assert.deepEqual([rec.seed, rec.before, rec.order], [7n, 0n, [[1, 0], [0, 1]]]);
  assert.deepEqual(rec.judgements, [
    ["a", ["success", [], null]],
    ["b", ["failed", [["unchanged", "2 of 2 repeats changed the network"]], null]],
  ]);
  assert.deepEqual(host.protocol.replay(rec, host.protocol.Record.read(rec.bytes())), ["yes", 4]);
  assert.throws(() => host.protocol.Record.read(new TextEncoder().encode("not a record")), refusal("OutsideDomain"));
});

test("support counts each part where it lies, the part aimed at first", () => {
  const net = ground.text.parse("arch 2-1 linear\nL1.W[:, :] = [10, 1]");
  const aim = [[[0, 0], 0], [[0, 0], 1], [[1, 2], 0]];
  const [places, reached] = law.table.support(net, [[0, 1], [0, 1, 2]],
    [aim, [[[0, 1], 0]], [[[1, 2], 1], [[1, 0], 0]]]);
  assert.deepEqual(places.map(([x]) => x),
    [["0", "0"], ["0", "1"], ["0", "2"], ["1", "0"], ["1", "1"], ["1", "2"]]);
  assert.deepEqual(places.map(([, y]) => y), [["0"], ["1"], ["2"], ["10"], ["11"], ["12"]]);
  assert.deepEqual(places.map(([, , c]) => c),
    [[2, 0, 0], [0, 1, 0], [0, 0, 0], [0, 0, 1], [0, 0, 0], [1, 0, 1]]);
  assert.equal(reached, "1/3");
  const s = make.data.split(table, SEED, 16);
  const [all] = law.table.support(ref, table.domain, [s.aim, s.select, s.report]);
  assert.equal(all.length, 512);
  assert.deepEqual([0, 1, 2].map((k) => all.reduce((n, [, , c]) => n + c[k], 0)),
    [s.aim.length, s.select.length, s.report.length]);
  assert.throws(() => law.table.support(net, [[0, 1], [0, 1, 2]], [[], [[[1, 1], 0], [[0, 7], 1]]]),
    refusal("OutsideDomain", { operation: "a support",
      reason: "point 1 of part 1 has 7 at input 1, which the domain does not list" }));
  assert.throws(() => law.table.support(net, [[0, 1], [0, 1, 2]], [[[0, 1]]]),
    refusal("OutsideDomain", { operation: "a support" }));
});

test("a silent input comes last, and an unheard input goes again", () => {
  const grown = make.grow.addSilentInput(ref);
  assert.deepEqual(grown.widths, [4, ...ref.widths.slice(1)]);
  assert.deepEqual(ground.net.forward(grown, [1, 2, 3, 7]), ground.net.forward(ref, [1, 2, 3]));
  assert.ok(know.shrink.dropUnheardInput(grown, 3).equals(ref));
  assert.throws(() => know.shrink.dropUnheardInput(ref, 3),
    refusal("OutsideDomain", { operation: "an unheard input",
      reason: "the network reads 3 inputs; there is no input 3" }));
});

test("a decision abstains within its margin, and answers as decide does when it answers", () => {
  const d1 = ground.text.parse("arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n" +
    "L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]");
  for (const mode of ["exact", "float"]) {
    assert.deepEqual(["0", "1/4", "1/2"].map((m) => ground.net.decideOrAbstain(d1, ["41/4"], m, mode)),
      [0, 0, null]);
    assert.equal(ground.net.decideOrAbstain(d1, ["21/2"], 0, mode), null);
    assert.equal(ground.net.decideOrAbstain(d1, ["43/4"], "1/4", mode), ground.net.decide(d1, ["43/4"]));
  }
  assert.throws(() => ground.net.decideOrAbstain(d1, [1], "-1/2"),
    refusal("OutsideDomain", { operation: "a decision that may abstain",
      reason: "a margin of -1/2; a margin is at least 0" }));
});

test("a classifier that may abstain is counted, and two are compared item by item", () => {
  assert.deepEqual(measure.stat.selective([0, 1, null, 2, null], [0, 0, 1, 2, 2]),
    { right: 2, wrong: 1, asked: 2, coverage: "3/5", risk: "1/3" });
  assert.equal(measure.stat.selective([null], [0]).risk, null);
  assert.deepEqual(measure.stat.selectivePaired([0, null, 1, null, 0], [null, 1, 1, null, 1], [0, 0, 1, 1, 1]),
    [2, 1]);
  assert.throws(() => measure.stat.selective([0], [0, 1]),
    refusal("OutsideDomain", { operation: "a selective count",
      reason: "1 answer for 2 keys; each item has one of each" }));
});

test("a classifier that may abstain keeps its lean, and nothing is counted apart from it", () => {
  const { Reply, SelectiveLean, SelectiveLeanFold, reply, selective, selectiveLean, selectiveLeanPaired } =
    measure.stat;
  const d1 = ground.text.parse("arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n" +
    "L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]");
  const tied = reply(d1, ["21/2"], "1/4");
  assert.deepEqual([tied.form, tied.choice, tied.tie], ["ask", 0, true]);
  assert.equal(reply(d1, ["41/4"], "1/4", "float").choice, 0);
  const mixed = [new Reply("answer", 0), new Reply("answer", 1), new Reply("ask", 2), tied, new Reply("ask"),
    new Reply("nothing"), { form: "answer", choice: 2 }, new Reply("nothing"), new Reply("ask", 1)];
  const key = [0, 0, 2, 1, 1, 2, 2, 0, 1];
  const s = selectiveLean(mixed, key);
  assert.ok(s instanceof SelectiveLean);
  assert.deepEqual([s.right, s.wrong, s.asked, s.nothing], [2, 1, 4, 2]);
  assert.deepEqual([s.askedWithLean, s.askedWithoutLean, s.askedOnTie, s.askedLeanRight], [3, 1, 1, 2]);
  assert.deepEqual([s.topRight, s.topOf, s.coverage, s.risk], [4, 6, "3/7", "1/3"]);
  const g3 = selective([0, 1, null, null, null, 2, null], [0, 0, 2, 1, 1, 2, 1]);
  assert.deepEqual([s.right, s.wrong, s.asked, s.coverage, s.risk], [g3.right, g3.wrong, g3.asked, g3.coverage, g3.risk]);
  const [a, b] = [new SelectiveLeanFold(), new SelectiveLeanFold()];
  mixed.forEach((r, i) => (i < 4 ? a : b).add(r, key[i]));
  a.merge(b);
  assert.deepEqual([a.items, a.result().topRight, a.result().coverage], [9, 4, "3/7"]);
  const p = selectiveLeanPaired([new Reply("answer", 0), new Reply("nothing")], [new Reply("nothing"), new Reply("answer", 1)],
    [0, 1], "right-asked-wrong");
  assert.deepEqual([p.wins, p.losses, p.items, p.winsWithNothing, p.lossesWithNothing, p.itemsWithNothing],
    [1, 1, 2, 1, 1, 2]);
  assert.throws(() => new Reply("ask", null, true),
    refusal("OutsideDomain", { operation: "a reply", reason: "only an ask that leans can lean on a tie" }));
  assert.throws(() => selectiveLeanPaired([], [], [], "best"),
    refusal("OutsideDomain", { operation: "a pair order",
      reason: '"best" is no pair order; the orders are right-asked-wrong and right-or-not' }));
});

test("an observed table has its ceiling and conflicts, and a given report part is kept apart", () => {
  const points = [[[0], 0], [[1], 1], [[0], 0], [[2], 1], [[0], 1], [[1], 0]];
  const o = make.data.fromPoints([[0, 1, 2, 3]], ["no", "yes"], points);
  assert.ok(o instanceof make.data.Observed);
  assert.equal(o.ceiling, "2/3");
  assert.deepEqual(o.conflicts, [["0"], ["1"]]);
  assert.equal(o.table.name, "observed");
  assert.deepEqual([0, 1, 2, 3].map((x) => ground.net.decide(o.table.reference, [x])), [0, 0, 1, 0]);
  assert.throws(() => make.data.fromPoints([[0, 1]], ["no", "yes"], [[[1], 2]]),
    refusal("OutsideDomain", { operation: "an observed table",
      reason: "point 0 has class 2, and the classes run from 0 to 1" }));
  const twice = [];
  for (let x = 0; x < 64; x++) {
    const y = Number(x >= 32);
    twice.push([[x], y], [[x], x % 8 === 0 ? 1 - y : y]);
  }
  const t = make.data.fromPoints([[...Array(64).keys()]], ["no", "yes"], twice).table;
  const s = make.data.split(t, SEED, 16);
  assert.deepEqual([s.aim.length, s.select.length, s.report.length], [64, 32, 32]);
  const report = [...Array(16).keys()].map((k) => [[48 + k], 1]);
  const g = make.data.splitGiven(t, report, SEED);
  assert.ok(g instanceof make.data.SplitGiven);
  assert.deepEqual([g.split.aim.length, g.split.select.length, g.split.report.length], [84, 44, 16]);
  assert.deepEqual(g.shared, report.map(([x]) => [String(x[0])]));
  assert.throws(() => make.data.splitGiven(t, [], SEED, 1),
    refusal("OutsideDomain", { operation: "a split with a given report part",
      reason: "the given report part has no points" }));
});
