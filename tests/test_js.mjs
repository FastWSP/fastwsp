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
import { fileURLToPath, pathToFileURL } from "node:url";
import * as fastwsp from "@fastwsp/fastwsp";

const { errorNames, ground, host, know, law, make, measure, registry, search, version } = fastwsp;

const { Task } = host.task;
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
    ["errorNames", "ground", "host", "know", "law", "make", "measure", "registry", "search", "version"]);
  for (const stratum of ["ground", "law", "make", "know", "measure", "search", "host"]) {
    for (const [module, names] of Object.entries(fastwsp[stratum])) {
      for (const [name, value] of Object.entries(names)) {
        assert.equal(typeof value, "function", `${stratum}.${module}.${name}`);
      }
    }
  }
  for (const [name, value] of Object.entries(fastwsp.registry)) {
    assert.equal(typeof value, "function", `registry.${name}`);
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
  assert.deepEqual(tasks.healthy.view().map(([k]) => k),
    ["task", "network", "unchanged-allowed", "budget", "find", "allowed", "forbidden"]);
});

test("a write view names each input and class its rule uses", () => {
  const d6 = make.data.fromRule("D6", 1);
  const t = Task.write(d6, [["x1", "x2"], ["no", "yes"]], "arch 2-6-1-2 relu relu linear", 29, 3);
  const v = Object.fromEntries(t.view());
  assert.equal(v.inputs, "x0 = x1 0..15, x1 = x2 0..15");
  assert.equal(v.outputs, "0 = no, 1 = yes");
});

test("scores are exact, and a bad answer is a refused score, never an error", () => {
  assert.deepEqual(tasks.write.score(String(ref)), ["1", 26, true]);
  assert.deepEqual(tasks.repair.score(String(ground.edit.diff(hot, ref))), ["1", "2/57", true]);
  assert.deepEqual(tasks.choose.score(1), [true, true, "1/3"]);
  assert.deepEqual(tasks.choose.score(0), [true, false, "1/3"]);
  assert.deepEqual(tasks.choose.score(1n), [true, true, "1/3"]);
  assert.deepEqual(tasks.choose.score(3), ["refused", ["no such candidate"]]);
  for (const a of [-1, true, 1.5, "1", null, undefined]) {
    assert.deepEqual(tasks.choose.score(a), ["refused", ["does not read"]], String(a));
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
  // Each layer multiplies by 2^125: eight reach 2^1000, inside the doubles; a ninth leaves them.
  const chain = (layers) => ground.text.parse(`arch ${Array(layers + 1).fill(1).join("-")} ` +
    `${Array(layers).fill("relu").join(" ")}\n` +
    Array.from({ length: layers }, (_, k) => `L${k + 1}.W[:, :] = [${2n ** 125n}]`).join("\n"));
  const [y] = ground.net.forward(chain(8), [1], "interval", 0);
  assert.ok(y.lo <= 2 ** 1000 && 2 ** 1000 <= y.hi && y.hi < 2 ** 1001);
  assert.throws(() => ground.net.forward(chain(9), [1], "interval", 0),
    refusal("Overflow", { operation: "interval multiplication" }));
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

const textDigest = (net) => measure.ledger.sha256(new TextEncoder().encode(String(net)));

test("a Rational is exact, reduced and refuses what Python's refuses, and reads as an exact number anywhere", () => {
  const { Rational } = ground.num;
  const r = new Rational(6, -8);
  assert.deepEqual([String(r), r.numerator, r.denominator], ["-3/4", "-3", "4"]);
  assert.deepEqual([String(Rational.parse("-2.5")), String(new Rational(1n, 3n))], ["-5/2", "1/3"]);
  assert.deepEqual([r.add("1/4"), r.sub(1), r.mul(r), r.div("3/2"), r.neg(), r.abs()].map(String),
    ["-1/2", "-7/4", "9/16", "-1/2", "3/4", "3/4"]);
  assert.deepEqual([new Rational(5, 2).round(), new Rational(7, 2).round(), new Rational(-5, 2).round()], ["2", "4", "-2"]);
  assert.deepEqual([String(Rational.parse("3.14159").round(2)), String(new Rational(1234).round(-1))], ["157/50", "1230"]);
  assert.deepEqual([r.compare("-1/2"), r.compare(r), r.compare(-1), r.equals(new Rational(-3, 4)), r.toNumber()],
    [-1, 0, 1, true, -0.75]);
  assert.deepEqual(ground.net.forward(ref, [new Rational(1), new Rational(4, 2), 3]), ["1", "10", "0"]);
  assert.throws(() => new Rational(1, 0), refusal("OutsideDomain", { operation: "a rational",
    reason: "the denominator is zero" }));
  assert.throws(() => new Rational(2n ** 126n).mul(4), refusal("Overflow", { operation: "rational multiplication" }));
  assert.throws(() => Rational.parse("1/x"), refusal("GrammarError", { errors: [[1, "\"1/x\" is not a rational number"]] }));
  assert.throws(() => new Rational(1).div(0), refusal("OutsideDomain", { operation: "rational division",
    reason: "division by zero" }));
  assert.throws(() => ground.net.forward(ref, [{}, 2, 3]), refusal("OutsideDomain",
    { operation: "an exact number", reason: "an object is not a number, a BigInt or a text" }));
});

test("an Interval of doubles holds its exact value, as Python's does", () => {
  const { Interval } = ground.num;
  const a = new Interval(1, 2);
  assert.deepEqual([a.lo, a.hi, a.contains("3/2"), a.contains(3), String(a)], [1, 2, true, false, "[1e0, 2e0]"]);
  const third = Interval.of("1/3");
  assert.deepEqual([third.lo, third.hi, third.contains("1/3")], [0.3333333333333333, 0.33333333333333337, true]);
  assert.equal(String(third), "[3.333333333333333e-1, 3.3333333333333337e-1]");
  const near = Interval.around(1, "1/1000");
  assert.deepEqual([near.lo, near.hi, Interval.of(3).lo, Interval.of(3).hi], [0.999, 1.0010000000000001, 3, 3]);
  assert.ok(a.equals(new Interval(1, 2)) && !a.equals(new Interval(1, 3)));
  for (const [lo, hi, shown] of [[2, 1, "[2, 1]"], [NaN, 1, "[NaN, 1]"]]) {
    assert.throws(() => new Interval(lo, hi), refusal("OutsideDomain", { operation: "an interval",
      reason: `${shown} is not a finite interval with lo ≤ hi` }));
  }
});

test("Selective is the type of the record selective and its fold give, field for field", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const types = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/pkg/fastwsp.d.ts"), "utf8");
  const declared = types.match(/export type Selective = \{([^}]*)\}/);
  assert.ok(declared, "pkg/fastwsp.d.ts declares the type Selective");
  const fields = [...declared[1].matchAll(/(\w+):/g)].map((f) => f[1]);
  assert.deepEqual(fields, ["right", "wrong", "asked", "coverage", "risk"]);
  const counted = measure.stat.selective([0, 1, null, 2, null], [0, 0, 1, 2, 2]);
  const fold = new measure.stat.SelectiveFold();
  fold.addAll([0, 1, null, 2, null], [0, 0, 1, 2, 2]);
  assert.deepEqual([Object.keys(counted), Object.keys(fold.result())], [fields, fields]);
  assert.match(types, /export function stat_selective\([^)]*\): Selective;/);
  const index = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/js/index.d.ts"), "utf8");
  assert.match(index, /namespace stat \{[^}]*type Selective = m\.Selective;/);
});

test("a projection, the spot check and the float error bound are Python's", () => {
  assert.ok(ref instanceof ground.net.Network);
  const e = ground.edit.projectOut(ref, "L1", [1, 1, 0, 0, 0, 0], [0, 1]);
  assert.deepEqual([String(e), e.length], ["L1.W[:, 0] = [0, 0, 0, 0, 1, 1]", 1]);
  assert.deepEqual(ground.edit.apply(ref, e).weights("L1").slice(0, 8), ["0", "0", "0", "0", "0", "0", "0", "1"]);
  assert.throws(() => ground.edit.projectOut(ref, "L1", [0, 0, 0, 0, 0, 0], [0]), refusal("OutsideDomain",
    { operation: "the projection edit", reason: "d is zero, so it names no direction" }));
  const wrong = ground.gate.spotCheck(hot, table.points);
  assert.deepEqual([wrong.length, wrong.slice(0, 3)], [288, [144, 145, 146]]);
  assert.deepEqual(ground.gate.spotCheck(ref, table.points), []);
  assert.deepEqual(ground.gate.spotCheck(ref, [[[0, 2, 5], [1, 10, 0]], [[0, 2, 5], [1, 10, 1]]]), [1]);
  assert.equal(ground.num.floatError(ref, table.domain), 0);
  assert.equal(ground.num.floatError(ground.text.parse("arch 1-1 linear\nL1.W[:, :] = [1/3]\nL1.b[:] = [1/10]"),
    [[0, 1, 3]]), 3.053113317719185e-16);
  assert.throws(() => ground.num.floatError(ground.text.parse("arch 1-1 tanh\nL1.W[:, :] = [1]\nL1.b[:] = [0]"), [[0]]),
    refusal("OutsideDomain", { operation: "the float error bound",
      reason: "the crate's tanh has no proven error bound yet" }));
});

test("the counts are Python's, and a u128 count is its decimal text, past a safe integer too", () => {
  const { compiledSize, editShare, editSize, params, roundingShift, signature } = law.count;
  assert.equal(params([3, 6, 3, 3]), "57");
  assert.equal(params(ref), "57");
  assert.equal(params([2 ** 30, 2 ** 30, 2 ** 30]), "2305843011361177600");
  assert.equal(editSize(ref, hot), 2);
  assert.equal(editShare(3, 12n), "1/4");
  assert.deepEqual(signature(ref), ["31/57", 7]);
  assert.deepEqual([compiledSize(3, 2, 4, 3), compiledSize(3, 2, 4, 3, "layered")], ["51", "71"]);
  assert.equal(roundingShift(["1/2", -3], 2), "9/400");
  assert.throws(() => params([3]), refusal("OutsideDomain", { operation: "the parameter count",
    reason: "1 widths: a network needs an input width and at least one layer" }));
  assert.throws(() => params([3, 0]), refusal("OutsideDomain", { operation: "a width" }));
});

test("a u128 goes in as the decimal text it comes out as, wherever one goes in", () => {
  const { editShare, params } = law.count;
  const big = params([2 ** 30, 2 ** 30, 2 ** 30]);
  assert.equal(editShare("3", "12"), "1/4");
  assert.equal(editShare(big, big), "1");
  assert.deepEqual([ground.gate.check(ref, 3, 3, params(ref)), ground.gate.check(ref, 3, 3, "56")], [[], ["size"]]);
  const parts = make.data.split(table, SEED, 16);
  const { Budget, Host } = measure.oracle;
  const wide = new Host(table, parts, new Budget(0), { maxParams: big });
  assert.equal(wide.maxParams, big);
  assert.equal(new Host(table, parts, new Budget(0), { maxParams: wide.maxParams }).maxParams, big);
  const once = Task.write(table, NAMES, "arch 3-6-3-3 relu relu linear", 57, 0);
  assert.ok(new host.socket.Session("once", once, table, parts, new Budget(0), { maxParams: "12" }));
  const { Evidence, SuccessRule, judge } = measure.stat;
  const p1 = new SuccessRule("P1", { "size-limit": 57 });
  for (const used of [26, 58]) {
    assert.deepEqual(judge(p1, Evidence.write(1, String(used)), p1.digest()), judge(p1, Evidence.write(1, used), p1.digest()));
  }
  const p4 = new SuccessRule("P4", { "size-factor": 1, "rule-size": 4 });
  assert.deepEqual(judge(p4, Evidence.read(1, "3", true), p4.digest()), judge(p4, Evidence.read(1, 3, true), p4.digest()));
  assert.throws(() => editShare("1.5", 2), refusal("OutsideDomain"));
  assert.throws(() => editShare("-1", 2), refusal("OutsideDomain"));
  assert.throws(() => editShare(" 3", 4), refusal("OutsideDomain"));
  assert.throws(() => editShare((2n ** 128n).toString(), 1), refusal("Overflow"));
});

test("a u128 goes in as a BigInt up to 2^128 - 1, as its decimal text does", () => {
  const { editShare } = law.count;
  const most = 2n ** 128n - 1n;
  const parts = make.data.split(table, SEED, 16);
  const { Budget, Host } = measure.oracle;
  for (const v of [2n ** 127n, most]) {
    assert.equal(new Host(table, parts, new Budget(0), { maxParams: v }).maxParams, String(v));
    assert.deepEqual(ground.gate.check(ref, 3, 3, v), ground.gate.check(ref, 3, 3, String(v)));
    // Read, the share itself is past a rational's 128 bits, as it is from the text.
    for (const w of [v, String(v)]) {
      assert.throws(() => editShare(w, w), refusal("Overflow", { operation: "the edit share" }));
    }
  }
  assert.throws(() => editShare(2n ** 128n, 1), refusal("Overflow", { operation: "a count" }));
  assert.throws(() => editShare(-1n, 1), refusal("OutsideDomain"));
  assert.throws(() => editShare(-(2n ** 200n), 1), refusal("OutsideDomain"));
});

test("a table gives its rules as a rule list gives them, and null when it is not a rule list", () => {
  assert.deepEqual(table.rules, [[[[["1", "0", "0"], "<", "2"]], 1],
    [[[["0", "1", "0"], ">=", "1"], [["1", "0", "-1"], ">=", "1"]], 2], [[[["0", "1", "0"], ">=", "1"]], 1]]);
  assert.deepEqual(make.data.fromRule("D3", SEED).rules.length, 1);
  for (const name of ["D4", "D8"]) assert.equal(make.data.fromRule(name, SEED).rules, null);
});

test("a unit holding the least i128 is reduced exactly, or refused as an overflow", () => {
  // Seed 0 draws the row (-2^127, -1), gcd 1, left as it is (a release build once trapped on it); seed 2 draws
  // (-2^127, -2^127), whose gcd 2^127 no 128-bit number holds.
  const least = -(2n ** 127n);
  const coprime = ground.net.Network.random([1, 1, 1], 0, [least, -1n], [1n]);
  assert.deepEqual(coprime.weights("L1"), [least.toString(), "-1"]);
  assert.ok(law.sym.canonical(coprime).equals(coprime));
  const both = ground.net.Network.random([1, 1, 1], 2, [least, -1n], [1n]);
  assert.throws(() => law.sym.canonical(both), refusal("Overflow", { operation: "the canonical form" }));
});

test("XOR is parity of two, a diff applies to the other network, and each move alone keeps the canonical form", () => {
  const { build } = make;
  assert.ok(build.xor().equals(build.parity(2)));
  assert.ok(build.compileSymmetric([0, 1, 0]).equals(build.xor()));
  assert.ok(!build.parity(2).equals(build.parity(3)));
  for (let s = 0; s < 40; s++) {
    const widths = s % 2 === 0 ? [3, 4, 2] : [2, 5, 3, 1];
    const [a, b] = [ground.net.Network.random(widths, 2 * s), ground.net.Network.random(widths, 2 * s + 1)];
    assert.ok(ground.edit.apply(a, String(ground.edit.diff(a, b))).equals(b), `seed ${s}`);
    assert.ok(ground.edit.apply(b, ground.edit.diff(b, a)).equals(a), `seed ${s}`);
    assert.ok(ground.edit.apply(a, ground.edit.diff(a, a)).equals(a));
  }
  const c = law.sym.canonical(ref);
  for (const [layer, width] of [["L1", 6], ["L2", 3]]) {
    for (let unit = 1; unit < width; unit++) {
      const order = [...Array(width).keys()];
      [order[0], order[unit]] = [unit, 0];
      assert.ok(law.sym.canonical(law.sym.permute(ref, layer, order)).equals(c), `${layer} ${order}`);
      for (const factor of ["1/3", "7/2", "1/1000"]) {
        assert.ok(law.sym.canonical(law.sym.rescale(ref, layer, unit, factor)).equals(c), `${layer} ${unit} ${factor}`);
      }
    }
  }
  assert.throws(() => law.sym.rescale(ref, "L1", 1, 2n ** 127n - 1n),
    refusal("Overflow", { operation: "rational multiplication" }));
  const tanh = ground.net.Network.random([3, 4, 4, 2], SEED, undefined, undefined, ["tanh", "tanh", "linear"]);
  const t = law.sym.canonical(tanh);
  for (const layer of ["L1", "L2"]) {
    for (let unit = 0; unit < 4; unit++) assert.ok(law.sym.canonical(law.sym.flip(tanh, layer, unit)).equals(t));
  }
});

test("the ends of i128 read back as written, in a rational's, a network's, an edit's and a fold's text", () => {
  const { Rational } = ground.num;
  const [least, most] = [-(2n ** 127n), 2n ** 127n - 1n];
  const ends = [[least, 1n], [most, 1n], [least + 1n, 1n], [least, most], [least, 3n], [most, 2n], [1n, most]];
  for (const [n, d] of ends) {
    const r = new Rational(n, d);
    assert.ok(Rational.parse(String(r)).equals(r), String(r));
  }
  assert.equal(String(Rational.parse("-17014118346046923173168730371588410572.8")), String(new Rational(least, 10n)));
  for (const text of [String(least - 1n), String(most + 1n), `${least - 1n}/2`, `1/${most + 1n}`, String(-(2n ** 128n)),
    "-17014118346046923173168730371588410572.9"]) {
    assert.throws(() => Rational.parse(text), refusal("Overflow", { operation: "reading a rational" }), text);
  }
  const net = ground.net.Network.random([2, 3, 2], SEED, [least, most, -1n, 1n], [1n, 3n, most]);
  assert.ok(ground.text.render(net).includes(String(least)));
  for (const layout of ["dense", "sparse"]) assert.ok(ground.text.parse(ground.text.render(net, layout)).equals(net));
  const zero = ground.net.Network.zerosLike(net);
  const e = ground.edit.diff(zero, net);
  assert.ok(ground.edit.apply(zero, String(e)).equals(net));
  assert.ok(ground.edit.apply(zero, new ground.edit.Edit(String(e))).equals(net));
  const f = new make.data.ObservedFold([[least, 0, most]], ["n", "y"]);
  f.addAll([[[least], 1], [[most], 0], [[0], 1]], "aim");
  assert.deepEqual(make.data.ObservedFold.read(f.bytes()).bytes(), f.bytes());
});

test("wide layers and long lists draw the networks they drew before, as Rust's and Python's do", () => {
  // Each digest is the SHA-256 of the network's text as 0.8.6 drew it, before a wide layer found its kept units by
  // key and the values were counted only up to the widest layer's units (0.8.7).
  const least = -(2n ** 127n), most = 2n ** 127n - 1n;
  const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => BigInt(a + i));
  const cases = [
    [[2, 125, 1], range(1, 5), [1n], "1a4f1fc8d7056d2e35c43b68d72c9e6d4e1a25764ba7b84853018936d05d0f2a"],
    [[9, 1000, 1], [1n, 2n], [1n], "c9c3d288ae998b267bad0593fc919a4dcd57a7bfba0e2ea13d77e56b4ddbf71f"],
    [[3, 81, 1], [1n, 2n], [1n, 2n], "e23197b7b58096f42b3a679d453f3d6b6b2ed8c387c02b7882e054755e35fc64"],
    [[1, 144], range(1, 12), [1n], "706b7a17fc8a0a489cdb8f4ead1489fe595ea37f742d2405822d50e7ccbe9a91"],
    [[1, 1, 1], range(-2000, 2000).filter((n) => n !== 0n), range(1, 40),
      "48bbc385f1621e8c639de4d0acd61dddc087d92ba8b978bd95a2ec6f844dba80"],
    [[2, 100, 1], [least, most, -1n, 1n], [1n, most], "35973b7b0c8f7c0e053a097f911c36e0293720d30da6ecd04dd00ee0cffbeb2d"],
  ];
  for (const [widths, nums, dens, digest] of cases) {
    const net = ground.net.Network.random(widths, 20261220, nums, dens);
    assert.equal(textDigest(net), digest, String(widths));
    for (const [w, b] of net.layers()) {
      assert.equal(new Set(w.map((row, r) => [...row, b[r]].map(String).join(" "))).size, b.length, String(widths));
    }
    net.free();
  }
  assert.throws(() => ground.net.Network.random([1, 145], 20261220, range(1, 12), [1n]),
    refusal("OutsideDomain", { operation: "a random network",
      reason: "12 distinct values cannot give 145 distinct units of 1 input" }));
});

test("a symmetric copy computes the same function, and its canonical form is the network's", () => {
  const { canonical, flip, permute, rescale, symmetricCopy } = law.sym;
  const copy = symmetricCopy(ref, SEED);
  assert.ok(!copy.equals(ref));
  assert.ok(law.table.sameFunction(copy, ref, table.domain));
  assert.equal(textDigest(copy), "ba8c0f90210941f6b9bcd07d465feeca0d185a7241822c27dbf1940719cbd08a");
  assert.ok(canonical(copy).equals(canonical(ref)));
  assert.equal(textDigest(canonical(ref)), "5e02eb638fef0a4afc0ad88ea9289ef79b0f392b5d0a95c6bfa4d902ab71b52d");
  assert.ok(law.table.sameFunction(permute(ref, "L1", [5, 4, 3, 2, 1, 0]), ref, table.domain));
  const scaled = rescale(ref, "L1", 0, 2);
  assert.ok(law.table.sameFunction(scaled, ref, table.domain));
  assert.deepEqual(scaled.weights("L1").slice(0, 3), ["2", "0", "0"]);
  assert.throws(() => flip(ref, "L1", 0), refusal("OutsideDomain", { operation: "a sign flip",
    reason: "relu is not odd, so negating a relu unit changes the function" }));
  assert.throws(() => rescale(ref, "L1", 0, -1), refusal("OutsideDomain", { operation: "a rescaling",
    reason: "scaling a relu unit by -1 changes the function" }));
});

test("a table of outputs, the agreement on classes or values and the majority floor are Python's", () => {
  const { agreement, majorityFloor, sameFunction, tabulate } = law.table;
  assert.deepEqual(tabulate(ref, [[0, 1], [2], [5]]),
    [[["0", "2", "5"], ["1", "10", "0"]], [["1", "2", "5"], ["1", "10", "0"]]]);
  assert.equal(agreement(ref, table.points), "1");
  assert.deepEqual(["exact", "float"].map((mode) => agreement(hot, table.points, mode)), ["7/16", "7/16"]);
  assert.equal(majorityFloor(table.points), "275/512");
  assert.ok(!sameFunction(hot, ref, table.domain));
  const curve = make.data.fromRule("D8", SEED);
  assert.equal(agreement(curve.reference, curve.points), "1");
  assert.throws(() => agreement(curve.reference, curve.points, "float"), refusal("OutsideDomain",
    { operation: "agreement", reason: "values are scored in exact mode only" }));
  assert.throws(() => agreement(ref, [[[0, 0, 0], 1], [[0, 0, 1], "1/2"]]), refusal("OutsideDomain",
    { operation: "agreement", reason: "the points mix classes and values" }));
});

test("growing keeps the function, and shrinking takes the growth away again", () => {
  const { addIdentityLayer, addNearIdentityLayer, addSilentUnit, splitUnit } = make.grow;
  const { dropDead, dropIdentityLayers, dropUnheard, mergeDuplicates } = know.shrink;
  const same = (net) => law.table.sameFunction(net, ref, table.domain);
  const unit = addSilentUnit(ref, "L1", [1, 2, 3], "-1/2");
  assert.deepEqual(unit.widths, [3, 7, 3, 3]);
  assert.ok(same(unit) && dropUnheard(unit).equals(ref));
  const split = splitUnit(ref, "L1", 2);
  assert.ok(same(split) && mergeDuplicates(split).equals(ref));
  const plain = addIdentityLayer(ref, "L1");
  const paired = addIdentityLayer(ref, "L2", true);
  assert.deepEqual([plain.widths, plain.names], [[3, 6, 6, 3, 3], ["L1", "L1a", "L2", "L3"]]);
  assert.deepEqual([paired.widths, paired.names], [[3, 6, 3, 6, 3], ["L1", "L2", "L2a", "L3"]]);
  assert.ok(dropIdentityLayers(plain).equals(ref) && dropIdentityLayers(paired).equals(ref));
  assert.throws(() => addIdentityLayer(ref, "L3"), refusal("OutsideDomain", { operation: "an identity layer",
    reason: "L3 is linear: its values can be negative, and a plain identity relu would clip them; " +
      "the paired identity keeps them" }));
  const near = addNearIdentityLayer(ref, "L2", "1/100");
  assert.deepEqual(near.acts, ["relu", "relu", "tanh", "linear"]);
  assert.equal(textDigest(near), "d31621554f22006a075ac598881e055770616893d1386126a8c10ef5113311bf");
  const dead = dropDead(ref, [[0, 0], [0, 0], [0, 0]]);
  assert.deepEqual(dead.widths, [3, 1, 1, 3]);
  assert.equal(textDigest(dead), "aa61d500e920215838d2e35271e51e5c54b2b7bfc302d52ec247c8d1b8cf0550");
});

test("the constructions are Python's networks, text for text", () => {
  const b = make.build;
  const nets = [b.step([1, -1, 2], 3), b.conj(3), b.disj(3), b.neg(), b.xor(), b.parity(4), b.priorityLayer(3),
    b.curve([[0, 0], [1, 2], [3, "-1/2"]]), b.softStep("1/2", 4), b.compileSymmetric([0, 1, 1, 0]),
    b.compileTruthTable([0, 1, 1, 2], 0, 3), b.compileTruthTable([0, 1, 1, 2], 0, 3, "layered", 4)];
  assert.equal(measure.ledger.sha256(new TextEncoder().encode(nets.map(String).join(""))),
    "26b30a4a14accdd9ecde323691582e9629bc254f987572184cdab8b028c80b36");
  assert.equal(String(b.xor()), "arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n" +
    "L2.W[:, :] = [1, -2]\nL2.b[:] = [0]");
  assert.deepEqual([b.priority(3), b.priority(0)], [["8", "4", "2"], []]);
  assert.throws(() => b.priority(200), refusal("Overflow", { operation: "the priority weights" }));
  assert.throws(() => b.compileTruthTable([0, 1, 1], 0, 3), refusal("OutsideDomain", {
    operation: "the truth-table compiler", reason: "a table of 3 entries; a table has 2^n entries, n ≥ 1" }));
  assert.throws(() => b.step(["1/2"], 0), refusal("OutsideDomain", { operation: "a step" }));
});

test("the twins and every draw are Python's tables and counts", () => {
  const { Draws, checkEveryDraw, featureTwin, relabelTwin } = make.data;
  const draws = checkEveryDraw("D2");
  assert.ok(draws instanceof Draws);
  assert.deepEqual([draws.count, draws.smallestShare, draws.compilerExact], [72, "1/8", true]);
  assert.throws(() => checkEveryDraw("D5"), refusal("OutsideDomain", { operation: "every draw",
    reason: "D5 has no drawn classes to check; the drawn tables with classes are D1, D2 and D6" }));
  const feature = featureTwin(table, 0, 1);
  assert.equal(feature.name, "D5 with features 0 and 1 exchanged");
  assert.deepEqual([feature.digest(), relabelTwin(table).digest(), relabelTwin(table, [2, 0, 1]).digest()], [
    "2bf5ed354d5bc08ccabab64618a1afb99fce0cb8c5befa34f0d98c88ff5d88d1",
    "47355136a40e105e6e9e3a4690d9aad7f7bb217507815a82e7aaa25c58fea88c",
    "00ee0924a03e46bb01fb893e36face7d977aacc5d479d5f085555cdebc4024d5"]);
  assert.throws(() => relabelTwin(table, [0, 0, 1]), refusal("OutsideDomain", { operation: "a relabelled twin",
    reason: "[0, 0, 1] is not a permutation of the 3 classes 0..3" }));
});

test("a decision is safe under rounding where Python says, and each relu unit has its status on a box", () => {
  const { decisionSafe, unitStatus } = know.bound;
  assert.deepEqual([[0, 0, 0], [1, 2, 3], [7, 7, 7]].map((x) => decisionSafe(ref, x, "1/1000")), [true, true, true]);
  assert.equal(decisionSafe(ref, [1, 2, 3], "1/2"), false);
  assert.deepEqual(unitStatus(ref, [[0, 7], [0, 7], [0, 7]]), [
    ["unstable", "unstable", "active", "unstable", "unstable", "unstable"], ["unstable", "unstable", "unstable"], null]);
  assert.deepEqual(unitStatus(ref, [[0, 0], [0, 0], [0, 0]]), [
    ["dead", "dead", "dead", "dead", "dead", "dead"], ["active", "dead", "dead"], null]);
});

const RULES = [[[[[1, 0, 0], ">=", 4]], 2], [[[[0, 1, -1], "<", 0], [[0, 0, 1], "<=", 3]], 1]];

test("a recipe reads, prints and realizes as Python's, and a rule list compiles to Python's network", () => {
  const { Recipe, compileRules, parity, realize } = make.build;
  const r = new Recipe("then( beside(step([1,0],2),step([0,1],2)) ,xor( ))");
  assert.deepEqual([String(r), r.name, r.length], ["then(beside(step([1, 0], 2), step([0, 1], 2)), xor())", "then", 53]);
  assert.ok(r.equals(new Recipe(String(r))));
  assert.equal(textDigest(realize(r)), "a832d26708d4a4c3a4727747143ab96c498809fb4ec9400b29dc02f29a7183b9");
  assert.equal(String(new Recipe("step([-1, 2/4], -3)")), "step([-1, 1/2], -3)");
  assert.ok(realize(new Recipe("parity(5)")).equals(parity(5)));
  assert.throws(() => new Recipe("then("), refusal("GrammarError",
    { errors: [[1, "the text ends where an argument was expected"]] }));
  const domain = [[0, 1, 2, 3, 4, 5, 6, 7], [0, 1, 2, 3, 4, 5, 6, 7], [0, 1, 2, 3, 4, 5, 6, 7]];
  const weighted = compileRules(RULES, 0, 3, domain);
  assert.deepEqual(weighted.widths, [3, 6, 2, 3]);
  assert.deepEqual([textDigest(weighted), textDigest(compileRules(RULES, 0, 3, domain, "layered"))], [
    "100d08340181ce3c2e3d81aa9fc9dd1eb0d5ef8ba50bf639b2c998e8a6e1f9e4",
    "527c32323f5c1f7035c59e5ade7070ce370062f4f03b953fcc356fa27786cef3"]);
  assert.throws(() => compileRules([[[[[1, 0], "~", 4]], 2]], 0, 3, [[0, 1], [0, 1]]), refusal("OutsideDomain", {
    operation: "a comparison", reason: "there is no comparison \"~\"; the comparisons are >=, <, <=, > and ==" }));
});

test("the readers read the reference and its fault as Python does, and a rule list decides and normalizes the same", () => {
  const { RuleList, byPosition, byStructure, general, grade, smallest } = know.read;
  const D5 = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0";
  const position = byPosition(ref);
  assert.deepEqual([String(position), String(byStructure(ref)), String(general(ref, table.domain))], [D5, D5, D5]);
  assert.deepEqual([position.default, position.inputs, position.outputs, position.size], [0, 3, 3, 4]);
  assert.equal(byPosition(ground.text.parse("arch 1-2 linear\nL1.W[:, 0] = [1, 0]\nL1.b[:] = [0, 1]")), null);
  const read = general(hot, table.domain);
  assert.equal(String(read), "if x0 < 2: 1\nelif x1 >= 2: 0\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1");
  assert.deepEqual(grade(read, hot, table.domain), ["1", 4]);
  assert.equal(general(hot, table.domain, 3), null);
  const [lower, best, exact] = smallest(ref, table.domain, 1, 4);
  assert.deepEqual([lower, String(best), exact],
    [3, "if x0 < 2: 1\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1", true]);
  const list = new RuleList("if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelse: 0", 3, 3);
  assert.deepEqual(list.rules, [[[[["1", "0", "0"], "<", "2"]], 1],
    [[[["0", "1", "0"], ">=", "1"], [["1", "0", "-1"], ">=", "1"]], 2]]);
  assert.deepEqual([list.size, ...[[3, 1, 0], [0, 0, 0], [5, 0, 0]].map((x) => list.decide(x))], [3, 2, 1, 0]);
  const repeated = new RuleList("if x1 >= 1 and x0 >= 1 and x1 >= 1: 2\nelse: 0", 3, 3);
  assert.equal(String(repeated.normalForm()), "if x1 >= 1 and x0 >= 1: 2\nelse: 0");
  assert.ok(repeated.equals(repeated.normalForm()));
  assert.equal(String(RuleList.fromRules(RULES, 0, 3, 3)), "if x0 >= 4: 2\nelif x1 - x2 < 0 and x2 < 4: 1\nelse: 0");
  assert.equal(String(RuleList.lookup([[[0, 0], 1], [[1, 0], 0], [[1, 1], 2]], 0, 2, 3)),
    "if x0 >= 0 and x0 < 1 and x1 >= 0 and x1 < 1: 1\nelif x0 >= 1 and x0 < 2 and x1 >= 1 and x1 < 2: 2\nelse: 0");
  assert.throws(() => new RuleList("if x9 < 2: 1\nelse: 0", 3, 3), refusal("GrammarError",
    { errors: [[1, "x9 is not an input: there are 3 inputs"]] }));
});

test("a comparison a reading stores otherwise is the written one at whole points, and refused between them", () => {
  // `x <= c` is stored as `x < c + 1`, `x > c` as `x >= c + 1` and `x == c` as both: the written comparison wherever
  // the sum is whole, and nowhere else. Up to 0.8.18 `decide` answered 3/2 by the stored form, so `x0 <= 1` held
  // there, and `grade` gave a right reading 3/4.
  const { RuleList, general, grade, smallest } = know.read;
  const written = { "<=": (s, c) => s <= c, ">": (s, c) => s > c, "==": (s, c) => s === c, ">=": (s, c) => s >= c,
    "<": (s, c) => s < c };
  for (const [relation, holds] of Object.entries(written)) {
    for (let c = -3; c <= 3; c++) {
      // One input, and a sum of two with a negative and a larger coefficient.
      const one = new RuleList(`if x0 ${relation} ${c}: 1\nelse: 0`, 1, 2);
      const two = new RuleList(`if 2*x0 - 3*x1 ${relation} ${c}: 1\nelse: 0`, 2, 2);
      for (let a = -6; a <= 6; a++) {
        assert.equal(one.decide([a]) === 1, holds(a, c), `x0 ${relation} ${c} at ${a}`);
        for (let b = -3; b <= 3; b++) {
          assert.equal(two.decide([a, b]) === 1, holds(2 * a - 3 * b, c), `${relation} ${c} at ${a}, ${b}`);
        }
      }
      one.free();
      two.free();
    }
  }
  // Between two whole numbers no answer is given: whatever the comparison, and with no rule.
  const why = "a reading's comparisons are exact only on whole numbers";
  const between = (reason) => refusal("OutsideDomain", { operation: "a reading", reason });
  for (const text of ["if x0 <= 1: 1\nelse: 0", "if x0 > 1: 1\nelse: 0", "if x0 == 1: 1\nelse: 0",
    "if x0 >= 1: 1\nelse: 0", "if x0 < 2: 1\nelse: 0", "else: 0"]) {
    const list = new RuleList(text, 1, 2);
    assert.throws(() => list.decide(["3/2"]), between(`input 0 has the value 3/2; ${why}`));
    list.free();
  }
  const sum = new RuleList("if 2*x0 + 2*x1 <= 3: 1\nelse: 0", 2, 2);
  assert.throws(() => sum.decide([1, "-1/2"]), between(`input 1 has the value -1/2; ${why}`));
  // A value of any size is whole or it is not: both ends of i128, and the smallest fraction.
  const wide = new RuleList("if x0 >= 1: 1\nelse: 0", 1, 2);
  const most = (1n << 127n) - 1n;
  assert.deepEqual([wide.decide([most]), wide.decide([-(1n << 127n)])], [1, 0]);
  assert.throws(() => wide.decide([`1/${most}`]), between(`input 0 has the value 1/${most}; ${why}`));
  // The grader: this network answers 1 where 3 > 2x, so `x0 <= 1` reads it on 0, 1, 3/2 and 2. Over the whole points
  // the reading is right; with 3/2 among them it is refused, as the rule compiler refuses that domain, and so is
  // every reader that would grade a reading.
  const line = ground.text.parse("arch 1-2 linear\nL1.W[:, :] = [2, 0]\nL1.b[:] = [0, 3]");
  const reading = new RuleList("if x0 <= 1: 1\nelse: 0", 1, 2);
  const [whole, mixed] = [[[0, 1, 2]], [[0, 1, "3/2", 2]]];
  assert.deepEqual(grade(reading, line, whole), ["1", 1]);
  for (const call of [() => grade(reading, line, mixed), () => general(line, mixed, 4),
    () => smallest(line, mixed, 1, 4)]) {
    assert.throws(call, between(`input 0 has the value 3/2; ${why}`));
  }
  assert.throws(() => make.build.compileRules(reading.rules, 0, 2, mixed), refusal("OutsideDomain",
    { reason: "input 0 has the value 3/2; the steps are exact only on whole numbers" }));
  assert.notEqual(general(line, whole, 4), null);
  for (const value of [sum, wide, line, reading]) value.free();
});

test("exact bounds and a certificate are Python's, and the checker reads a forgery back as reasons", () => {
  const { complete, interval, linear, query, verify } = know.bound;
  const n0 = ground.text.parse("arch 3-4-4-2 relu relu linear\n" +
    "L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\nL1.b[:] = [1/2, -1, 1/4, 0]\n" +
    "L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n" +
    "L2.b[:] = [-1/4, 1/2, 0, 3/4]\nL3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\nL3.b[:] = [0, 1/4]");
  const box = [[-2, 2], [-2, 2], [-2, 2]];
  assert.deepEqual(interval(n0, box, true), [
    [["-4", "5"], ["-13/2", "9/2"], ["-27/4", "29/4"], ["-5", "5"]],
    [["-19/4", "97/8"], ["-119/16", "17/2"], ["-17", "49/8"], ["-47/4", "41/4"]],
    [["-133/8", "243/16"], ["-235/32", "193/8"]]]);
  assert.deepEqual(interval(n0, box), [["-133/8", "243/16"], ["-235/32", "193/8"]]);
  // 2x + (2^126 - 1) on [2^125 + 1, 2^126]: the low end's sum overflows before the high end's product would.
  const edgy = ground.text.parse(`arch 1-1 linear\nL1.W[:, :] = [2]\nL1.b[:] = [${2n ** 126n - 1n}]`);
  assert.throws(() => interval(edgy, [[2n ** 125n + 1n, 2n ** 126n]]),
    refusal("Overflow", { operation: "rational addition" }));
  const top = String(2n ** 127n - 1n);
  assert.deepEqual(interval(edgy, [[2n ** 125n, 2n ** 125n]]), [[top, top]]);
  assert.deepEqual(linear(edgy, [[2n ** 125n, 2n ** 125n]]), [[top, top]]);
  assert.deepEqual(linear(n0, box), [["-133/8", "1297/112"], ["-1241/224", "193/8"]]);
  assert.deepEqual(linear(n0, box, true)[1], [["-19/4", "477/56"], ["-871/144", "17/2"], ["-467/28", "49/8"],
    ["-47/4", "41/4"]]);
  const y0 = [[1, 0], 0];
  const cert = complete(n0, box, y0);
  assert.deepEqual([cert.bound, cert.x, cert.leaves, cert.branches, cert.fixed], ["9", ["2", "-2", "2"], 71, 70, 74]);
  assert.equal(measure.ledger.sha256(new TextEncoder().encode(JSON.stringify(cert.tree))),
    "bed36093dc51516d020abe1c1f34fec02e7939b8992c6505426beb682f40dcc5");
  assert.deepEqual(verify(n0, box, y0, cert), []);
  assert.deepEqual([query(n0, box, y0, 9), query(n0, box, y0, 8)], [["proven", "9"], ["counterexample", ["2", "-2", "2"]]]);
  assert.deepEqual(query(n0, box, [[0, 1], "-1/2"], 100), ["proven", "211/16"]);
  assert.notDeepEqual(verify(n0, box, y0, { ...cert, bound: "8999/1000" }), []);
  assert.deepEqual(verify(n0, box, y0, { ...cert, tree: ["leaf", ["0"]] }),
    ["L1 unit 0 at root: a leaf before every unit is decided"]);
  assert.deepEqual(verify(n0, box, y0, { ...cert, tree: ["twig", ["0"]] }), ["the tree does not read: a node tagged \"twig\""]);
  assert.deepEqual(verify(n0, box, y0, { x: cert.x, tree: cert.tree }), ["the certificate has no exact bound"]);
  const missing = verify(n0, box, y0, { ...cert, tree: ["branch", cert.tree[1]] });
  assert.equal(missing.length, 1);
  assert.match(missing[0], /missing a child/);
  assert.throws(() => complete(n0, box, y0, 2), refusal("OutsideDomain"));
  assert.throws(() => complete(n0, box, [[1], 0]), refusal("OutsideDomain", { operation: "a bound",
    reason: "the objective has 1 coefficients for 2 outputs" }));
});

test("a linear program's answers and certificates are Python's, and a forged or unread one is given its reasons", () => {
  const { maximize, verify } = ground.lp;
  const rows = [[[1, 2], 4], [[3, 1], 6], [[-1, 0], 0], [[0, -1], 0]];
  const best = maximize(rows, [1, 1]);
  const cases = [
    [rows, [1, 1], ["optimal", "14/5", ["8/5", "6/5"], ["2/5", "1/5", "0", "0"]]],
    [[[[-1], 0]], [1], ["unbounded", ["0"], ["1"]]],
    [[[[1], -1], [[-1], 0]], [1], ["infeasible", ["1", "1"]]],
    [[[[1, 0], -1], [[-1, 0], 0]], [0, 1], ["infeasible", ["1", "1"]]],
    [[[[], 0], [[], 3]], [], ["optimal", "0", [], ["0", "0"]]],
    [[[[], 3], [[], -1]], [], ["infeasible", ["0", "1"]]],
    [[], [2, -3, 0], ["unbounded", ["0", "0", "0"], ["1", "-1", "1"]]],
    [[[["1/2", 1n], "7/3"], [[-1, 0], 0], [[0, -1], 0]], ["1/2", 1], ["optimal", "7/3", ["0", "7/3"], ["1", "0", "0"]]],
  ];
  for (const [r, g, want] of cases) {
    assert.deepEqual(maximize(r, g), want);
    assert.deepEqual(verify(r, g, want), []);
  }
  const top = (1n << 127n) - 1n;
  assert.deepEqual(maximize([[[1], top], [[-1], 0]], [1]), ["optimal", `${top}`, [`${top}`], ["1", "0"]]);
  const wide = [[[top, 1], top], [[1, top], top], [[-1, 0], 0], [[0, -1], 0]];
  try {
    assert.deepEqual(verify(wide, [-top, top], maximize(wide, [-top, top])), []);
  } catch (e) {
    assert.equal(e.name, "Overflow");
  }
  // Seeded programs, the same three answers each with a certificate that holds.
  let state = 84n;
  const draw = (lo, hi) => {
    state = (state * 6364136223846793005n + 1442695040888963407n) % (1n << 64n);
    return lo + Number((state >> 33n) % BigInt(hi - lo + 1));
  };
  const seen = { optimal: 0, unbounded: 0, infeasible: 0 };
  for (let k = 0; k < 300; k++) {
    const n = draw(1, 3);
    const r = Array.from({ length: draw(0, 5) }, () => [Array.from({ length: n }, () => draw(-3, 3)), draw(-4, 4)]);
    const g = Array.from({ length: n }, () => draw(-3, 3));
    const answer = maximize(r, g);
    seen[answer[0]] += 1;
    assert.deepEqual(verify(r, g, answer), [], JSON.stringify([r, g, answer]));
  }
  assert.ok(Object.values(seen).every((k) => k > 20), JSON.stringify(seen));
  assert.deepEqual(verify(rows, [1, 1], ["optimal", 3, best[2], best[3]]),
    ["g · x = 14/5, not the value 3", "Σ u_r β_r = 14/5, not the value 3"]);
  assert.deepEqual(verify(rows, [1, 1], ["optimal", best[1], best[2].slice(0, 1), best[3]]),
    ["x has 1 entries for 2 variables"]);
  assert.deepEqual(verify(rows, [1, 1], ["infeasible", [0, 0, 0, 0]]), ["Σ y_r β_r = 0, not negative"]);
  for (const [unread, reason] of [
    [["nope"], "an answer tagged \"nope\""],
    ["optimal", "the answer is not an array"],
    [[], "the answer is empty"],
    [[1, 2], "the answer's tag is not text"],
    [["optimal", 1], "an optimal answer has 2 parts, not 4"],
    [["unbounded", best[2], [0.5, 1]], "the ray of an unbounded answer is not a list of exact numbers"],
    [["optimal", 1.5, best[2], best[3]], "the value of an optimal answer is not an exact number"],
  ]) {
    assert.deepEqual(verify(rows, [1, 1], unread), [`the answer does not read: ${reason}`]);
  }
  assert.throws(() => maximize([[[1], 1]], [1, 1]), refusal("OutsideDomain", { operation: "a linear program",
    reason: "row 0 has 1 coefficients for 2 variables" }));
  assert.throws(() => verify([[[1], 1]], [1, 1], ["infeasible", [1]]), refusal("OutsideDomain"));
  assert.throws(() => maximize([[[1]]], [1]), refusal("OutsideDomain", { operation: "a row" }));
  assert.throws(() => maximize([[[1n << 127n], 1]], [1]), refusal("Overflow"));
  assert.throws(() => maximize([[[1], 1.5]], [1]), refusal("InexactRefused"));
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

test("a decision among the legal outputs decides only among them, as Python's does", () => {
  const among = ground.net.decideOrAbstainAmong;
  // One input, and the outputs [x, 2, 3 - x]: at 0 they are [0, 2, 3], at 1 [1, 2, 2].
  const net = ground.text.parse("arch 1-3 linear\nL1.W[:, :] = [1, 0, -1]\nL1.b[:] = [0, 2, 3]");
  const cases = [[0, [], 0, null], [0, [0], 5, 0], [0, [0, 1], 0, 1], [0, [1, 0], 2, null],
    [0, [1, 0], "3/2", 1], [0, [2, 0, 1], 0, 2], [1, [1, 2], 0, null], [1, [0, 2], 0, 2]];
  for (const mode of ["exact", "float"]) {
    for (const [x, legal, m, answer] of cases) {
      assert.equal(among(net, [x], legal, m, mode), answer, `${x} ${legal} ${m} ${mode}`);
    }
  }
  const d1 = ground.text.parse("arch 1-2-1-2 relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n" +
    "L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]");
  for (const x of ["41/4", "21/2", "43/4", 12]) {
    for (const m of [0, "1/4", "1/2", 2]) {
      assert.equal(among(d1, [x], [0, 1], m), ground.net.decideOrAbstain(d1, [x], m));
    }
  }
  const op = "a decision among the legal outputs";
  for (const [args, reason] of [
    [[[1], [0], "-1/2"], "a margin of -1/2; a margin is at least 0"],
    [[[1], [0, 2], 0], "output 2 is legal, and the network gives 2 outputs"],
    [[[1], [1, 0, 1], 0], "output 1 is legal twice"],
    [[[1], [], 0, "interval"], "intervals bound the outputs and may overlap, so they decide nothing"],
  ]) {
    assert.throws(() => among(d1, ...args), refusal("OutsideDomain", { operation: op, reason }));
  }
  assert.throws(() => among(d1, [1, 2], [], 0), refusal("OutsideDomain"));
  assert.throws(() => among(d1, [1], [-1], 0), refusal("OutsideDomain"));
  const single = ground.text.parse("arch 1-1 linear\nL1.W[:, :] = [1]\nL1.b[:] = [0]");
  assert.equal(among(single, [1], [0], 0), 0);
  assert.equal(among(single, [1], [], 0), null);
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
  assert.ok(p instanceof measure.stat.SelectiveLeanPaired);
  assert.deepEqual([p.wins, p.losses, p.items, p.winsWithNothing, p.lossesWithNothing, p.itemsWithNothing],
    [1, 1, 2, 1, 1, 2]);
  assert.throws(() => new Reply("ask", null, true),
    refusal("OutsideDomain", { operation: "a reply", reason: "only an ask that leans can lean on a tie" }));
  assert.throws(() => selectiveLeanPaired([], [], [], "best"),
    refusal("OutsideDomain", { operation: "a pair order",
      reason: '"best" is no pair order; the orders are right-asked-wrong and right-or-not' }));
});

test("a block holds exact numbers in its canonical form, with the bytes Python writes", () => {
  const { Block } = ground.block;
  const b = Block.fromI32([2, 3], new Int32Array([2, -4, 6, 8, 10, 12]), 14);
  assert.deepEqual([b.shape, b.kind, b.denominator, b.length], [[2, 3], "i32", 7n, 6]);
  assert.deepEqual([b.values(), b.rows()[1], b.value(1)], [["1/7", "-2/7", "3/7", "4/7", "5/7", "6/7"], ["4/7", "5/7", "6/7"], "-2/7"]);
  assert.deepEqual(b.asI32(), new Int32Array([1, -2, 3, 4, 5, 6]));
  assert.equal(b.asI64(), undefined);
  // The same numbers given any other way are the same block, with the digest Python pins.
  for (const same of [Block.fromI32([2, 3], [1, -2, 3, 4, 5, 6], 7), Block.fromI64([2, 3], new BigInt64Array([1n, -2n, 3n, 4n, 5n, 6n]), 7n),
    Block.fromRationals([2, 3], b.values()), Block.read(b.bytes())]) {
    assert.deepEqual(same.bytes(), b.bytes());
  }
  assert.equal(b.digest(), "800141be93bfe285b16dfc2df364157a446cbefcd39f6bdb6b7882996f0276b1");
  assert.equal(measure.ledger.sha256(b.bytes()), b.digest());
  assert.deepEqual(new TextDecoder().decode(b.bytes().slice(0, 16)), "block i32 2x3 7\n");
  const wide = Block.fromI64([2], [2n ** 40n, 2n], 4);
  assert.deepEqual([wide.kind, wide.denominator, wide.values(), wide.asI64()], ["i64", 2n, ["274877906944", "1/2"], new BigInt64Array([2n ** 39n, 1n])]);
  assert.equal(wide.digest(), "2b5d0da57b988b9d818fec48563e219861b5c03f47f22136a2d89d78fee91f5d");
  assert.deepEqual(Block.fromI32([0, 3], []).rows(), []);
  assert.throws(() => Block.fromI32([2, 2], [1, 2, 3]),
    refusal("OutsideDomain", { reason: "the shape 2x2 has 4 places and there are 3 numerators" }));
  assert.throws(() => Block.fromI32([1], [1], 0), refusal("OutsideDomain", { reason: "the denominator is 0; it is positive" }));
  assert.throws(() => Block.fromI32([1], [2 ** 31]), refusal("Overflow"));
  assert.throws(() => Block.fromI32([1], [1.5]), refusal("OutsideDomain", { reason: "1.5 is not a whole number" }));
  assert.throws(() => b.value(6), refusal("OutsideDomain", { reason: "place 6 of a block of 6" }));
  const loose = new Uint8Array([...new TextEncoder().encode("block i32 2 4  \n"), 2, 0, 0, 0, 4, 0, 0, 0]);
  assert.throws(() => Block.read(loose), refusal("OutsideDomain"));
});

test("a splitter, suffix rules, a term map and a vocabulary are values with the digests Python pins", () => {
  const { Pieces, Splitter, SuffixRules, TermMap, Vocabulary, fnv1a64, hashedCounts } = ground.lex;
  // tools/npm.sh puts the crate's test values, tests/lex-*.txt, beside this file.
  const here = dirname(fileURLToPath(import.meta.url));
  const SPLITTER = readFileSync(join(here, "lex-splitter.txt"), "utf8");
  const PORTER = readFileSync(join(here, "lex-porter-1980.txt"), "utf8");
  const splitter = Splitter.read(SPLITTER);
  assert.equal(splitter.text(), SPLITTER);
  assert.equal(splitter.digest(), "85b597c3c1b7c8fc6e36a305886a17caf00af872058511496f09fc4cbc6e536b");
  assert.equal(measure.ledger.sha256(splitter.bytes()), splitter.digest());
  const pieces = splitter.split("We use e.g. tea here. Dr. J. Smith agreed.\n\nWhich one?\na) the first\n1. The second");
  assert.ok(pieces instanceof Pieces);
  assert.deepEqual(pieces.paragraphs(), [["We use e.g. tea here.", "Dr. J. Smith agreed."], ["Which one?", "a) the first", "1. The second"]]);
  assert.equal(pieces.digest(), "7549d3930c1c0c034c5d2dab31c40ea330c1995d7f933679456a10354470af79");
  assert.deepEqual(Pieces.read(pieces.text()).bytes(), pieces.bytes());
  assert.deepEqual(new Pieces(pieces.paragraphs()).sentences(), pieces.sentences());
  assert.throws(() => new Pieces([[]]), refusal("OutsideDomain"));
  assert.deepEqual(splitter.words("The cat’s 2.5 kg, 1,000 mice; o'clock! 'Tis"),
    ["the", "cat's", "2.5", "kg", "1,000", "mice", "o'clock", "tis"]);
  assert.throws(() => Splitter.read(SPLITTER.replace("initials yes", "initials maybe")),
    (e) => e.name === "GrammarError" && e.errors[0][0] === 6);
  // A long list of terminators, looked for in a sorted copy (0.8.7), splits as 0.8.6 split it, searched as written.
  const long = Splitter.read(SPLITTER.replace("terminators . ! ?", "terminators . ! ? 。 ！ ‽ ？ ։ ⁉ ｡ ؟ ۔ ।"));
  const split = long.split("Tea was hot。 We left！ Was it‽ Yes. Dr. Smith agreed？ Then we ran։ A dog⁉ It barked｡ “Why?!” " +
    "She asked。 Done؟ Next۔ Last। End.\n\nA second paragraph‽‽ (It ends.) Here.");
  assert.deepEqual(split.sentences(), ["Tea was hot。", "We left！", "Was it‽", "Yes.", "Dr. Smith agreed？", "Then we ran։",
    "A dog⁉", "It barked｡", "“Why?!”", "She asked。", "Done؟", "Next۔", "Last।", "End.", "A second paragraph‽‽",
    "(It ends.)", "Here."]);
  assert.equal(split.digest(), "f1706bdf80f3c73ac5aef70b1820e3bfa157ed7aa4ec39dcd292c8aa03e7a4a7");
  split.free();
  long.free();
  const rules = SuffixRules.read(PORTER);
  assert.equal(rules.digest(), "d607523d3b454ea53a0fcf26a3035ab6da33d5c82296947276f2291cb18d2244");
  assert.equal(rules.text(), SuffixRules.read(rules.text()).text());
  assert.deepEqual(rules.bytes(), new TextEncoder().encode(rules.text()));
  assert.deepEqual(["caresses", "ponies", "relational", "generalizations", "oscillators", "IS"].map((w) => rules.stem(w)),
    ["caress", "poni", "relat", "gener", "oscil", "is"]);
  assert.deepEqual(["tree", "trouble", "oaten"].map((w) => rules.measure(w)), [0, 1, 2]);
  assert.throws(() => SuffixRules.read(PORTER.replace("(m>0) EED -> EE", "(m>) EED -> EE")),
    (e) => e.name === "GrammarError" && e.errors[0][0] === 13);
  const map = TermMap.read("term-map\nmice\tmouse\nran\trun\n");
  assert.deepEqual([map.length, map.get("mice"), map.get("cat"), map.pairs()], [2, "mouse", undefined, [["mice", "mouse"], ["ran", "run"]]]);
  assert.deepEqual(map.map(["the", "mice", "ran"]), { terms: ["the", "mouse", "run"], outside: 1 });
  assert.equal(TermMap.read(map.text()).digest(), map.digest());
  assert.deepEqual(map.bytes(), new TextEncoder().encode(map.text()));
  const tokens = ["the", "cat", "the", "mat", "sat"];
  const vocabulary = new Vocabulary(["cat", "mat", "the"]);
  assert.deepEqual([vocabulary.length, vocabulary.terms(), vocabulary.index("mat"), vocabulary.index("dog")], [3, ["cat", "mat", "the"], 1, undefined]);
  assert.deepEqual(vocabulary.counts(tokens), { counts: [1, 1, 2], outside: 1 });
  assert.equal(Vocabulary.read(vocabulary.text()).digest(), vocabulary.digest());
  assert.deepEqual(vocabulary.bytes(), new TextEncoder().encode("vocabulary\ncat\nmat\nthe\n"));
  assert.throws(() => new Vocabulary(["cat", "cat"]), refusal("OutsideDomain"));
  assert.equal(fnv1a64(new TextEncoder().encode("the")), 6266135566914540924n);
  assert.equal(fnv1a64(new Uint8Array()), 0xcbf29ce484222325n);
  assert.deepEqual(hashedCounts(tokens, 16), [[7, -2], [12, 2], [13, 1]]);
  assert.deepEqual(hashedCounts(tokens, 16, false), [[7, 2], [12, 2], [13, 1]]);
  assert.deepEqual(hashedCounts(["a"], 2n ** 64n - 1n), [[0xaf63dc4c8601ec8cn, -1]]);
  assert.throws(() => hashedCounts(tokens, 0), refusal("OutsideDomain"));
});

test("Punkt's type stage is Python's: the paper's table, a text counted, the learnt list in a splitter, u64 counts", () => {
  const { PunktFold, Splitter, punktTypes } = ground.lex;
  const here = dirname(fileURLToPath(import.meta.url));
  const splitter = Splitter.read(readFileSync(join(here, "lex-splitter.txt"), "utf8"));
  // Kiss & Strunk 2006, Table 2, in a fold of the sample's 351,529 tokens, 20,994 of them with a full stop.
  const rows = [["n.h", 5, 0], ["u.s.a", 5, 0], ["alex", 8, 2], ["ounces", 4, 0], ["a.g", 4, 0], ["ga", 4, 0], ["vt", 4, 0],
    ["ore", 5, 1], ["1990s", 5, 1], ["mo", 8, 3], ["m.j", 3, 0], ["depositor", 3, 0], ["reps", 3, 0], ["u.n", 3, 0]];
  const table = (...values) => {
    const fold = new PunktFold(splitter, ...values);
    for (const [word, k, c] of rows) fold.addCounts(word, k, c);
    fold.addCounts("a".repeat(40), 20_994 - rows.reduce((n, r) => n + r[1], 0), 0n);
    fold.addTokens(351_529 - fold.tokens);
    const found = fold.result();
    fold.free();
    return found;
  };
  const found = table();
  assert.deepEqual([found.tokens, found.periods, found.alternative, found.threshold, found.undecided, found.types.length],
    [351_529, 20_994, "99/100", "3/10", 0, 15]);
  assert.deepEqual(found.abbreviations, ["a.g", "ga", "m.j", "n.h", "ore", "reps", "u.n", "u.s.a", "vt"]);
  assert.ok(Object.isFrozen(found) && Object.isFrozen(found.types) && Object.isFrozen(found.types[0]));
  const of = (types, word) => types.find((t) => t.word === word);
  // The ends Python's binding gives, the same doubles: the crate computes them without the platform's logarithm.
  assert.deepEqual(of(found.types, "n.h"), { word: "n.h", withPeriod: 5, withoutPeriod: 0, length: 2, internal: 1,
    logLambda: [28.08005192936564, 28.080051929365702], score: [7.600443562318977, 7.600443562319004], verdict: "abbreviation" });
  assert.deepEqual(of(found.types, "ore").score, [0.3151997868774676, 0.3151997868774694]);
  // `mo`, printed 0.30 and above the table's line, is below 3/10 by the equations; `1990s`, printed 0.26, is 0.0256.
  assert.deepEqual([of(found.types, "mo").score, of(found.types, "mo").verdict], [[0.29886327292567166, 0.29886327292567466], "ordinary"]);
  assert.deepEqual(of(found.types, "1990s").score, [0.025594591459909204, 0.025594591459909378]);
  // A threshold inside a score's interval proves neither verdict; exact values go in as texts, numbers or BigInts.
  const verdict = (threshold) => of(table("99/100", threshold).types, "ore").verdict;
  assert.deepEqual(["315199786877467/1000000000000000", "3151997868774685/10000000000000000", "31519978687747/100000000000000"].map(verdict),
    ["abbreviation", "undecided", "ordinary"]);
  assert.deepEqual([table(undefined, -1000000n).abbreviations.length, table("1/2").alternative, table("1/2").threshold], [15, "1/2", "3/10"]);
  // A text, counted by the rule: Python's test holds the same text to a recount.
  const text = "Mr. Lee met Dr. Kay at 5 p.m. (see fig. 2, p. 14). \"Wait...\" she said. The U.S.A. sent Dr. Kay, " +
    "Prof. Lee etc. to St. Ives; Dr. Kay was late. Was it 6 p.m.? It was... The end. No fig. was left, " +
    "no p. unread, and Mr. Lee said: \"Dr. Kay, at 7 p.m. we go.\" They went — at 7 p.m. sharp.";
  const learnt = punktTypes(splitter, text);
  assert.deepEqual([learnt.tokens, learnt.periods, learnt.types.length, learnt.abbreviations], [63, 23, 14, ["dr", "mr", "p", "p.m"]]);
  assert.deepEqual([of(learnt.types, "p.m").logLambda, of(learnt.types, "p.m").score],
    [[7.980721396871023, 7.980721396871066], [2.160146381356068, 2.1601463813560833]]);
  assert.deepEqual([of(learnt.types, "said").withPeriod, of(learnt.types, "said").withoutPeriod], [1, 1]);
  // The fold of two texts is the fold of both, added in turn or merged.
  const half = text.indexOf("The U.S.A.");
  const [fold, left, right] = [new PunktFold(splitter), new PunktFold(splitter), new PunktFold(splitter)];
  fold.add(text.slice(0, half));
  fold.add(text.slice(half));
  left.add(text.slice(0, half));
  right.add(text.slice(half));
  assert.ok(!left.equals(fold));
  left.merge(right);
  assert.ok(left.equals(fold));
  assert.deepEqual([fold.result(), fold.tokens, fold.distinct], [learnt, 63, 38]);
  // The learnt list joins the delivered one, which held `dr` and `mr` already.
  const more = splitter.withAbbreviations(learnt.abbreviations);
  assert.ok(more.text().includes(" dept est p p.m\n"));
  assert.equal(more.digest(), "0bf97c9b910abdcda87671befac7ac52d747ad36ee8ed930def6caf4585226fc");
  const cut = "We met at 6 p.m. Monday came. Fine.";
  const [before, after] = [splitter.split(cut), more.split(cut)];
  assert.deepEqual([before.sentences().length, after.sentences()], [3, ["We met at 6 p.m. Monday came.", "Fine."]]);
  assert.throws(() => splitter.withAbbreviations(["Dr"]), (e) => e.name === "GrammarError" && e.errors[0][0] === 5);
  for (const bad of [[""], ["a b"], "dr", [7]]) assert.throws(() => splitter.withAbbreviations(bad), refusal("OutsideDomain"));
  // Refusals, and counts at the end of u64.
  for (const bad of [0, 1, -1, "3/2"]) assert.throws(() => new PunktFold(splitter, bad), refusal("OutsideDomain"));
  assert.throws(() => new PunktFold(splitter, 0.99), refusal("InexactRefused"));
  // Every exact threshold is taken, of either sign and however small, and is the one the result gives back.
  for (const held of ["1/3", -7, `1/${1n << 100n}`, `1/${3n << 100n}`, 0]) {
    const taken = new PunktFold(splitter, "1/2", held);
    taken.addCounts("x", 1, 0);
    taken.addTokens(1);
    assert.equal(taken.result().threshold, String(held));
  }
  const top = (1n << 64n) - 1n;
  const full = new PunktFold(splitter);
  for (const word of ["", "a b", "Dr", "dr.", "."]) assert.throws(() => full.addCounts(word, 1, 0), refusal("OutsideDomain"));
  for (const bad of [-1, 1.5, "7"]) assert.throws(() => full.addTokens(bad), refusal("OutsideDomain"));
  assert.throws(() => full.addTokens(top + 1n), refusal("Overflow"));
  assert.throws(() => full.merge(new PunktFold(splitter, "1/2")), refusal("OutsideDomain"));
  assert.throws(() => full.addCounts("x", top, 1), refusal("Overflow"));
  full.addCounts("x", top, 0);
  for (const more of [() => full.addCounts("y", 1, 0), () => full.addTokens(1), () => full.add("one more."), () => full.merge(fold)]) {
    assert.throws(more, refusal("Overflow", { operation: "Punkt's type stage" }));
  }
  full.add(" — ");
  const [x] = full.result().types;
  assert.deepEqual([full.tokens, full.distinct, x.withPeriod, x.verdict, x.score[1] < 0], [top, 1, top, "ordinary", true]);
  const long = new PunktFold(splitter);
  long.addCounts("a".repeat(5000), 2 ** 30, 0);
  long.addTokens(2n ** 40n);
  const [far] = long.result().types;
  assert.deepEqual([far.length, far.verdict, far.score[0], far.score[1] > 0], [5000, "ordinary", 0, true]);
  for (const held of [fold, left, right, full, long, more, before, after, splitter]) held.free();
});

test("PunktTypes and PunktType are the types of the record a fold and punktTypes give, field for field", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const types = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/pkg/fastwsp.d.ts"), "utf8");
  const fields = (name) => {
    const declared = types.match(new RegExp(`export type ${name} = \\{([^}]*)\\}`));
    assert.ok(declared, `pkg/fastwsp.d.ts declares the type ${name}`);
    return [...declared[1].matchAll(/(\w+):/g)].map((f) => f[1]);
  };
  const [whole, one] = [fields("PunktTypes"), fields("PunktType")];
  assert.deepEqual(whole, ["tokens", "periods", "alternative", "threshold", "types", "abbreviations", "undecided"]);
  assert.deepEqual(one, ["word", "withPeriod", "withoutPeriod", "length", "internal", "logLambda", "score", "verdict"]);
  const { PunktFold, Splitter, punktTypes } = ground.lex;
  const splitter = Splitter.read(readFileSync(join(here, "lex-splitter.txt"), "utf8"));
  const text = "The dept. met. The dept. agreed. No dept. left.";
  const fold = new PunktFold(splitter);
  fold.add(text);
  const [folded, found] = [fold.result(), punktTypes(splitter, text)];
  fold.free();
  assert.deepEqual(folded, found);
  assert.deepEqual([Object.keys(found), Object.keys(folded)], [whole, whole]);
  assert.ok(found.types.length > 0);
  for (const t of found.types) {
    assert.deepEqual(Object.keys(t), one);
    assert.ok(["abbreviation", "ordinary", "undecided"].includes(t.verdict));
    assert.ok(t.logLambda.length === 2 && t.score.length === 2 && t.score[0] <= t.score[1]);
  }
  assert.match(types, /export function lex_punkt_types\(splitter: Splitter, text: string\): PunktTypes;/);
  assert.match(types, /result\(\): PunktTypes;/);
  const index = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/js/index.d.ts"), "utf8");
  assert.match(index, /namespace lex \{[^}]*type PunktType = m\.PunktType;[^}]*type PunktTypes = m\.PunktTypes;/);
});

test("Dunning's log-likelihood ratio is Python's: the same doubles, which way it leans, a threshold read or left open", () => {
  const { LogLikelihood, logLikelihood, pairLikelihood } = ground.lex;
  const bits = (x) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, x);
    return view.getBigUint64(0).toString(16);
  };
  const top = (1n << 64n) - 1n, half = (1n << 63n) - 1n;
  const held = [];
  const of = (...counts) => {
    const found = logLikelihood(...counts);
    held.push(found);
    return found;
  };
  // The intervals tests/test_lex.py pins, bit for bit: nothing of a platform's mathematical library is in them.
  for (const [counts, ends] of [
    [[30, 100, 10, 100], "4029f16a53639636 4029f16a53639a57"],
    [[110, 2552, 111, 29225], "4070eb8cced486c3 4070eb8cced49c49"],
    [[21, 35775, 17, 811432], "405488d116b7f54d 405488d116c0eb37"],
    [[1, 1, 0, 1], "40062e42fefa39ee 40062e42fefa39f1"],
    [[1n << 62n, half, 1, half], "43db9e1319cf4924 43db9e1319cf49da"],
    [[top, top, 1, top], "44062e42fefa39e2 44062e42fefa39fc"],
  ]) {
    const found = of(...counts);
    assert.ok(found instanceof LogLikelihood);
    const ratio = found.ratio;
    assert.equal([ratio.lo, ratio.hi].map(bits).join(" "), ends);
    assert.equal(found.ordering, 1);
    assert.deepEqual(found.counts.map(BigInt), counts.map(BigInt));
    ratio.free();
  }
  const swiss = of(110, 2552, 111, 29225);
  assert.ok(Object.isFrozen(swiss.counts));
  assert.deepEqual(swiss.counts, [110, 2552, 111, 29225]);
  assert.deepEqual(of(top, top, 1n, top).counts, [top, top, 1, top]);
  // Dunning 1993, Table 2's first row, 270.72 as printed, and the same number with rows and columns exchanged.
  const [rows, columns] = [swiss.ratio, of(110, 221, 2442, 31556).ratio];
  for (const r of [rows, columns]) assert.ok(Math.abs(r.lo - 270.72) < 0.005 && Math.abs(r.hi - 270.72) < 0.005);
  assert.ok(rows.lo <= columns.hi && columns.lo <= rows.hi);
  // Kiss & Strunk 2006, Table 1, with 847,207 tokens: all four pass 30, and only the ordering tells them apart.
  for (const [second, pair, printed, leans] of [[9758, 182, 169.8390, -1], [7643, 71, 298.8915, -1],
    [231, 80, 221.4709, 1], [38, 21, 82.1377, 1]]) {
    const found = pairLikelihood(pair, 35775, second, 847207);
    held.push(found);
    assert.deepEqual(found.counts, [pair, 35775, second - pair, 847207 - 35775]);
    const ratio = found.ratio;
    assert.ok(Math.abs(ratio.lo - printed) < 0.00011 && ratio.hi - ratio.lo < 1e-8);
    assert.deepEqual([found.ordering, found.reaches(30)], [leans, true]);
    assert.ok(found.equals(of(pair, 35775, second - pair, 847207 - 35775)));
    ratio.free();
  }
  // A threshold: reached at the low end, undecided inside the interval, not reached above the high end.
  const up = (x) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, x);
    view.setBigUint64(0, view.getBigUint64(0) + 1n);
    return view.getFloat64(0);
  };
  // A positive normal double as the exact fraction it is: its 53 bits over a power of two.
  const text = (x) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, x);
    const raw = view.getBigUint64(0);
    const [exponent, mantissa] = [Number((raw >> 52n) & 0x7ffn) - 1075, (raw & ((1n << 52n) - 1n)) | (1n << 52n)];
    return exponent >= 0 ? String(mantissa << BigInt(exponent)) : `${mantissa}/${1n << BigInt(-exponent)}`;
  };
  assert.deepEqual([swiss.reaches(text(rows.lo)), swiss.reaches(text(up(rows.lo))), swiss.reaches(text(rows.hi)),
    swiss.reaches(text(up(rows.hi)))], [true, null, null, false]);
  assert.deepEqual([swiss.reaches("788/100"), swiss.reaches(-1), swiss.reaches(`1/${3n << 100n}`),
    swiss.reaches((1n << 127n) - 1n)], [true, true, true, false]);
  assert.throws(() => swiss.reaches(7.88), refusal("InexactRefused"));
  // Equal proportions are exactly 0.
  const equal = of(3, 10, 30n, 100);
  assert.deepEqual([equal.ratio.lo, equal.ratio.hi, equal.ordering, equal.reaches(0), equal.reaches("1/1000000")],
    [0, 0, 0, true, false]);
  assert.equal(of(1, 3, 2, 3).ordering, -1);
  // Refusals, as the crate's.
  const op = { operation: "the log-likelihood ratio" };
  for (const bad of [[0, 0, 1, 2], [1, 2, 0, 0], [3, 2, 1, 2], [1, 2, 3, 2]]) {
    assert.throws(() => logLikelihood(...bad), refusal("OutsideDomain", op));
  }
  for (const bad of [[-1, 2, 1, 2], [1.5, 2, 1, 2], ["1", 2, 1, 2]]) assert.throws(() => logLikelihood(...bad), refusal("OutsideDomain"));
  for (const bad of [[5, 4, 9, 100], [5, 9, 4, 100], [1, 101, 2, 100], [1, 60, 50, 100], [0, 0, 3, 100], [100, 100, 100, 100]]) {
    assert.throws(() => pairLikelihood(...bad), refusal("OutsideDomain", op));
  }
  assert.throws(() => logLikelihood(top - 2n, top, 5, top - 4n), refusal("Overflow", op));
  assert.throws(() => logLikelihood(1, 2, 1, top + 1n), refusal("Overflow"));
  // Totals near 2^64 and proportions that close: the interval is wide, and a threshold inside it is left open.
  const close = of(3, top, 5, top - 4n);
  assert.deepEqual([close.ratio.lo, close.reaches("788/100"), close.reaches(1000000)], [0, null, false]);
  for (const found of held) found.free();
  for (const r of [rows, columns]) r.free();
});

test("Punkt's token stage is Python's: every change of Figure 1, the seeded texts' marks, offsets, counts, refusals", () => {
  const { PunktContext, PunktContextFold, Splitter, pairLikelihood, punktMarks, punktTypes } = ground.lex;
  const here = dirname(fileURLToPath(import.meta.url));
  const splitter = Splitter.read(readFileSync(join(here, "lex-splitter.txt"), "utf8"));
  const held = [splitter];
  const keep = (value) => (held.push(value), value);
  const LIST = ["inc", "etc", "dr"];
  const context = (texts, list = LIST, ...values) => {
    const fold = keep(new PunktContextFold(splitter, list, ...values));
    for (const text of texts) fold.add(text);
    return [fold, keep(fold.result())];
  };
  const shown = (marks) => marks.map((m) => `${m.first}>${m.tag}:${m.reason}`);
  // The text of tests/test_lex.py in which every change of the paper's Figure 1 happens, and its marks.
  let figure = "";
  for (let i = 0; i < 40; i++) {
    figure += "The cat sat with J. Smith and Lee on the mat. However we left it with Lee. " +
      `It rained on the ${1 + i % 28}. Juni and then stopped. `;
  }
  figure += "We wrote to Acme Inc. about it. We wrote to Acme Inc. The cat sat. " +
    "They sold pears etc. However we left. He waited... and left. He waited... The cat sat. " +
    "So it went on ... However we left. We met K. Lee there. See plan B. The cat sat. " +
    "Take vitamin C. and rest. It rained in 1990. The cat sat. See page 7. and rest. " +
    "We met Dr. Smith and Dr. Novak";
  const [fold, found] = context([figure]);
  assert.ok(found instanceof PunktContext);
  assert.deepEqual(found.starters.map((s) => s.word), ["however", "it", "the"]);
  assert.deepEqual(found.collocations.map((c) => [c.first, c.second]), [["##number##", "juni"], ["j", "smith"]]);
  assert.deepEqual([found.ordinals, found.thresholds, found.abbreviations, found.undecided],
    [true, ["197/25", "30"], ["dr", "etc", "inc"], 0]);
  const marks = found.marks(figure);
  const round = ["S>A:collocation", "S>S:type", "S>S:type", "S>A:collocation", "S>S:type"];
  assert.deepEqual(shown(marks).slice(0, 200), Array.from({ length: 200 }, (_, i) => round[i % 5]));
  assert.deepEqual(shown(marks).slice(200), ["A>A:type", "S>S:type", "A>AS:orthographic", "S>S:type", "A>AS:starter",
    "S>S:type", "E>E:type", "S>S:type", "E>ES:orthographic", "S>S:type", "E>ES:starter", "S>S:type", "S>A:initial",
    "S>S:type", "S>S:type", "S>S:type", "S>A:orthographic", "S>S:type", "S>S:type", "S>S:type", "S>A:orthographic",
    "S>S:type", "A>A:type", "A>A:type"]);
  assert.deepEqual(marks[0], { stop: 18, end: 19, first: "S", tag: "A", reason: "collocation", endsSentence: false });
  assert.ok(Object.isFrozen(marks) && Object.isFrozen(marks[0]) && Object.isFrozen(found.starters[0].counts));
  assert.ok(marks.every((m) => m.endsSentence === m.tag.endsWith("S") && figure[m.stop] === "."));
  // A tie's ratio is the pair's, by its four counts.
  const [count, after] = fold.counts("however");
  const however = keep(pairLikelihood(after, fold.sure, count, fold.tokens));
  const ratio = keep(however.ratio);
  assert.deepEqual(found.starters[0], { word: "however", counts: however.counts, ratio: [ratio.lo, ratio.hi] });
  assert.deepEqual(found.collocations[1].counts.slice(0, 2), [40, 40]);
  assert.deepEqual([found.written("the"), found.written("lee"), found.written("12"), found.written("nowhere")],
    [[true, true, false, false], [true, false, true, false], [false, false, false, false], null]);
  assert.deepEqual([found.isStarter("however"), found.isStarter("cat"), found.isStarter("12")], [true, false, false]);
  // With numbers not treated as ordinals, a number with a full stop is a word like any other.
  const [, plain] = context([figure], LIST, undefined, undefined, false);
  const without = shown(plain.marks(figure));
  const changed = without.flatMap((mark, i) => (mark === shown(marks)[i] ? [] : [i]));
  assert.deepEqual(changed, [...Array.from({ length: 40 }, (_, i) => 5 * i + 3), 220]);
  assert.ok(changed.every((i) => without[i] === "S>S:type") && !plain.ordinals && !plain.equals(found));
  // Both stages in one call are the two folds.
  const learnt = punktTypes(splitter, figure).abbreviations;
  assert.deepEqual(punktMarks(splitter, figure), context([figure], learnt)[1].marks(figure));
  assert.deepEqual([punktMarks(splitter, ""), punktMarks(splitter, "No stop here")], [[], []]);
  // An ellipsis standing alone is what follows the full stop before it, and says nothing of it: `Inc.`, `waited...`
  // and `J.` keep the type stage's tag, and the word after the ellipsis decides the ellipsis alone.
  const lone = "We saw the cat. We wrote to Acme Inc. ... The cat sat. He waited... ... The cat left. " +
    "We met J. ... Smith there.";
  const [, alone] = context([lone], ["inc"]);
  assert.deepEqual(shown(alone.marks(lone)), ["S>S:type", "A>A:type", "E>ES:orthographic", "S>S:type", "E>E:type",
    "E>ES:orthographic", "S>S:type", "S>S:type", "E>E:type", "S>S:type"]);
  assert.deepEqual(shown(alone.marks(lone.replaceAll(". ... ", ". "))), ["S>S:type", "A>AS:orthographic", "S>S:type",
    "E>ES:orthographic", "S>S:type", "S>A:initial", "S>S:type"]);
  // The fold counts it the same way: no pair across such an ellipsis.
  const [across] = context(["On 5. ... Mai we met J. ... Smith there."], ["inc"]);
  assert.equal(across.pairs, 0);
  across.add("On 5. Mai we met J. Smith there.");
  assert.equal(across.pairs, 2);

  // The seeded texts of the crate's tests and tests/test_lex.py, by SplitMix64, and the same six digests.
  const WORDS = ["the", "The", "cat", "Cat", "sat", "Smith", "Novak", "j", "J", "b", "7", "12", "1990", "inc", "etc",
    "dr", "Dr", "however", "However", "it", "mat", "and", "u.s", "x"];
  const ENDS = ["", "", "", "", ".", ".", "...", "?", ".\"", "!"];
  const seeded = (seed, tokens) => {
    const mask = (1n << 64n) - 1n;
    let [state, text] = [BigInt(seed), ""];
    for (let i = 0; i < tokens; i++) {
      state = (state + 0x9E3779B97F4A7C15n) & mask;
      let z = state;
      z = ((z ^ (z >> 30n)) * 0xBF58476D1CE4E5B9n) & mask;
      z = ((z ^ (z >> 27n)) * 0x94D049BB133111EBn) & mask;
      const pick = z ^ (z >> 31n);
      if (pick % 23n === 0n) text += "... ";
      else if (text.endsWith(". ") && !text.endsWith(".. ") && pick % 2n === 0n) text += pick % 4n === 0n ? "However " : "It ";
      else text += `${WORDS[Number(pick % 24n)]}${ENDS[Number((pick >> 8n) % 10n)]} `;
    }
    return text;
  };
  const digests = ["f81b343921071d9d6d2eaad6b67dde2e749dc652a0dbe53a5e6dbdcb4c5ba951",
    "7b9afe63cbe22c0aa1ee2ee4b83aadf36071657ebd5434a57b155dd20d1b1e8f",
    "f33edd35da188537de274f1605fed321b398c55a5178eb3bca6355192323c16f",
    "f2421cf5164d07397288cf61560f387966a7ab7f212786adc952b7b172e7c477",
    "ebadf9abc8b9986704a4302870f624deee8857592ae1ff7a07b07bed42e26a62",
    "0056e6986539e3c2a75228633c836ea766fae47cf277db6968d96c9e05bc418e"];
  digests.forEach((digest, seed) => {
    const text = seeded(seed, 400);
    const lines = context([text], [...LIST, "u.s", "b"])[1].marks(text)
      .map((m) => `${m.stop} ${m.end} ${m.first} ${m.tag} ${m.reason}\n`).join("");
    assert.equal(measure.ledger.sha256(new TextEncoder().encode(lines)), digest, `seed ${seed}`);
  });

  // An index is a UTF-16 unit's, as a string's is: neither a byte's nor a character's on this text.
  const mixed = "Élan «vital». Она сказала: \"Да.\" 😀 Он (см. стр. 5) ушёл... ... 𝔘𝔫𝔡 so weiter usw. Конец.";
  const there = context([mixed], ["см", "стр", "usw"])[1].marks(mixed);
  assert.ok(there.every((m) => mixed[m.stop] === "."));
  assert.deepEqual(there.map((m) => [mixed.slice(0, m.end).split(" ").at(-1), m.tag]),
    [["\"Да.\"", "S"], ["(см.", "A"], ["стр.", "A"], ["ушёл...", "E"], ["...", "E"], ["usw.", "A"], ["Конец.", "S"]]);
  assert.equal(there.at(-1).end, mixed.length);
  assert.ok([...mixed].length < mixed.length && mixed.length < new TextEncoder().encode(mixed).length);

  // The counts, and what is left out as in doubt.
  const small = "Stop. Go on? Yes. No! Wait... Go. A. Lee and 7. Mai. It is U.S. law. Go";
  const [counted, said] = context([small], ["u.s"]);
  assert.deepEqual([counted.tokens, counted.sure, counted.distinct, counted.pairs], [17, 5, 13, 2]);
  assert.deepEqual(["go", "a", "7", "123", "wait", "nowhere"].map((w) => counted.counts(w)),
    [[3, 2], [1, 1], [1, 0], [1, 0], [0, 0], [0, 0]]);
  assert.deepEqual([said.tokens, said.sure, said.written("yes"), said.written("on"), said.written("wait")],
    [17, 5, [true, false, false, false], [false, true, false, false], null]);
  // A fold of parts merged is the fold of the whole; folds made with other values do not merge.
  const texts = [figure, small, "We met J. Smith at 5. Then K. Novak came... The end."];
  const list = [...LIST, "u.s"];
  const [whole, all] = context(texts, list);
  const [left] = context([texts[0]], list);
  const [right] = context(texts.slice(1), list);
  left.merge(right);
  const merged = keep(left.result());
  assert.ok(left.equals(whole) && merged.equals(all));
  for (const other of [context([], ["inc"])[0], context([], list, undefined, undefined, false)[0],
    context([], list, "789/100")[0], context([], list, undefined, 31)[0]]) {
    assert.throws(() => left.merge(other), refusal("OutsideDomain", { operation: "Punkt's token stage" }));
  }
  assert.ok(left.equals(whole));

  // A threshold of any size is taken; one a ratio's interval holds proves neither answer and is counted.
  const top = (1n << 127n) - 1n;
  const none = context([figure], LIST, top, top)[1];
  assert.deepEqual([none.starters, none.collocations, none.thresholds], [[], [], [String(top), String(top)]]);
  const most = context([figure], LIST, `1/${top}`, `1/${top}`)[1];
  const below = context([figure], LIST, -top, -top)[1];
  assert.deepEqual([most.starters, most.collocations], [below.starters, below.collocations]);
  assert.ok(most.starters.length > 3 && most.collocations.length > 2);
  // A positive normal double as the exact fraction it is: its 53 bits over a power of two.
  const exactly = (x) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, x);
    const raw = view.getBigUint64(0);
    const [exponent, mantissa] = [Number((raw >> 52n) & 0x7ffn) - 1075, (raw & ((1n << 52n) - 1n)) | (1n << 52n)];
    return exponent >= 0 ? String(mantissa << BigInt(exponent)) : `${mantissa}/${1n << BigInt(-exponent)}`;
  };
  const [lo, hi] = found.collocations[1].ratio;
  assert.ok(lo < hi);
  const open = context([figure], LIST, exactly((lo + hi) / 2))[1];
  assert.deepEqual([open.undecided, open.collocations.some((c) => c.first === "j")], [1, false]);
  // An abbreviation is written as the type stage writes a type; a list is an array of strings; a threshold is exact.
  for (const bad of ["", "a b", "Dr", "dr."]) {
    assert.throws(() => new PunktContextFold(splitter, [bad]), refusal("OutsideDomain"), bad);
  }
  assert.deepEqual(context([], ["u.s", "dr", "dr", "5", "ß", "x²"])[1].abbreviations, ["5", "dr", "u.s", "x²", "ß"]);
  for (const bad of ["dr", [5], undefined, new Uint32Array(2)]) {
    assert.throws(() => new PunktContextFold(splitter, bad), refusal("OutsideDomain"));
  }
  assert.throws(() => new PunktContextFold(splitter, [], 7.88), refusal("InexactRefused"));
  assert.throws(() => new PunktContextFold(splitter, [], 30, 1n << 127n), refusal("Overflow"));
  for (const value of held) value.free();
});

test("Punkt's token stage is Python's where the second scoring found it wrong: a learnt type of any ending, a single letter as written, a numeral with no case, a terminator standing alone", () => {
  const { PunktContextFold, PunktFold, Splitter, punktMarks, punktTypes } = ground.lex;
  const here = dirname(fileURLToPath(import.meta.url));
  const splitter = Splitter.read(readFileSync(join(here, "lex-splitter.txt"), "utf8"));
  const held = [splitter];
  const keep = (value) => (held.push(value), value);
  const context = (texts, list = [], ...values) => {
    const fold = keep(new PunktContextFold(splitter, list, ...values));
    for (const text of texts) fold.add(text);
    return [fold, keep(fold.result())];
  };
  const shown = (marks) => marks.map((m) => `${m.first}>${m.tag}:${m.reason}`);
  const none = [false, false, false, false];
  const upper = [true, false, false, false];

  // The lower case of `İ` is `i` and a combining dot, which is no letter: the type stage learns a type that ends
  // with it, and the token stage takes the learnt list. Each `İ.` is a single letter.
  const dotted = "İ. İ. İ. a b c d e f g h i j k";
  assert.deepEqual(punktTypes(splitter, dotted).abbreviations, ["i\u0307"]);
  assert.deepEqual(shown(punktMarks(splitter, dotted)), ["A>A:initial", "A>A:initial", "A>A:orthographic"]);
  // What is refused of an abbreviation is what the type stage refuses of a type, in the same words; and whatever
  // the type stage takes as a type, the token stage takes as an abbreviation.
  for (const [bad, why] of [["", "is empty or holds a space"], ["a b", "is empty or holds a space"],
    ["Dr", "is not lower-cased"], ["dr.", "is written without its final full stop"]]) {
    assert.throws(() => new PunktContextFold(splitter, [bad]), refusal("OutsideDomain",
      { operation: "Punkt's token stage", reason: `the abbreviation \`${bad}\` ${why}` }), bad);
    const types = keep(new PunktFold(splitter));
    assert.throws(() => types.addCounts(bad, 1, 0), refusal("OutsideDomain",
      { operation: "Punkt's type stage", reason: `the type \`${bad}\` ${why}` }), bad);
  }
  for (const word of ["i\u0307", "di\u0307", ".dr", "(dr", "…", "x²", "٣"]) {
    keep(new PunktFold(splitter)).addCounts(word, 1, 0);
    keep(new PunktContextFold(splitter, [word]));
  }

  // `İ` is one letter and its lower case two characters: a single letter all the same, listed or not.
  const kaya = "We met İ. Kaya there. Then İ. Kaya left. We met I. Kaya too.";
  const [pairs, initials] = context([kaya]);
  assert.equal(pairs.pairs, 2);
  assert.deepEqual(shown(initials.marks(kaya)),
    ["S>A:initial", "S>S:type", "S>A:initial", "S>S:type", "S>A:initial", "S>S:type"]);
  assert.deepEqual(shown(context([kaya], ["i\u0307"])[1].marks(kaya)),
    ["A>A:initial", "S>S:type", "A>A:initial", "S>S:type", "S>A:initial", "S>S:type"]);

  // A numeral of any script is a number: the one number type, with no case, and never a single letter. A text is
  // marked the same whichever of them stands where `5` stood.
  const withNumeral = (numeral) => `It rained on the ${numeral}. Juni and then stopped. We left. `.repeat(40) +
    `See page ${numeral}. and rest. Then ${numeral}. Smith came. It is ${numeral}`;
  const plain = withNumeral("5");
  const [fold5, context5] = context([plain]);
  const want = shown(context5.marks(plain));
  assert.ok(want.includes("S>A:collocation") && want.includes("S>A:orthographic"));
  const off5 = shown(context([plain], [], undefined, undefined, false)[1].marks(plain));
  assert.ok(off5.every((m) => m === "S>S:type"));
  for (const numeral of ["Ⅷ", "ⅷ", "〇", "٥", "Ⅷ〇"]) {
    const text = withNumeral(numeral);
    const [fold, found] = context([text]);
    assert.deepEqual(shown(found.marks(text)), want, numeral);
    assert.deepEqual([fold.counts(numeral), fold.counts("##number##")], [fold5.counts("5"), fold5.counts("5")], numeral);
    assert.deepEqual([fold.distinct, fold.pairs], [fold5.distinct, fold5.pairs], numeral);
    assert.deepEqual([found.written(numeral), found.written("5")], [none, none], numeral);
    assert.deepEqual(found.collocations.map((c) => [c.first, c.second]),
      context5.collocations.map((c) => [c.first, c.second]), numeral);
    assert.deepEqual(shown(context([text], [], undefined, undefined, false)[1].marks(text)), off5, numeral);
  }

  // A terminator standing alone (a question mark set apart by a space, a full stop on its own) is no token and gets
  // no mark; what follows it is in doubt, as after the same mark written against its word.
  const detached = "Is it so ? Yes it is ! Yes we do . Then we left";
  const attached = "Is it so? Yes it is! Yes we do. Then we left";
  const [apart, saidApart] = context([detached]);
  const [joined, saidJoined] = context([attached]);
  for (const word of ["yes", "it", "then"]) assert.deepEqual(saidApart.written(word), saidJoined.written(word), word);
  assert.deepEqual([saidApart.written("yes"), saidApart.written("then")], [upper, upper]);
  assert.deepEqual([apart.tokens, apart.sure, joined.tokens, joined.sure], [12, 0, 12, 1]);
  assert.deepEqual(saidApart.marks(detached), []);
  // No pair is counted across one, and the full stop before one keeps its tag.
  assert.equal(context(["On 5 ! Mai we met J ? Smith there."], ["inc"])[0].pairs, 0);
  const set = "We saw the cat. We wrote to Acme Inc. ! The cat sat. We met J. ? Smith there.";
  assert.deepEqual(shown(context([set], ["inc"])[1].marks(set)),
    ["S>S:type", "A>A:type", "S>S:type", "S>S:type", "S>S:type"]);
  // A token with no letter, numeral or terminator is still nothing at all.
  const dashed = "We saw the cat. We wrote to Acme Inc. — The cat sat.";
  assert.deepEqual(shown(context([dashed], ["inc"])[1].marks(dashed)), ["S>S:type", "A>AS:orthographic", "S>S:type"]);
  for (const value of held) value.free();
});

test("PunktMark is the type of a mark's record, and a starter and a collocation are the records their getters declare, field for field", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const types = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/pkg/fastwsp.d.ts"), "utf8");
  const fields = (what, pattern) => {
    const declared = types.match(pattern);
    assert.ok(declared, `pkg/fastwsp.d.ts declares ${what}`);
    return [...declared[1].matchAll(/(\w+):/g)].map((f) => f[1]);
  };
  const mark = fields("the type PunktMark", /export type PunktMark = \{([^}]*)\}/);
  // A starter and a collocation are Rust's tuples: no type of their own, the record written at the getter.
  const [starter, collocation] = ["starters", "collocations"].map((getter) =>
    fields(`the records ${getter} gives`, new RegExp(`readonly ${getter}: readonly \\{([^}]*)\\}\\[\\];`)));
  assert.deepEqual(mark, ["stop", "end", "first", "tag", "reason", "endsSentence"]);
  assert.deepEqual(starter, ["word", "counts", "ratio"]);
  assert.deepEqual(collocation, ["first", "second", "counts", "ratio"]);
  const { PunktContextFold, Splitter, punktMarks } = ground.lex;
  const splitter = Splitter.read(readFileSync(join(here, "lex-splitter.txt"), "utf8"));
  const text = "We saw J. Lee. ".repeat(30) + "Then we left. ".repeat(30) + "We wrote to Acme Inc. Then we left.";
  const fold = new PunktContextFold(splitter, ["inc"]);
  fold.add(text);
  const found = fold.result();
  const marks = found.marks(text);
  assert.ok(marks.length === 92 && found.starters.length > 0 && found.collocations.length > 0);
  for (const m of [...marks, ...punktMarks(splitter, text)]) assert.deepEqual(Object.keys(m), mark);
  for (const s of found.starters) assert.deepEqual(Object.keys(s), starter);
  for (const c of found.collocations) assert.deepEqual(Object.keys(c), collocation);
  assert.deepEqual(found.starters.map((s) => s.word), ["then"]);
  assert.deepEqual(found.collocations.map((c) => [c.first, c.second]), [["j", "lee"]]);
  assert.deepEqual([marks.at(-2).tag, marks.at(-2).reason], ["AS", "starter"]);
  for (const value of [fold, found, splitter]) value.free();
  assert.match(types, /export function lex_punkt_marks\(splitter: Splitter, text: string\): readonly PunktMark\[\];/);
  assert.match(types, /marks\(text: string\): readonly PunktMark\[\];/);
  const index = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/js/index.d.ts"), "utf8");
  assert.match(index, /namespace lex \{[^}]*type PunktMark = m\.PunktMark;/);
  for (const file of [types, index]) assert.doesNotMatch(file, /PunktStarter|PunktCollocation/);
});

test("TextTiling's block scores and depth stage are Python's, a text of two subjects cut where it changes", () => {
  const { Splitter, Tiling, Vocabulary, blockScores, tile } = ground.lex;
  assert.deepEqual(blockScores([0, null, 0, 1, 1, 1], 2, 2, 16), ["20724", "29308"]);
  assert.deepEqual(blockScores([1, 2, 3], 3, 2, 16), []);
  for (const [w, k, f] of [[0, 1, 16], [1, 0, 16], [1, 1, 63]]) {
    assert.throws(() => blockScores([1, 2], w, k, f), refusal("OutsideDomain"));
  }
  const smoothed = tile([5, 3, 1, 3, 5, 4, 2, 4], 2, 1, "conservative", 1);
  assert.ok(smoothed instanceof Tiling);
  assert.deepEqual([smoothed.smoothed, smoothed.depths, smoothed.boundaries],
    [["4", "3", "7/3", "3", "4", "11/3", "10/3", "3"], ["0", "1", "10/3", "1", "0", "1/3", "2/3", "1"], [2, 7]]);
  // Gaps on a slope have depth but no valley lies there, nor at a step of equal scores on a slope; the first and last
  // gaps are half a valley when the scores climb from them.
  assert.deepEqual(tile([5, 3, 1, 3, 5, 4, 2, 4], 0, 0, "liberal", 1).boundaries, [2, 6]);
  assert.deepEqual(tile([5, 3, 1, 3, 5, 4, 2, 4], 0, 0, "liberal", 5).boundaries, [2]);
  assert.deepEqual(tile(["0", 2n, 3, 6, 5, 2], 0, 0, "liberal", 1).boundaries, [0, 5]);
  assert.deepEqual(tile([2, 2, 4, 6, 2], 0, 0, "conservative", 1).boundaries, [0, 4]);
  assert.deepEqual(tile([8, 4, 4, 0, 8], 0, 0, "liberal", 1).boundaries, [3]);
  // A valley's depth exactly at the cutoff does not exceed it, in exact texts and BigInts as in whole numbers.
  assert.deepEqual(tile([5, "6", 3, 2n, 2, 0], 0, 0, "liberal", 1).boundaries, [5]);
  assert.deepEqual(tile([5, 6, 3, 2, 2, 0], 0, 0, 0n, 1).boundaries, [0, 5]);
  assert.deepEqual(tile([5, 6, 2, 4, 0], 0, 0, "conservative", 1).boundaries, [2, 4]);
  // A fixed depth, as a whole number, a BigInt or an exact text.
  assert.deepEqual([3, "9/2", 5n, 8].map((at) => tile([5, 3, 1, 3, 5, 4, 2, 4], 0, 0, at, 1).boundaries),
    [[2, 6], [2, 6], [2], []]);
  assert.throws(() => tile([1, 2, 3], 3, 1, "liberal", 1), refusal("OutsideDomain"));
  assert.throws(() => tile([1, 2, 3], 2, 1, "loose", 1), refusal("OutsideDomain"));
  assert.throws(() => tile([1, 2, 3], 2, 1, 0.5, 1), refusal("InexactRefused"));
  assert.throws(() => tile([1.5], 0, 0, "liberal", 1), refusal("InexactRefused"));
  assert.throws(() => tile([String(2n ** 126n), 0, String(2n ** 126n)], 0, 0, "liberal", 1), refusal("Overflow"));
  // The text tests/test_lex.py cuts: the same tokens, scores and boundaries.
  const here = dirname(fileURLToPath(import.meta.url));
  const text = "The river runs to the sea. The river carries water and stones. Water in the river is cold. " +
    "Stones in the water shine. The sea takes the river water. " +
    "The engine burns fuel. The engine turns the wheel and the wheel turns the axle. Fuel feeds the engine. " +
    "The axle and the wheel carry the load. An engine needs fuel.";
  const stop = new Set(["the", "to", "and", "in", "is", "an"]);
  const words = Splitter.read(readFileSync(join(here, "lex-splitter.txt"), "utf8")).words(text);
  const vocabulary = new Vocabulary([...new Set(words.filter((w) => !stop.has(w)))].sort());
  const scores = blockScores(words.map((w) => (stop.has(w) ? null : vocabulary.index(w))), 6, 2, 16);
  assert.deepEqual(scores, ["22816", "38617", "46106", "20958", "0", "26346", "29192", "41283", "21845"]);
  const tiling = tile(scores, 2, 1, "conservative", 3);
  assert.equal(tiling.depths[4], "36584");
  assert.deepEqual(tiling.boundaries, [0, 4]);
});

test("BM25 over a collection folded by its counts is Python's, as decimal text", () => {
  const { Collection } = measure.rank;
  const docs = [[0, 1, 2, 0], [1, 3, 4], [0, 4, 4, 4, 2], [5], [1, 2, 3, 6, 6]];
  const c = new Collection();
  for (const d of docs) c.add(d);
  assert.deepEqual([c.documents, c.length, c.terms, [0, 1, 2, 3, 4, 5, 6, 7].map((t) => c.containing(t))],
    [5, 18, 7, [2, 3, 3, 2, 2, 1, 1, 0]]);
  assert.deepEqual(docs.map((d) => c.bm25([0, 4, 6], d, "6/5", "3/4", 16)), ["19280", "15518", "33449", "0", "58519"]);
  assert.deepEqual(docs.map((d) => c.bm25([0, 4, 6], d, 2n, "1/2", 24)),
    ["3961999", "2874391", "6937014", "0", "12117535"]);
  assert.equal(c.bm25([1, 1, 2], docs[4], 0, 1, 16), "-95439");
  assert.equal(c.bm25([0, 4, 6], [0, 4, 6, 9], "6/5", "3/4", 16), "72823");
  // Any split of the same documents, merged, is the same collection.
  const [left, right] = [new Collection(), new Collection()];
  for (const d of docs.slice(0, 2)) left.add(d);
  for (const d of docs.slice(2)) right.add(d);
  right.merge(left);
  assert.ok(right.equals(c));
  for (const [k1, b, f] of [["-1/2", "3/4", 16], [1, "5/4", 16], [1, 0, 49]]) {
    assert.throws(() => c.bm25([0], [0], k1, b, f), refusal("OutsideDomain"));
  }
  assert.throws(() => new Collection().bm25([0], [0], 1, 0, 16), refusal("OutsideDomain"));
  assert.throws(() => c.bm25([0], [0], 1.2, "3/4", 16), refusal("InexactRefused"));
  assert.throws(() => c.add([0, -1]), refusal("OutsideDomain"));
  // rank: the scores highest first, a tie to the lower index, each a frozen [index, score].
  const ranked = c.rank([0, 4, 6], docs, "6/5", "3/4", 16);
  assert.deepEqual(ranked, [[4, "58519"], [2, "33449"], [0, "19280"], [1, "15518"], [3, "0"]]);
  assert.ok(Object.isFrozen(ranked) && Object.isFrozen(ranked[0]));
  assert.deepEqual(c.rank([0, 4, 6], docs, "6/5", "3/4", 16, 2), [[4, "58519"], [2, "33449"]]);
  assert.deepEqual(c.rank([0, 4, 6], docs, "6/5", "3/4", 16, 0), []);
  assert.deepEqual(c.rank([0, 9], [[1], [2], [1]], 1, 0, 8), [[0, "0"], [1, "0"], [2, "0"]]);
  assert.throws(() => c.rank([0], [], 1, "5/4", 16), refusal("OutsideDomain"));
  assert.throws(() => new Collection().rank([0], [], 1, 0, 16), refusal("OutsideDomain"));
  assert.throws(() => c.rank([0], [[0, -1]], 1, 0, 16), refusal("OutsideDomain"));
});

test("naive Bayes counted as a fold scores as Python's, as decimal text, and its network decides", () => {
  const { NaiveBayesFold } = make.data;
  const { decide, forward } = ground.net;
  const docs = [[[0, 1, 1, 2], 0], [[0, 0, 3], 0], [[2, 4, 4], 1], [[4, 5, 5, 2], 1], [[1, 4], 2], [[7, 3, 3], 2]];
  const f = new NaiveBayesFold(6, 3);
  for (const [d, c] of docs) f.add(d, c);
  assert.deepEqual([f.terms, f.classes, f.documents, f.tokens, f.outside, f.distinct, f.count(0, 0), f.count(2, 7)],
    [6, 3, [2, 2, 2], [7, 7, 4], 1, 10, 3, 0]);
  assert.deepEqual(f.scores([1, 4, 4, 9, 2], 16), ["-904516", "-707908", "-778089"]);
  assert.deepEqual(f.scores([0, 0, 3], 24), ["-128954410", "-212840490", "-167198118"]);
  assert.deepEqual(f.scores([], 8), ["-406", "-406", "-406"]);
  const net = f.network(16);
  assert.deepEqual(forward(net, [0, 1, 1, 0, 2, 0]), ["-904516", "-707908", "-778089"]);
  assert.equal(decide(net, [0, 1, 1, 0, 2, 0]), 1);
  // Any split of the same documents, merged, is the same fold.
  const [left, right] = [new NaiveBayesFold(6, 3), new NaiveBayesFold(6, 3)];
  for (const [d, c] of docs.slice(0, 3)) left.add(d, c);
  for (const [d, c] of docs.slice(3)) right.add(d, c);
  right.merge(left);
  assert.ok(right.equals(f));
  assert.throws(() => new NaiveBayesFold(0, 2), refusal("OutsideDomain"));
  assert.throws(() => f.add([0], 3), refusal("OutsideDomain"));
  assert.throws(() => f.scores([0], 49), refusal("OutsideDomain"));
  assert.throws(() => f.merge(new NaiveBayesFold(5, 3)), refusal("OutsideDomain"));
  const unseen = new NaiveBayesFold(3, 2);
  unseen.add([0], 0);
  assert.throws(() => unseen.network(8), refusal("OutsideDomain"));
});

test("the refusals of two folds count their classes and categories in plain words", () => {
  const { NaiveBayesFold } = make.data;
  const { InterCoderFold } = measure.stat;
  const said = (call, reason) => assert.throws(call, refusal("OutsideDomain", { reason }));
  const [one, two] = [new NaiveBayesFold(3, 1), new NaiveBayesFold(3, 2)];
  said(() => one.add([0], 1), "class 1; the fold has 1 class");
  said(() => two.add([0], 2), "class 2; the fold has 2 classes");
  said(() => two.merge(new NaiveBayesFold(1, 3)), "a fold of 1 term and 3 classes merged into one of 3 terms and 2 classes");
  said(() => two.merge(one), "a fold of 3 terms and 1 class merged into one of 3 terms and 2 classes");
  const [k1, k2] = [new InterCoderFold(1), new InterCoderFold(2)];
  said(() => k1.add(1, 0), "the label 1 is past the 1 category");
  said(() => k2.add(0, 2), "the label 2 is past the 2 categories");
  said(() => k2.merge(new InterCoderFold(3)), "a fold of 3 categories merged into one of 2 categories");
  said(() => k2.merge(k1), "a fold of 1 category merged into one of 2 categories");
});

test("a gain's intervals, an enclosure and a logarithm are pinned to the bit, as Python's are", () => {
  const { splitGain, informationGain } = measure.stat;
  const { Interval, Rational, log2Fixed } = ground.num;
  const bits = (x) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, x);
    return view.getBigUint64(0).toString(16);
  };
  const top = (1n << 64n) - 1n, half = 1n << 63n;
  for (const [g, ends] of [
    [splitGain([1, 2, 3, 4, 5]), "400f414fdb498220 400f414fdb498230 3ffc1f4615f992d5 3ffc1f4615f992e7 400131acd04cb8ac 400131acd04cb8c6"],
    [informationGain([[2, 3], [4, 0], [3, 2]]), "3fee16d2942c1b46 3fee16d2942c1bc7 3fe63172b364e764 3fe63172b364e7ae 3fcf957f831cce64 3fcf957f831cd18a"],
    [splitGain([top - 1n, 1n]), "404fffffffffffff 4050000000000001 404fffffffffffff 4050000000000001 0 3d00020000000000"],
    [informationGain([[half, 0n], [0n, half - 1n]]), "3fefffffffffffd0 3ff0000000000018 0 0 3fefffffffffffd0 3ff0000000000018"],
  ]) {
    assert.equal([g.prior.lo, g.prior.hi, g.posterior.lo, g.posterior.hi, g.gain.lo, g.gain.hi].map(bits).join(" "), ends);
  }
  const m = (1n << 127n) - 1n;
  for (const [n, d, ends] of [
    [1n, 3n, "3fd5555555555555 3fd5555555555556"],
    [(1n << 60n) - 1n, 1n, "43afffffffffffff 43b0000000000000"],
    [1n, m, "3800000000000000 3800000000000001"],
    [m, 1n, "47dfffffffffffff 47e0000000000000"],
    [-m - 1n, 1n, "c7e0000000000000 c7e0000000000000"],
    [1n, ((1n << 53n) + 3n) << 22n, "3b3ffffffffffffd 3b3ffffffffffffe"],
    [-7n, 1n << 70n, "bbbc000000000000 bbbc000000000000"],
    [5n, (1n << 61n) + 1n, "3c43ffffffffffff 3c44000000000000"],
  ]) {
    const i = Interval.of(new Rational(n, d));
    assert.equal([i.lo, i.hi].map(bits).join(" "), ends);
  }
  for (const [n, d, r] of [
    [m, 1n, "35747322042253311"],
    [1n, m, "-35747322042253312"],
    [m, m - 1n, "0"],
    [3n, 1n << 100n, "-27701370388087850"],
    [top, 1n, "18014398509481983"],
    [12345678901234567890123n, 98765n, "15986290239400439"],
  ]) assert.equal(log2Fixed(new Rational(n, d), 48), r);
});

test("a logarithm and a cosine in fixed point are Python's, as decimal text", () => {
  const { Rational, cosFixed, log2Fixed } = ground.num;
  assert.equal(log2Fixed("3/2", 16), "38336");
  assert.equal(log2Fixed(new Rational(1, 2n ** 100n), 48), String(-100n << 48n));
  assert.equal(log2Fixed(1024, 10), "10240");
  assert.deepEqual([cosFixed(0, 2, 3, 16), cosFixed(4, 4, 4, 16), cosFixed(-4, 4, 4, 16), cosFixed(-3, 9, 1, 8)],
    ["0", "65536", "-65536", "-256"]);
  assert.equal(cosFixed(7n, 7n, 7n, 62), String(1n << 62n));
  for (const [x, f] of [[0, 16], [-1, 16], [1, 49]]) assert.throws(() => log2Fixed(x, f), refusal("OutsideDomain"));
  assert.throws(() => log2Fixed(0.1, 16), refusal("InexactRefused"));
  for (const args of [[1, 0, 1, 16], [3, 2, 4, 16], [1, 1, 1, 63]]) {
    assert.throws(() => cosFixed(...args), refusal("OutsideDomain"));
  }
  const big = 2n ** 127n - 1n;
  assert.throws(() => cosFixed(big, big, big, 16), refusal("Overflow"));
});

test("int8 codes of vectors are Python's: the codes, the scales, the bytes and the exact similarity", () => {
  const { Int8Vectors } = ground.vec;
  const v = Int8Vectors.fromF64(3, new Float64Array([1, 2, 3, 100, 200, 300, -3, 0.5, 0]));
  assert.deepEqual([v.length, v.dim, [...v.row(0)], v.scale(0)], [3, 3, [42, 85, 127], [12681991, -29]]);
  assert.deepEqual([...v.row(1)], [...v.row(0)]);
  assert.equal(v.cosine(0, v, 1, 16), "65536");
  assert.deepEqual([v.codeDot(0, v, 2), v.cosine(0, v, 2, 16)], [-3549n, "-11400"]);
  assert.equal(v.similarity(0, v, 2), "-570795946924763469/288230376151711744");
  assert.equal(v.bound(0, v, 2), "129792146849333367/1152921504606846976");
  assert.equal(v.digest(), "553f9247205e872f704ebdc17f2273256ae5b22afa6ba8169996e47766edb49c");
  // An array of numbers and a Float32Array read the same values; counts read as whole numbers.
  assert.equal(Int8Vectors.fromF64(3, [1, 2, 3, 100, 200, 300, -3, 0.5, 0]).digest(), v.digest());
  const f = Int8Vectors.fromF64(2, new Float32Array([0.1, -0.2]));
  assert.deepEqual([[...f.row(0)], f.scale(0)], [[63, -127], [13527457, -33]]);
  const w = Int8Vectors.fromI64(2, new BigInt64Array([5n, -7n, 0n, 0n]));
  assert.deepEqual([[...w.codes()], w.scale(1)], [[91, -127, 0, 0], [0, 0]]);
  assert.deepEqual([...w.bytes()], [105, 110, 116, 56, 32, 50, 32, 50, 32, 32, 32, 32, 32, 32, 32, 10, 136, 195, 225, 0,
    228, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 91, 129, 0, 0]);
  assert.equal(w.digest(), "af2b2a5377282153f8d587759415e07fdf321a858b9b3f1a37d38348d19f710a");
  assert.equal(Int8Vectors.read(w.bytes()).digest(), w.digest());
  assert.equal(Int8Vectors.fromI64(2, [5, -7n, 0, 0]).digest(), w.digest());
  assert.deepEqual([...Int8Vectors.fromI64(2, [-(2n ** 63n), 2n ** 63n - 1n]).row(0)], [-127, 127]);
  for (const [dim, values] of [[0, []], [2, [1, 2, 3]], [1, [NaN]], [1, [Infinity]], [1, ["1"]]]) {
    assert.throws(() => Int8Vectors.fromF64(dim, values), refusal("OutsideDomain"));
  }
  assert.throws(() => Int8Vectors.fromI64(1, [2n ** 63n]), refusal("Overflow"));
  // Sparse rows, as hashedCounts gives them, are the vectors their values written out give, as in Python.
  const rows = [ground.lex.hashedCounts(["the", "cat", "sat", "on", "the", "mat"], 16), [], [[0, -(2n ** 63n)], [5, 2n ** 63n - 1n]],
    [[3, 7], [4, 0], [15, -2]]];
  const dense = new BigInt64Array(16 * rows.length);
  rows.forEach((row, r) => { for (const [i, v] of row) dense[16 * r + Number(i)] = BigInt(v); });
  assert.equal(Int8Vectors.fromSparse(16, rows).digest(), Int8Vectors.fromI64(16, dense).digest());
  assert.equal(Int8Vectors.fromSparse(4, []).length, 0);
  for (const [dim, wrong] of [[0, []], [3, [[[3, 1]]]], [3, [[[-1, 1]]]], [3, [[[1, 1], [1, 2]]]], [3, [[], [[2, 1], [0, 2]]]], [3, [[[1]]]]]) {
    assert.throws(() => Int8Vectors.fromSparse(dim, wrong), refusal("OutsideDomain"));
  }
  assert.throws(() => Int8Vectors.fromSparse(2, [[[0, 2n ** 63n]]]), refusal("Overflow"));
  // All cosines to one vector in one call: each one cosine gives, null for a vector of zeros.
  const set = Int8Vectors.fromI64(3, [1, 2, 3, 0, 0, 0, -3, 5, 7, 100, -100, 1]);
  const one = Int8Vectors.fromI64(3, [2, -1, 4]);
  assert.deepEqual(one.cosines(0, set, 16), [0, 1, 2, 3].map((j) => (j === 1 ? null : one.cosine(0, set, j, 16))));
  assert.throws(() => set.cosines(1, one, 16), refusal("OutsideDomain"));
  assert.throws(() => one.cosines(0, set, 63), refusal("OutsideDomain"));
  assert.throws(() => w.cosine(1, w, 0, 16), refusal("OutsideDomain"));
  assert.throws(() => v.codeDot(0, w, 0), refusal("OutsideDomain"));
  assert.throws(() => Int8Vectors.read(w.bytes().slice(1)), refusal("OutsideDomain"));
  const tiny = Int8Vectors.fromF64(1, [1e-30]);
  assert.throws(() => tiny.similarity(0, tiny, 0), refusal("Overflow"));
});

test("each count kept as a list has a fold beside it, with the bytes Python writes", () => {
  const { AgreementFold, SupportFold } = law.table;
  const { Lookup, ObservedFold } = make.data;
  const { Reply, SelectiveFold, SelectiveLeanFold, SelectivePairedFold } = measure.stat;
  const sha = (bytes) => measure.ledger.sha256(bytes);
  const points = table.points;
  const { Block } = ground.block;
  const blocks = (ps) => [Block.fromRationals([ps.length, ps[0][0].length], ps.flatMap(([x]) => x)),
    Block.fromI32([ps.length], ps.map(([, y]) => y))];
  // Agreement: one point at a time, a list, a block, two folds merged and a fold read back are one fold.
  const one = new AgreementFold(bias, "float");
  for (const [x, y] of points) one.add(x, y);
  const halves = [new AgreementFold(bias, "float"), new AgreementFold(bias, "float")];
  halves[0].addAll(points.slice(0, 200));
  halves[1].addAll(points.slice(200));
  halves[0].merge(halves[1]);
  assert.deepEqual([one.result(), one.seen, one.kept, one.keep], ["11/32", 512, 512, "all"]);
  assert.equal(halves[0].digest(), one.digest());
  const stacked = new AgreementFold(bias, "float");
  stacked.addBlock(...blocks(points));
  assert.equal(stacked.digest(), one.digest());
  assert.throws(() => stacked.addBlock(blocks(points.slice(0, 3))[0], Block.fromI32([3], [0, -1, 2])),
    refusal("OutsideDomain", { reason: "class 1 is -1; it is a whole number from 0" }));
  assert.equal(stacked.seen, 512);
  assert.equal(one.digest(), "3e954a62bc3324f5233b1795719c505e63c28f39931025515ef12153a0880738");
  assert.equal(sha(one.bytes()), one.digest());
  assert.deepEqual(AgreementFold.read(one.bytes()).bytes(), one.bytes());
  const twos = new AgreementFold(bias, undefined, "only class 2");
  twos.addAll(points);
  assert.deepEqual([twos.result(), twos.seen, twos.kept], ["0", 512, 189]);
  assert.equal(twos.digest(), "cad38f28759d2788f988b03df7c2e73a2cdabd38612e6612f379318286a10029");
  assert.throws(() => new AgreementFold(bias, "exact", "commonest 2"),
    refusal("OutsideDomain", { operation: "an agreement fold",
      reason: "it keeps all or only what matches, not commonest 2" }));
  assert.throws(() => new AgreementFold(bias).result(), refusal("OutsideDomain", { reason: "there are no points" }));
  // Support: the parts of a split, and the last 10 points.
  const s = make.data.split(table, SEED, 16);
  const parts = [s.aim, s.select, s.report];
  const where = new SupportFold(ref, table.domain, 3);
  parts.forEach((part, p) => where.addAll(part, p));
  assert.deepEqual(where.result(), law.table.support(ref, table.domain, parts));
  assert.equal(where.digest(), "a1b5cd1c055677db781c426048237350580a3e987e4abb025972d57b72865c99");
  const last = new SupportFold(ref, table.domain, 1, "last 10");
  for (const [x] of points) last.add(x, 0);
  assert.deepEqual(last.result(), law.table.support(ref, table.domain, [points.slice(-10)]));
  assert.deepEqual([last.seen, last.kept, last.keep], [512, 10, "last 10"]);
  assert.equal(last.digest(), "efe54abd82548c8ddc0850e98592e71ecda998c25e5cf5e649136f8737ed82e0");
  // Teaching by counting, then compiling: the observed lookup, and the report part refused.
  const domain = [[0, 1, 2, 3], [0, 1, 2, 3]];
  const labelled = (n) => Array.from({ length: n }, (_, i) =>
    [[i % 4, Math.floor(i / 4) % 4], (i % 4 + Math.floor(i / 4) % 4 + (i % 7 === 0 ? 1 : 0)) % 3]);
  const taught = new ObservedFold(domain, ["a", "b", "c"]);
  taught.addAll(labelled(60), "aim");
  for (const [x, y] of labelled(100).slice(60)) taught.add(x, y, "select");
  const lookup = taught.result();
  const want = make.data.fromPoints(domain, ["a", "b", "c"], labelled(100));
  assert.ok(lookup instanceof Lookup);
  assert.deepEqual([lookup.ceiling, lookup.slack, lookup.default, lookup.rules.length], [want.ceiling, "0", 0, 16]);
  assert.deepEqual(lookup.rules[0], [[[["1", "0"], "==", "0"], [["0", "1"], "==", "0"]], 0]);
  assert.ok(lookup.reference.equals(want.table.reference));
  assert.deepEqual(lookup.conflicts, want.conflicts);
  assert.equal(taught.digest(), "ca3d787a25bb93155cdd81545c64f15f3f2a23e998b4e1a8bc401bd006052e35");
  const stackedTaught = new ObservedFold(domain, ["a", "b", "c"]);
  stackedTaught.addBlock(...blocks(labelled(60)), "aim");
  stackedTaught.addBlock(...blocks(labelled(100).slice(60)), "select");
  assert.equal(stackedTaught.digest(), taught.digest());
  assert.throws(() => stackedTaught.addBlock(...blocks(labelled(1)), "report"),
    refusal("OutsideDomain", { reason: "the report part never teaches" }));
  assert.throws(() => taught.add([0, 0], 1, "report"),
    refusal("OutsideDomain", { reason: "the report part never teaches" }));
  assert.throws(() => new ObservedFold(domain, ["a", "b", "c"], "only role report"),
    refusal("OutsideDomain", { reason: "the report part never teaches" }));
  assert.equal(taught.seen, 100);
  const common = new ObservedFold(domain, ["a", "b", "c"], "commonest 5");
  common.addAll(labelled(200), "aim");
  const bounded = common.result();
  assert.deepEqual([common.seen, common.kept, bounded.ceiling, bounded.slack], [200, 2, "1/100", "99/100"]);
  assert.equal(common.digest(), "7bb114050f8f677a0ece01a9a8d617c75b7a409a1a905dd4700ce48932781d16");
  // Two folds that keep the k commonest merge as Agarwal et al. (2012, §2, Theorem 1) merge them:
  // k = 2, {a: 5, b: 3} and {a: 2, c: 4} add to {a: 7, b: 3, c: 4}, and the third largest, 3, comes
  // off every count. The bytes are Python's.
  const k2 = (points) => {
    const f = new ObservedFold([[0, 1, 2]], ["n", "y"], "commonest 2");
    f.addAll(points, "aim");
    return f;
  };
  const [a, b, c] = [[[0], 0], [[1], 0], [[2], 1]];
  const times = (p, n) => Array.from({ length: n }, () => p);
  const left = k2([...times(a, 5), ...times(b, 3)]);
  left.merge(k2([...times(a, 2), ...times(c, 4)]));
  const merged = left.result();
  assert.deepEqual([left.seen, left.kept, merged.default, merged.ceiling, merged.slack, merged.rules.length],
    [14, 5, 0, "5/14", "9/14", 2]);
  assert.equal(left.digest(), "60c110c29644f531d97bded4ed144b685e24d37250a717df3b3da485423f7551");
  assert.deepEqual(ObservedFold.read(left.bytes()).bytes(), left.bytes());
  const fits = k2([...times(a, 2), b]);
  fits.merge(k2(times(b, 2)));
  assert.deepEqual(fits.bytes(), k2([...times(a, 2), ...times(b, 3)]).bytes(), "nothing dropped: one pass");
  const top = 2n ** 64n - 1n;
  const field = (n, v) => `${n} ${v.length}\n${v}\n`;
  const big = ObservedFold.read(new TextEncoder().encode([["record", "observed-fold"], ["keep", "commonest 2"],
    ["values", "0 1 2"], ["class", "n"], ["class", "y"], ["totals", `${top} 0`], ["drops", `${top / 3n}`],
    ["seen", `${top}`]].map(([n, v]) => field(n, v)).join("")));
  const was = big.bytes();
  assert.throws(() => big.merge(fits), refusal("Overflow", { operation: "an observed fold" }));
  assert.deepEqual(big.bytes(), was);
  assert.throws(() => common.merge(left), refusal("OutsideDomain", { operation: "an observed fold" }));
  // Counts of a classifier that may abstain.
  const answers = Array.from({ length: 60 }, (_, i) =>
    i % 4 === 0 ? null : (i % 4 < 3 ? Math.floor(i / 2) % 3 : (Math.floor(i / 2) + 1) % 3));
  const others = Array.from({ length: 60 }, (_, i) =>
    i % 5 === 0 ? null : (i % 5 < 3 ? Math.floor(i / 2) % 3 : (Math.floor(i / 2) + 2) % 3));
  const key = Array.from({ length: 60 }, (_, i) => Math.floor(i / 2) % 3);
  const all = new SelectiveFold();
  all.addAll(answers, key);
  assert.deepEqual(all.result(), measure.stat.selective(answers, key));
  assert.equal(all.digest(), "a976325e2b8adcb9b7c2cd32d20887f8ff0a4d22a22992586876e6b3abc194e5");
  const asks = new SelectiveFold("only form ask");
  answers.forEach((a, i) => asks.add(a, key[i]));
  assert.deepEqual([asks.result().asked, asks.kept, asks.seen], [15, 15, 60]);
  assert.equal(asks.digest(), "fbdd2fa204112bd7944ddcf2a29b3047a0f5e35b9643f0bc71b2444e27af7ca9");
  assert.deepEqual(SelectiveFold.read(asks.bytes()).bytes(), asks.bytes());
  const pair = new SelectivePairedFold();
  pair.addAll(answers, others, key);
  assert.deepEqual(pair.result(), measure.stat.selectivePaired(answers, others, key));
  assert.equal(pair.digest(), "a41c8979d8108345f4d040dc5caf794df4483ea4f17035d8a9df2e1b884a8d87");
  const replies = [new Reply("answer", 0), new Reply("ask", 2), new Reply("ask", 0, true), new Reply("nothing"),
    new Reply("ask"), new Reply("answer", 1)];
  const lean = new SelectiveLeanFold("only form ask");
  lean.addAll(replies, [0, 2, 1, 1, 0, 0]);
  assert.deepEqual([lean.items, lean.seen, lean.kept, lean.keep, lean.result().asked], [6, 6, 3, "only form ask", 3]);
  assert.equal(lean.digest(), "2c1179aebce3def88ad1128b1bddac138933e56e27cddbd1d8aa7de65ba0f44f");
  assert.deepEqual(SelectiveLeanFold.read(lean.bytes()).bytes(), lean.bytes());
  assert.throws(() => new SelectiveLeanFold().merge(lean),
    refusal("OutsideDomain", { reason: "the folds are declared differently" }));
  assert.throws(() => new SelectiveFold("only colour red"), refusal("OutsideDomain", { operation: "a keep policy" }));
});

test("a fold's memory does not grow with the stream", async () => {
  // The module's own memory, read from the instance the package loaded: a fold that keeps its counts, or a bounded
  // part of its stream, holds the same pages after one block as after a hundred. A result that is an object of the
  // module, a Lookup, is freed once read, as JavaScript's collector does not see the module's memory.
  const dir = dirname(createRequire(import.meta.url).resolve("@fastwsp/fastwsp/package.json"));
  const wasm = await (await import(pathToFileURL(join(dir, "pkg/fastwsp.js")).href)).default();
  const pages = () => wasm.memory.buffer.byteLength;
  const { AgreementFold, SupportFold } = law.table;
  const { ObservedFold } = make.data;
  const { SelectiveFold } = measure.stat;
  const points = table.points;
  const answers = points.map(([x, y], i) => (i % 3 === 0 ? null : (y + i) % 3));
  const key = points.map(([, y]) => y);
  const folds = [
    [new AgreementFold(bias), (f) => f.addAll(points)],
    [new SupportFold(ref, table.domain, 1, "last 64"), (f) => f.addAll(points, 0)],
    [new SupportFold(ref, table.domain, 1), (f) => f.addAll(points, 0)],
    [new ObservedFold(table.domain, table.classes, "commonest 8"), (f) => f.addAll(points, "aim")],
    [new ObservedFold(table.domain, table.classes), (f) => f.addAll(points, "select")],
    [new SelectiveFold(), (f) => f.addAll(answers, key)],
  ];
  const read = (fold) => fold.result()?.free?.();
  for (const [fold, block] of folds) {
    block(fold);
    read(fold);
    const before = pages();
    for (let i = 0; i < 100; i++) {
      block(fold);
      read(fold);
    }
    assert.equal(pages(), before, `${fold.constructor.name} ${fold.keep}`);
    assert.equal(fold.seen, 101 * points.length);
  }
});

test("every fold keeps the fold law its policy names, as Rust's and Python's do", () => {
  // For a stream cut in three, a, b and c its pieces folded, e the empty fold and one the fold of the whole stream:
  // e·a = a = a·e, and by what the fold keeps, every item or only what a filter matches: (a·b)·c = a·(b·c), a·b = b·a
  // and a·b·c = one; the last w: the same in order, and a cut where the order changes the fold; the k commonest:
  // a·b = b·a, and a cut where a·b·c is not one pass. Equality is of the state: the bytes where a fold writes them,
  // equals where it does not. Each fold made is freed once compared, as the collector does not see the module's memory.
  const { AgreementFold, SupportFold } = law.table;
  const { NaiveBayesFold, ObservedFold } = make.data;
  const { Collection } = measure.rank;
  const { InterCoderFold, Reply, SelectiveFold, SelectiveLeanFold, SelectivePairedFold, TwoWayFold } = measure.stat;
  const n = 24;
  const holds = (name, form, step, empty, add) => {
    const made = [];
    const of = (lo, hi) => {
      const f = empty();
      made.push(f);
      for (let i = lo; i < hi; i++) add(f, i);
      return f;
    };
    const joined = (f, ...others) => {
      for (const g of others) f.merge(g);
      return f;
    };
    const same = (f, g) => (typeof f.bytes === "function"
      ? Buffer.from(f.bytes()).equals(Buffer.from(g.bytes())) : f.equals(g));
    const one = of(0, n);
    const places = [...new Set([...Array(Math.floor(n / step) + 1).keys()].map((k) => k * step).concat(n))];
    let [orderMatters, notOne] = [false, false];
    for (const [k, i] of places.entries()) {
      for (const j of places.slice(k)) {
        const at = `${name}, cut at ${i} and ${j}`;
        assert.ok(same(joined(of(0, 0), of(0, i)), of(0, i)), `${at}: e·a = a`);
        assert.ok(same(joined(of(0, i), of(0, 0)), of(0, i)), `${at}: a·e = a`);
        const [ab, ba] = [joined(of(0, i), of(i, j)), joined(of(i, j), of(0, i))];
        const commutes = same(ab, ba);
        const left = joined(ab, of(j, n));
        if (form === "bounded") {
          assert.ok(commutes, `${at}: a·b = b·a`);
          notOne ||= !same(left, one);
        } else {
          assert.ok(same(left, joined(of(0, i), joined(of(i, j), of(j, n)))), `${at}: (a·b)·c = a·(b·c)`);
          assert.ok(same(left, one), `${at}: a·b·c = one pass`);
          if (form === "commutes") assert.ok(commutes, `${at}: a·b = b·a`);
          orderMatters ||= !commutes;
        }
        for (const f of made.splice(1)) f.free();
      }
    }
    one.free();
    if (form === "in order") assert.ok(orderMatters, `${name}: no cut where the order matters`);
    if (form === "bounded") assert.ok(notOne, `${name}: no cut where a merge is not one pass`);
  };
  // A stream of draws below `below`, the same every run.
  const draws = (seed, length, below) => {
    let s = seed;
    return Array.from({ length }, () => {
      s = (Math.imul(s, 1103515245) + 12345) >>> 0;
      return (s >>> 16) % below;
    });
  };
  const two = ground.text.parse("arch 2-2 linear\nL1.W[:, :] = [1, -1, -1, 1]\nL1.b[:] = [0, 0]");
  let d = draws(11, 3 * n, 5);
  for (const mode of ["exact", "float"]) {
    for (const keep of ["all", "only class 1", "only outcome right", "only outcome wrong class 0"]) {
      holds(`agreement ${mode} ${keep}`, "commutes", 3, () => new AgreementFold(two, mode, keep),
        (f, i) => f.add(d.slice(3 * i, 3 * i + 2), d[3 * i + 2] % 2));
    }
  }
  const three = ground.text.parse("arch 2-3 linear\nL1.W[:, :] = [1, 0, 0, 1, 1, 1]");
  d = draws(13, 3 * n, 3);
  for (const [keep, form] of [["all", "commutes"], ["last 1", "in order"], ["last 5", "in order"]]) {
    holds(`support ${keep}`, form, 3, () => new SupportFold(three, [[0, 1, 2], [0, 1, 2]], 2, keep),
      (f, i) => f.add(d.slice(3 * i, 3 * i + 2), d[3 * i + 2] % 2));
  }
  // Skewed, so the k commonest have counters to keep and to drop; seed 17 draws one the commonest 1 drop whole.
  const pairs = draws(31, 2 * n, 9);
  const skewed = Array.from({ length: n }, (_, i) => Math.min(pairs[2 * i], pairs[2 * i + 1]));
  const role = draws(19, n, 2).map((r) => ["aim", "select"][r]); // the report part never teaches
  for (const [keep, form] of [["all", "commutes"], ["only role aim", "commutes"], ["only class 1", "commutes"],
    ["only role select class 0", "commutes"], ["last 1", "in order"], ["last 7", "in order"],
    ["commonest 1", "bounded"], ["commonest 3", "bounded"]]) {
    holds(`observed ${keep}`, form, 2, () => new ObservedFold([[0, 1, 2], [0, 1, 2]], ["a", "b", "c"], keep),
      (f, i) => f.add([skewed[i] % 3, Math.floor(skewed[i] / 3) % 3], Math.floor(skewed[i] / 3) % 3, role[i]));
  }
  d = draws(23, 3 * n, 6);
  const answer = (v) => (v < 4 ? v % 3 : null);
  for (const keep of ["all", "only form ask", "only outcome right", "only class 2",
    "only form answer outcome wrong class 1"]) {
    holds(`selective ${keep}`, "commutes", 3, () => new SelectiveFold(keep),
      (f, i) => f.add(answer(d[3 * i]), d[3 * i + 1] % 3));
  }
  for (const keep of ["all", "only class 0"]) {
    holds(`paired ${keep}`, "commutes", 3, () => new SelectivePairedFold(keep),
      (f, i) => f.add(answer(d[3 * i]), answer(d[3 * i + 1]), d[3 * i + 2] % 3));
  }
  const reply = (v, w) => (v < 3 ? new Reply("answer", w % 3) : v === 3 ? new Reply("ask", w % 3, w % 2 === 0)
    : v === 4 ? new Reply("ask") : new Reply("nothing"));
  for (const keep of ["all", "only form ask", "only form nothing", "only outcome wrong", "only class 1"]) {
    holds(`lean ${keep}`, "commutes", 3, () => new SelectiveLeanFold(keep),
      (f, i) => f.add(reply(d[3 * i], d[3 * i + 1]), d[3 * i + 2] % 3));
  }
  d = draws(29, 6 * n, 7);
  const doc = (i) => d.slice(6 * i + 1, 6 * i + 1 + d[6 * i] % 4).map((v) => v % 6);
  holds("naive Bayes", "commutes", 2, () => new NaiveBayesFold(6, 3), (f, i) => f.add(doc(i), d[6 * i + 5] % 3));
  holds("collection", "commutes", 2, () => new Collection(), (f, i) => f.add(doc(i)));
  holds("two-way", "commutes", 2, () => new TwoWayFold(3),
    (f, i) => f.addRow([0, 1, 2].map((j) => `${d[6 * i + j] - 3}/${1 + d[6 * i + 3 + j]}`)));
  holds("inter-coder", "commutes", 2, () => new InterCoderFold(4), (f, i) => f.add(d[6 * i] % 4, d[6 * i + 1] % 4));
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

const parts = make.data.split(table, SEED, 16);
const hostOf = (calls, options) => new measure.oracle.Host(table, parts, new measure.oracle.Budget(calls), options);
const SPEC = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0";

test("the host scores on the aim part, keeps on the select part and reads the report once", () => {
  assert.ok(hostOf(8).aim instanceof measure.oracle.Aim);
  const { Batch, Budget, rescoreExact } = measure.oracle;
  const h = hostOf(2);
  const aim = h.aim;
  assert.deepEqual(aim.evaluate(ref), ["1", []]);
  assert.deepEqual(aim.evaluate(String(hot)), ["109/255", []]);
  assert.deepEqual(aim.evaluate("not a network"), [null, ["shape"]]);
  assert.deepEqual([h.calls, h.remaining, aim.calls, aim.remaining], [2, 0, 2, 0]);
  assert.throws(() => aim.evaluate(ref), refusal("BudgetSpent", { budget: 2 }));
  assert.deepEqual([h.keeps(ref, hot), h.keeps(hot, ref)], [true, false]);
  assert.equal(h.report(ref), "1");
  assert.throws(() => h.report(ref), refusal("ReportRead"));
  assert.deepEqual([rescoreExact(hot, table.points), rescoreExact(bias, table.points)], ["7/16", "11/32"]);
  assert.deepEqual([new Budget(3).calls, new Batch(8).size], [3, 8]);
  assert.throws(() => new Batch(0), refusal("OutsideDomain"));
  assert.throws(() => hostOf(1, { batch: new Batch(8) }), refusal("OutsideDomain"));
  assert.deepEqual(hostOf(1, { batch: new Batch(8), seed: SEED }).aim.evaluate(ref), ["1", []]);
  assert.throws(() => hostOf(1, { mode: "loose" }), refusal("OutsideDomain"));
});

test("standard errors, offers and the false gain are exact where Python's are", () => {
  const s = measure.stat;
  assert.deepEqual([s.se("1/2", 100), s.seVariance("1/2", 100)], [0.05, "1/400"]);
  assert.deepEqual([s.sePaired(3, 1, 10), s.sePairedVariance(3, 1, 10)], [0.18973665961010275, "9/250"]);
  assert.deepEqual(s.selectionGain(4, "1/2", 20, 10, 1), ["4/25", 0.1861648705529517]);
  assert.deepEqual([s.offer("1/2", 2), s.randomPick("1/3", 5), s.randomPickCases([[1, 2], [0, 3]]),
    s.width("1/2", 3), s.depth("1/2", "1/4", 3)], ["3/4", "1/3", "1/4", "7/8", "23/32"]);
  assert.equal(s.width("1/2", 3), s.offer("1/2", 3));
  assert.equal(s.depth("1/2", 0, 3), "1/2");
  assert.deepEqual([s.above([1, 2, 3], 2), s.above([1, -1], 1)], [true, false]);
  assert.throws(() => s.se(0.5, 100), refusal("InexactRefused"));
  assert.throws(() => s.randomPickCases([[1, 2, 3]]), refusal("OutsideDomain"));
});

test("a success rule judges evidence only under the digest recorded before the run", () => {
  const { Evidence, SuccessRule, judge } = measure.stat;
  const rule = new SuccessRule("P1", { "size-limit": 57 });
  assert.equal(rule.text, "rule P1\nsize-limit 57\n");
  assert.equal(String(rule), rule.text);
  assert.equal(rule.digest(), "0c965110049daea320313d64bcc358e81c93311346c5d2e2b6fc78632eaf3cf1");
  assert.deepEqual([rule.problem, rule.values], ["P1", [["size-limit", "57"]]]);
  assert.deepEqual(judge(rule, Evidence.write(1, 26), rule.digest()), ["success", [], null]);
  assert.throws(() => judge(rule, Evidence.write(1, 26), "0".repeat(64)), refusal("OutsideDomain"));
  assert.deepEqual(new SuccessRule("P2", { budget: 5 }).values,
    [["repeats", "3"], ["budget", "5"], ["floor", "1/2"], ["over-placebo", "1/4"], ["over-search", "2"]]);
  assert.throws(() => new SuccessRule("P2", { floor: "3/2" }), refusal("OutsideDomain"));
  const p5 = new SuccessRule("P5");
  assert.deepEqual(judge(p5, Evidence.healthy([false, true, false]), p5.digest()),
    ["failed", [["unchanged", "1 of 3 repeats changed the network"]], null]);
  const p6 = new SuccessRule("P6");
  assert.deepEqual(judge(p6, Evidence.choose([[true, true, "1/3"], [true, false, "1/3"], [true, true, "1/2"]]),
    p6.digest()), ["partial", [], ["2", "3", "7/6"]]);
});

test("an arm runs its whole loop on the host, and its runs and gains are Python's", () => {
  const { arm } = search;
  const shown = (run) => [run.calls, run.seen, run.aim, run.heldOut, run.reported, run.ceiling];
  assert.deepEqual(shown(arm.noEdit(hostOf(8), hot)),
    [0, null, ["109/255", "109/255"], ["61/130", "61/130"], "61/130", "1"]);
  const reference = arm.reference(hostOf(8), hot, ref);
  assert.equal(String(reference.final), String(ref));
  assert.deepEqual(shown(reference), [0, null, ["109/255", "1"], ["61/130", "1"], "1", "1"]);
  assert.deepEqual(shown(arm.placebo(hostOf(8), hot, 2, 7)),
    [0, null, ["109/255", "31/51"], ["61/130", "42/65"], "42/65", "1"]);
  assert.deepEqual(shown(arm.randomSearch(hostOf(8), hot, 2, 7)),
    [8, ["109/255", "137/255"], ["109/255", "137/255"], ["61/130", "7/13"], "7/13", "1"]);
  assert.deepEqual(shown(arm.majority(hostOf(8), hot)),
    [0, null, ["109/255", "137/255"], ["61/130", "7/13"], "7/13", "1"]);
  assert.deepEqual(shown(arm.trained(hostOf(0), hot, 32, 20, "1/10", 7)),
    [0, null, ["109/255", "42/85"], ["61/130", "63/130"], "63/130", "1"]);
  assert.throws(() => arm.trained(hostOf(0), hot, 32, 20, 0.1, 7), refusal("InexactRefused"));
  const g = (x) => [x.seen, x.true, x.heldOut, x.inPlace, x.recovery, x.full, x.runs];
  assert.deepEqual(g(measure.stat.gains(reference)), [null, "146/255", "69/130", "69/130", "1", 1, 1]);
  assert.ok(measure.stat.gains(reference) instanceof measure.stat.Gains);
  assert.deepEqual(g(measure.stat.gains([arm.noEdit(hostOf(8), hot), reference])),
    [null, "73/255", "69/260", "69/260", "1/2", 1, 2]);
  const fields = Object.fromEntries(["start", "best", "final", "calls", "seen", "aim", "heldOut", "reported",
    "ceiling"].map((k) => [k, reference[k]]));
  assert.deepEqual(g(measure.stat.gains(fields)), g(measure.stat.gains(reference)));
  assert.throws(() => measure.stat.gains([]), refusal("OutsideDomain"));
});

test("a pick costs no call, and a repair finds what Python finds", () => {
  const h = hostOf(0);
  assert.equal(search.choose.pick(h, [hot, String(ref), "nonsense"]), 1);
  assert.equal(search.choose.pick(h, ["nonsense"]), null);
  assert.equal(h.calls, 0);
  const [fixed, move] = search.repair.visible(bias, SPEC, table.domain);
  assert.deepEqual([String(fixed), move], [String(ref), ["program", "L3.b[0] = 1"]]);
  assert.deepEqual(search.repair.invisible(bias, SPEC, table.domain), [null, null]);
  const candidates = search.repair.invisibleCandidates(ref);
  assert.deepEqual([candidates.length, candidates[0][1]], [6, ["outputs", [1, 0, 2]]]);
  const [same, none] = search.repair.fromReading(ref, SPEC, table.domain);
  assert.deepEqual([String(same), none], [String(ref), null]);
  assert.throws(() => search.repair.visible(bias, "not a rule", table.domain), refusal("GrammarError"));
});

test("Fisher's Table 45 from his Table 44, and a permutation test dealt as Python deals it", () => {
  const { PValue, Permutations, TwoWay, TwoWayFold, twoWay } = measure.stat;
  const here = dirname(fileURLToPath(import.meta.url));
  const table = readFileSync(join(here, "stat-fisher-1925-table-44.txt"), "utf8").split("\n")
    .filter((l) => l.trim() && !l.startsWith("#")).map((l) => l.trim().split(/\s+/).map(Number));
  const t = twoWay(table);
  assert.ok(t instanceof TwoWay);
  assert.deepEqual([t.ssColumns, t.ssRows, t.ssRemainder, t.ssTotal], ["78823/12", "4618/3", "45835/12", "23855/2"]);
  assert.deepEqual([t.dfColumns, t.dfRows, t.dfRemainder, t.dfTotal], [11, 23, 253, 287]);
  assert.deepEqual([t.msColumns, t.msRows, t.msRemainder], ["78823/132", "4618/69", "45835/3036"]);
  assert.deepEqual([t.fColumns, t.fRows], ["1812929/45835", "203192/45835"]);
  const [top, rest] = [new TwoWayFold(12), new TwoWayFold(12)];
  table.slice(0, 7).forEach((r) => top.addRow(r));
  table.slice(7).reverse().forEach((r) => rest.addRow(r));
  rest.merge(top);
  assert.ok(rest.result().equals(t));
  assert.equal(rest.columnSums[0], "518");
  assert.equal(twoWay([[1, 2], [3, 4]]).fRows, null);
  assert.throws(() => twoWay([[1, 2]]), refusal("OutsideDomain"));
  assert.throws(() => top.addRow([1, 2]), refusal("OutsideDomain"));
  const three = new Permutations([3], 5, 1, "perm");
  assert.deepEqual([three.count, three.exhaustive, three.total, three.units], [5, true, "6", 3]);
  assert.deepEqual([0, 1, 2, 3, 4].map((k) => three.arrangement(k)), [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]]);
  const v = new Permutations([6], 9, 5, "perm").pValue(3, [1, 2, 3, 3, 3, 4, 0, -1, 5]);
  assert.ok(v instanceof PValue);
  assert.deepEqual([v.extreme, v.arrangements, v.p, v.exact], [5, 9, "3/5", false]);
  const months = new Permutations(Array(24).fill(12), 99, 1925, "stat.fisher");
  assert.deepEqual(months.arrangement(0).slice(0, 12), [4, 10, 0, 1, 11, 7, 3, 9, 2, 8, 6, 5]);
  assert.equal(new Permutations([40], 3, 7, "perm").total, null);
  assert.throws(() => three.arrangement(5), refusal("OutsideDomain"));
  assert.throws(() => new Permutations([], 5, 1, "perm"), refusal("OutsideDomain"));
});

test("Cohen's kappa and Scott's pi on Artstein & Poesio's Table 4, as Python gives them", () => {
  const { InterCoder, InterCoderFold, interCoder } = measure.stat;
  const op = { operation: "the agreement of two coders beyond chance" };
  // Rows are coder B's category, columns coder A's.
  const table4 = [[46, 6, 0], [0, 32, 0], [0, 6, 10]];
  const f = new InterCoderFold(3);
  table4.forEach((row, b) => row.forEach((n, a) => f.addCount(a, b, n)));
  assert.deepEqual([f.items, f.agreed, f.categories, f.firstCounts, f.secondCounts],
    [100, 88, 3, [46, 44, 10], [52, 32, 16]]);
  const t = f.result();
  assert.ok(t instanceof InterCoder);
  assert.deepEqual([t.items, t.agreed, t.observed], [100, 88, "22/25"]);
  assert.deepEqual([t.cohenExpected, t.cohenKappa, t.scottExpected, t.scottPi],
    ["99/250", "121/151", "2007/5000", "2393/2993"]);
  const first = table4.flatMap((row) => row.flatMap((n, a) => Array(n).fill(a)));
  const second = table4.flatMap((row, b) => row.flatMap((n) => Array(n).fill(b)));
  assert.ok(interCoder(first, second, 3).equals(t));
  const [left, right] = [new InterCoderFold(3), new InterCoderFold(3)];
  left.addAll(first.slice(0, 40), second.slice(0, 40));
  first.slice(40).forEach((a, i) => right.add(a, second[40 + i]));
  right.merge(left);
  assert.ok(right.result().equals(t));
  // One coder in one category: kappa is exactly 0.
  assert.deepEqual([interCoder([0, 0, 0, 0, 0], [0, 0, 1, 0, 1], 2).cohenKappa, interCoder([0, 0, 0, 0, 0], [0, 0, 1, 0, 1], 2).scottPi], ["0", "-1/4"]);
  // The 0/0, no items, and labels past the categories are refused; a refused call adds nothing.
  assert.throws(() => interCoder([1, 1, 1], [1, 1, 1], 2), refusal("OutsideDomain", op));
  assert.throws(() => interCoder([], [], 2), refusal("OutsideDomain", op));
  assert.throws(() => new InterCoderFold(0), refusal("OutsideDomain", op));
  assert.throws(() => left.add(3, 0), refusal("OutsideDomain", op));
  assert.throws(() => left.addAll([0, 1], [0]), refusal("OutsideDomain", op));
  assert.throws(() => left.merge(new InterCoderFold(2)), refusal("OutsideDomain", op));
  assert.equal(left.items, 40);
  // The extreme counts cross as BigInts, exact.
  const big = new InterCoderFold(2);
  [[0, 0, (1n << 62n) - 1n], [1, 1, (1n << 61n) + 5n], [0, 1, (1n << 60n) + 3n], [1, 0, 7]].forEach(([a, b, n]) => big.addCount(a, b, n));
  const r = big.result();
  assert.deepEqual([r.items, r.agreed], [8070450532247928846n, 6917529027641081860n]);
  assert.equal(r.cohenKappa, "759558854734237642565185216637005237/1091865853680466614249901495527632314");
  assert.equal(r.scottPi, "5150758483666549014996242138530840561/7476907476290151816789256090765230100");
  const edge = new InterCoderFold(2);
  [[0, 0, 1n << 62n], [1, 1, (1n << 62n) - 1n], [0, 1, 1]].forEach(([a, b, n]) => edge.addCount(a, b, n));
  assert.throws(() => edge.result(), refusal("Overflow", op));
  const full = new InterCoderFold(2);
  full.addCount(0, 0, 1n << 63n);
  full.addCount(1, 1, (1n << 63n) - 1n);
  assert.equal(full.items, (1n << 64n) - 1n);
  assert.throws(() => full.add(1, 1), refusal("Overflow", op));
  assert.throws(() => full.addCount(0, 0, 1n << 64n), refusal("Overflow"));
  assert.equal(full.items, (1n << 64n) - 1n);
});

test("Pk and WindowDiff of a segmentation against a reference, as Python gives them", () => {
  const { SegmentProbes, segmentProbes } = measure.stat;
  const op = { operation: "comparing two segmentations" };
  const p = segmentProbes(10, [4], [3, 5], 4);
  assert.ok(p instanceof SegmentProbes);
  assert.deepEqual([p.probes, p.pkPenalties, p.windowDiffPenalties, p.pk, p.windowDiff], [6, 2, 4, "1/3", "2/3"]);
  assert.deepEqual([segmentProbes(10, [4], [], 2).pk, segmentProbes(10, [4], [5], 2).windowDiff], ["1/4", "1/4"]);
  assert.ok(segmentProbes(10, [3, 5], [4], 4).equals(p));
  // Against the definition: each probe's boundaries counted.
  let state = 20261221;
  const next = () => (state = (state * 1103515245 + 12345) % 2147483648);
  for (let trial = 0; trial < 300; trial++) {
    const units = 2 + (next() % 30), k = 1 + (next() % (units - 1)), dense = next() % 4;
    const draw = () => [...Array(units - 1).keys()].filter(() => next() % 4 < dense);
    const [r, h] = [draw(), draw()];
    let [pk, wd] = [0, 0];
    for (let i = 0; i < units - k; i++) {
      const [a, b] = [r, h].map((s) => s.filter((g) => i <= g && g < i + k).length);
      pk += (a === 0) !== (b === 0);
      wd += a !== b;
    }
    const got = segmentProbes(units, r, h, k);
    assert.deepEqual([got.probes, got.pkPenalties, got.windowDiffPenalties], [units - k, pk, wd]);
  }
  // A long text: its count crosses as a number while it is safe.
  const long = segmentProbes(2 ** 31, [10, 2 ** 31 - 2], [], 7);
  assert.deepEqual([long.probes, long.pkPenalties, long.pk], [2 ** 31 - 7, 8, `8/${2 ** 31 - 7}`]);
  for (const args of [[10, [], [], 0], [10, [], [], 10], [1, [], [], 1], [10, [9], [], 2], [10, [3, 3], [], 2], [10, [], [5, 4], 2]]) {
    assert.throws(() => segmentProbes(...args), refusal("OutsideDomain", op));
  }
  assert.throws(() => segmentProbes(10, 4, [], 2), refusal("OutsideDomain"));
});

test("weighted rows and a fixed number of propagation steps are Python's, each value enclosed exactly", () => {
  const { Propagated, Rows, propagate } = ground.graph;
  const rows = new Rows(3, new Uint32Array([2, 0, 0, 0, 1]), new Uint32Array([0, 2, 1, 2, 1]), [1, 4, 1, 2, 0]);
  assert.deepEqual([rows.nodes, rows.edges, rows.total(0), rows.share(0, 2), rows.share(0, 0)], [3, 3, "7", "6/7", "0"]);
  const [targets, weights] = rows.row(0);
  assert.ok(targets instanceof Uint32Array && weights instanceof BigUint64Array);
  assert.deepEqual([[...targets], [...weights]], [[1, 2], [1n, 6n]]);
  assert.ok(rows.equals(new Rows(3, [0, 0, 2], [1, 2, 0], new BigUint64Array([1n, 6n, 1n]))));
  const same = Rows.fromWeights(2, [0, 0, 0], [0, 1, 1], ["1/3", "1/6", "1/6"]);
  assert.deepEqual([[...same.row(0)[1]], same.share(0, 1)], [[2n, 2n], "1/2"]);
  const top = 2n ** 64n - 1n;
  const big = new Rows(2, [0, 0], [0, 1], [top, top]);
  assert.deepEqual([big.total(0), big.share(0, 1)], [String(2n * top), "1/2"]);
  const op = { operation: "graph rows" };
  assert.throws(() => new Rows(2, [0], [2], [1]), refusal("OutsideDomain", op));
  assert.throws(() => new Rows(2, [0, 0], [1], [1]), refusal("OutsideDomain", op));
  assert.throws(() => new Rows(2, [0, 0], [1, 1], [top, 1n]), refusal("Overflow", op));
  assert.throws(() => new Rows(2, [0], [1], [-1]), refusal("OutsideDomain"));
  assert.throws(() => Rows.fromWeights(2, [0], [1], ["-1/2"]), refusal("OutsideDomain", op));
  // The values Python pins: three steps from 1/3 at 1 and 2/3 at 3, d = 13/20.
  const graph = new Rows(5, [0, 0, 1, 1, 2, 2, 3], [1, 2, 0, 3, 2, 4, 1], [3, 1, 1, 2, 1, 5, 7]);
  const p = propagate(graph, [[1, "1/3"], [3, "2/3"]], "13/20", 3);
  assert.ok(p instanceof Propagated);
  assert.deepEqual([...p.scaled], [397112069542800037n, 2219806241932407993n, 95166731325869342n,
    1870284210051990584n, 29316765574319939n]);
  assert.deepEqual([p.scaledSlack, p.slack, p.lower(1), p.upper(1)], ["19", "19/4611686018427387904",
    "2219806241932407993/4611686018427387904", "554951560483102003/1152921504606846976"]);
  assert.deepEqual(p.top(3), [[1], [3], [0]]);
  assert.ok(Object.isFrozen(p.top(3)) && Object.isFrozen(p.top(3)[0]));
  const twins = new Rows(3, [0, 0, 1, 2], [1, 2, 0, 0], [1, 1, 1, 1]);
  assert.deepEqual(propagate(twins, [[0, 1]], "13/20", 3).top(2), [[0], [1, 2]]);
  const path = propagate(new Rows(3, [0, 1], [1, 2], [1, 1]), [[0, 1]], "1/2", 2);
  assert.deepEqual([0, 1, 2].map((v) => path.lower(v)).concat(path.slack), ["1/2", "1/4", "1/4", "0"]);
  const how = { operation: "graph propagation" };
  for (const [start, d] of [[[[0, 1]], "3/2"], [[[0, "1/2"]], "1/2"], [[[5, 1]], "1/2"]]) {
    assert.throws(() => propagate(twins, start, d, 1), refusal("OutsideDomain", how));
  }
  assert.throws(() => propagate(twins, [[0, 1]], `1/${2n ** 66n + 1n}`, 1), refusal("Overflow", how));
  assert.throws(() => propagate(twins, [[0, 1]], 0.5, 1), refusal("InexactRefused"));
});

test("personalised PageRank's top k is Python's, its order proved or given as groups", () => {
  const { PageRank, pagerank } = measure.rank;
  const rows = new ground.graph.Rows(4, [0, 0, 1, 1, 2], [1, 2, 0, 3, 0], [1, 1, 1, 1, 1]);
  const pr = pagerank(rows, [[0, 1]], "17/20", 4, 1000);
  assert.ok(pr instanceof PageRank);
  assert.deepEqual([pr.groups, pr.decided, pr.steps, pr.radius], [[[0], [1, 2], [3]], false, 121, 5.319818659662212e-15]);
  assert.ok(pr.estimates instanceof Float64Array);
  assert.deepEqual([...pr.estimates], [0.32742155525238736, 0.13915416098226469, 0.13915416098226469, 0.05914051841746246]);
  const one = pagerank(rows, [[0, 1]], "17/20", 1, 1000);
  assert.deepEqual([one.groups, one.decided, one.steps, one.radius, one.estimate(3), one.estimate(9)],
    [[[0]], true, 17, 0.07160931289352775, 0.0587008978062471, 0]);
  const leak = pagerank(new ground.graph.Rows(2, [0], [1], [1]), [[0, 1]], "1/2", 1, 0);
  assert.ok(leak.radius >= 2 && leak.radius < 2 + 1e-14);
  assert.deepEqual([leak.steps, leak.groups], [0, [[0, 1]]]);
  const op = { operation: "PageRank" };
  for (const d of [0, 1, "3/2"]) assert.throws(() => pagerank(rows, [[0, 1]], d, 1, 10), refusal("OutsideDomain", op));
  assert.throws(() => pagerank(rows, [[0, "1/2"]], "1/2", 1, 10), refusal("OutsideDomain", op));
  assert.throws(() => pagerank(rows, [[0, 1]], 0.85, 1, 10), refusal("InexactRefused"));
});

test("a ranking's measures are Python's: the papers' examples, exact texts, and intervals pinned to the bit", () => {
  const { AveragePrecision, averagePrecision, cumulatedGain, discountedCumulatedGain, normalizedCumulatedGain,
    normalizedDiscountedCumulatedGain, precisionAtK } = measure.rank;
  const bits = (x) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, x);
    return view.getBigUint64(0).toString(16);
  };
  const G = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0], IDEAL = [3, 3, 3, 2, 2, 2, 1, 1, 1, 1];
  const top = (1n << 64n) - 1n;
  assert.deepEqual([1, 5, 10, 20].map((k) => precisionAtK(G, k)), ["1", "3/5", "7/10", "7/20"]);
  assert.equal(precisionAtK(Uint32Array.from(G), 5), "3/5");
  assert.equal(precisionAtK(BigUint64Array.from([top, 0n, 1n]), 2), "1/2");
  const ap = averagePrecision([1, 1, 0, 1, 0, 0, 1], 4);
  assert.ok(ap instanceof AveragePrecision);
  assert.deepEqual([ap.exact, ap.relevantRetrieved, ap.over], ["93/112", 4, 4]);
  assert.ok(ap.bounds.contains("93/112"));
  assert.ok(averagePrecision([1, 1, 0, 1, 0, 0, 1]).equals(ap));
  assert.equal(averagePrecision([1, 1, 0, 1, 0, 0, 1], 5).exact, "93/140");
  const thin = averagePrecision([1], top);
  assert.deepEqual([thin.exact, thin.over], [`1/${top}`, top]);
  // A sum past 128 bits: no exact text, and the bounds Python gives.
  const long = averagePrecision(Array.from({ length: 1000 }, (_, i) => (i % 10 === 3 ? 1 : 0)), 150);
  assert.deepEqual([long.exact, long.relevantRetrieved, bits(long.bounds.lo), bits(long.bounds.hi)],
    [null, 100, "3fb1cce850ab77b3", "3fb1cce850ab77b4"]);
  const cg = cumulatedGain(G);
  assert.ok(cg instanceof BigUint64Array);
  assert.deepEqual([...cg], [3n, 5n, 8n, 8n, 8n, 9n, 11n, 13n, 16n, 16n]);
  const dcg = discountedCumulatedGain(G, 2);
  assert.ok(dcg.lo instanceof Float64Array && dcg.hi instanceof Float64Array && Object.isFrozen(dcg));
  const printed = [3, 5, 6.89, 6.89, 6.89, 7.28, 7.99, 8.66, 9.61, 9.61];
  assert.deepEqual([...dcg.lo].map((x) => Math.round(x * 100) / 100), printed);
  assert.deepEqual([...dcg.hi].map((x) => Math.round(x * 100) / 100), printed);
  const ten = discountedCumulatedGain(G, 10);
  assert.deepEqual([ten.lo[9], ten.hi[9]], [16, 16]);
  const recallBase = [1, 2, 3, 0, 1, 2, 3, 1, 2, 3, 1, 0];
  assert.deepEqual(normalizedCumulatedGain(G, recallBase),
    ["1", "5/6", "8/9", "8/11", "8/13", "3/5", "11/16", "13/17", "8/9", "16/19"]);
  const nd = normalizedDiscountedCumulatedGain(G, IDEAL, 2);
  assert.deepEqual([nd.lo[0], nd.hi[0]], [1, 1]);
  // The bits Python pins, and Rust gives on every platform.
  const pin = averagePrecision([1, 0, 1, 0, 0, 1, 0, 0, 0, 1], 6).bounds;
  assert.equal([pin.lo, pin.hi, dcg.lo[9], dcg.hi[9], nd.lo[9], nd.hi[9]].map(bits).join(" "),
    "3fdb60b60b60b60b 3fdb60b60b60b60c 402335d1fe081738 402335d1fe081741 3fe9f9235884f3f3 3fe9f9235884f40b");
  const op = { operation: "a ranking measure" };
  assert.throws(() => precisionAtK(G, 0), refusal("OutsideDomain", op));
  for (const [gains, r] of [[[0, 0], undefined], [[], undefined], [[1], 0], [[1, 1], 1]]) {
    assert.throws(() => averagePrecision(gains, r), refusal("OutsideDomain", op));
  }
  for (const base of [0, 1]) assert.throws(() => discountedCumulatedGain(G, base), refusal("OutsideDomain", op));
  for (const empty of [[], [0, 0]]) {
    assert.throws(() => normalizedCumulatedGain(G, empty), refusal("OutsideDomain", op));
    assert.throws(() => normalizedDiscountedCumulatedGain(G, empty, 2), refusal("OutsideDomain", op));
  }
  assert.throws(() => cumulatedGain([top, 1n]), refusal("Overflow"));
  assert.throws(() => precisionAtK([-1], 1), refusal("OutsideDomain"));
  assert.throws(() => precisionAtK([1.5], 1), refusal("OutsideDomain"));
});

test("the McNemar test is Python's: the source's two tables exactly, bounds that hold the value, u64 counts", () => {
  const { McNemar, SelectivePairedFold, mcnemar, selectivePaired } = measure.stat;
  const t = mcnemar(1, 7);
  assert.ok(t instanceof McNemar);
  assert.deepEqual([t.wins, t.losses, t.exact, t.midExact], [1, 7, "9/128", "5/128"]);
  assert.ok(t.bounds.contains("9/128") && t.midBounds.contains("5/128"));
  const cavo = mcnemar(16n, 6);
  assert.deepEqual([cavo.exact, cavo.midExact], ["13757/262144", "145499/4194304"]);
  assert.ok(mcnemar(6, 16).bounds.contains("13757/262144") && cavo.equals(mcnemar(16, 6n)));
  assert.deepEqual([mcnemar(0, 0).exact, mcnemar(0, 0).midExact], ["1", "1/2"]);
  // Past 127 items: no exact text, and bounds that hold the value Python's Fraction gives, 2.7284641560660184e-10.
  const large = mcnemar(400, 600);
  assert.deepEqual([large.exact, large.midExact], [null, null]);
  assert.ok(large.bounds.lo < 2.72846415607e-10 && 2.72846415606e-10 < large.bounds.hi);
  assert.ok(large.bounds.hi - large.bounds.lo < 1e-21);
  const key = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
  const a = [0, 1, 0, 1, 0, 1, 0, 1, null, 0], b = [1, 0, 1, 0, 1, 0, 1, 1, null, 1];
  const pair = new SelectivePairedFold();
  pair.addAll(a, b, key);
  assert.ok(mcnemar(...pair.result()).equals(mcnemar(...selectivePaired(a, b, key))));
  assert.equal(mcnemar(...pair.result()).exact, "9/128");
  const top = (1n << 64n) - 1n;
  const edge = mcnemar(top - 1n, 1);
  assert.deepEqual([edge.wins, edge.losses, edge.exact, edge.bounds.lo, edge.bounds.hi], [top - 1n, 1, null, 0, 5e-324]);
  assert.throws(() => mcnemar(top, 1), refusal("Overflow"));
  assert.throws(() => mcnemar(2 ** 28 + 1, 2 ** 28 + 1), refusal("OutsideDomain", { operation: "the McNemar test" }));
  for (const bad of [-1, 1.5, "7"]) assert.throws(() => mcnemar(bad, 0), refusal("OutsideDomain"));
});

test("sets as bitsets meet, join and differ as Sets do, in place too, and their words are Python's", () => {
  const { Bits } = ground.bits;
  let seed = 64;
  const rand = (k) => ((seed = (seed * 1103515245 + 12345) % 2147483648) % k);
  for (const n of [0, 1, 63, 64, 65, 129, 1000]) {
    for (let round = 0; round < 20; round++) {
      const draw = () => (n ? Array.from({ length: rand(n + 1) }, () => rand(n)) : []);
      const [xa, xb] = [draw(), draw()];
      const [a, b] = [new Bits(n, xa), new Bits(n, Uint32Array.from(xb))];
      const [sa, sb] = [new Set(xa), new Set(xb)];
      const sorted = (s) => [...s].sort((x, y) => x - y);
      assert.deepEqual([...a.members], sorted(sa));
      assert.equal(a.count, sa.size);
      assert.equal(a.isEmpty, sa.size === 0);
      assert.deepEqual([...a.intersection(b).members], sorted([...sa].filter((m) => sb.has(m))));
      assert.deepEqual([...a.union(b).members], sorted(new Set([...sa, ...sb])));
      assert.deepEqual([...a.difference(b).members], sorted([...sa].filter((m) => !sb.has(m))));
      assert.equal(a.intersectionCount(b), [...sa].filter((m) => sb.has(m)).length);
      const [i, u, d] = [a.copy(), a.copy(), a.copy()];
      i.intersectWith(b);
      u.unionWith(b);
      d.differenceWith(b);
      assert.ok(i.equals(a.intersection(b)) && u.equals(a.union(b)) && d.equals(a.difference(b)));
      assert.ok(Bits.fromWords(n, a.words).equals(a));
      for (let m = 0; m < n + 2; m++) assert.equal(a.contains(m), sa.has(m));
    }
    const full = Bits.full(n);
    assert.equal(full.count, n);
    assert.equal(full.bytes - 8 * full.words.length, new Bits(0).bytes);
  }
  const b = new Bits(130, [0, 64, 129]);
  assert.ok(b.members instanceof Uint32Array && b.words instanceof BigUint64Array);
  assert.deepEqual([...b.words], [1n, 1n, 2n]); // Python's words
  assert.equal(b.capacity, 130);
  assert.equal(b.insert(5), true);
  assert.equal(b.insert(5), false);
  assert.equal(b.remove(5), true);
  assert.equal(b.remove(5), false);
  assert.deepEqual([...b.members], [0, 64, 129]);
  assert.throws(() => b.insert(130), { name: "OutsideDomain" });
  assert.throws(() => b.intersection(new Bits(131)), { name: "OutsideDomain" });
  assert.throws(() => b.intersectWith(new Bits(131)), { name: "OutsideDomain" });
  assert.deepEqual([...b.members], [0, 64, 129]); // unchanged by the refusal
  assert.throws(() => Bits.fromWords(70, [0n, 1n << 6n]), { name: "OutsideDomain" });
  // 2^32 does not fit a count in WebAssembly's 32 bits, so the module refuses it before Bits does (Python: OutsideDomain).
  assert.throws(() => new Bits(2 ** 32), { name: "Overflow" });
});

test("information gain is Python's: Quinlan's Table 1, an exact tie given whole, and the choice as a fold", () => {
  const { Choice, ChoiceFold, InformationGain, choose, informationGain, splitGain } = measure.stat;
  const { Interval } = ground.num;
  const tables = [[[2, 3], [4, 0], [3, 2]], [[2, 2], [4, 2], [3, 1]], [[3, 4], [6, 1]], [[6, 2], [3, 3]]];
  // Python's ends, double for double.
  const ends = [[0.24674981977442478, 0.24674981977444715], [0.029222565658943163, 0.029222565658961943],
    [0.15183550136232654, 0.15183550136235244], [0.048127030408259684, 0.04812703040827695]];
  const gains = tables.map((t) => informationGain(t));
  const fold = new ChoiceFold();
  assert.equal(fold.choice, undefined);
  gains.forEach((g, k) => {
    assert.ok(g instanceof InformationGain && g.gain instanceof Interval);
    assert.deepEqual([g.gain.lo, g.gain.hi], ends[k]);
    assert.deepEqual([g.prior.lo, g.prior.hi], [0.940285958670622, 0.9402859586706364]);
    assert.equal(g.items, 14);
    assert.equal(g.isZero, false);
    fold.add(g);
  });
  assert.ok(fold.choice instanceof Choice);
  assert.deepEqual([[...fold.choice.best], fold.choice.multiplied, fold.seen], [[0], 0, 4]); // outlook
  assert.deepEqual([gains[2].order(gains[3]), gains[3].order(gains[1]), gains[1].order(gains[0])], [1, 1, -1]);
  assert.ok(informationGain([Uint32Array.from([2, 3]), new BigUint64Array([4n, 0n]), [3, 2]]).equals(gains[0]));
  // 4^4 · 3^3 = 3^3 · 2^2 · 2^2 · 2^2 · 2^2 = 6,912: a tie no fixed point settles, given whole.
  const [a, b] = [splitGain([4, 3, 1, 1, 1, 1]), splitGain([3, 2, 2, 2, 2])];
  assert.equal(a.order(b), 0);
  const tie = new ChoiceFold();
  for (const g of [splitGain([5, 6]), a, b]) tie.add(g);
  assert.deepEqual([...tie.choice.best], [1, 2]);
  assert.equal(a.order(b), 0); // the gains were lent, not taken
  const chosen = choose([splitGain([5, 6]), a, b]);
  assert.ok(chosen instanceof Choice && chosen.equals(tie.choice));
  assert.ok(choose(gains).equals(fold.choice));
  assert.ok(a.copy().equals(a) && a.order(b) === 0 && gains[0].isZero === false); // read, not taken
  assert.equal(choose([]), undefined);
  assert.equal(choose([splitGain([4]), informationGain([[2, 4], [1, 2]])]), undefined);
  assert.throws(() => choose([a, new ground.bits.Bits(3)]), { name: "OutsideDomain" });
  assert.throws(() => choose([a, { copy: () => 1 }]), { name: "OutsideDomain" });
  assert.throws(() => choose(a), { name: "OutsideDomain" });
  assert.equal(informationGain([[2, 4], [1, 2]]).isZero, true);
  const none = new ChoiceFold();
  none.add(splitGain([4]));
  assert.equal(none.choice, undefined);
  assert.throws(() => informationGain([[0, 0], [0, 0]]), { name: "OutsideDomain" });
  assert.throws(() => informationGain([[1, 2], [3]]), { name: "OutsideDomain" });
  assert.throws(() => informationGain([[2n ** 64n - 1n, 1n]]), { name: "Overflow" });
  const top = 2n ** 64n - 1n;
  assert.equal(splitGain([top - 1n, 1n]).items, top);
  const near = new ChoiceFold();
  near.add(splitGain([top - 1n, 1n]));
  assert.throws(() => near.add(splitGain([top - 2n, 2n])), { name: "Overflow" });
  assert.equal(near.seen, 1); // unchanged by the refusal
  assert.throws(() => choose([splitGain([top - 1n, 1n]), splitGain([top - 2n, 2n])]), { name: "Overflow" });
  // Apart in bits over counts whose common count would pass i128: ordered by the intervals; near, refused.
  const half = 2n ** 63n;
  const [one, little] = [splitGain([half, half - 1n]), splitGain([1n, top - 2n])];
  assert.deepEqual([one.order(little), little.order(one), [...choose([little, one]).best]], [1, -1, [1]]);
  assert.deepEqual([splitGain([1, 1]).order(splitGain([2, 2])), [...choose([splitGain([1, 1]), splitGain([2, 2])]).best]],
    [0, [0, 1]]);
  assert.throws(() => one.order(splitGain([half, half - 2n])), { name: "Overflow" });
});

test("the perceptron and its average repair naive Bayes's network, and Winnow learns a disjunction, as Python does", () => {
  const { Learned, averagedPerceptron, perceptron, winnow } = search.repair;
  const docs = [[[3, 5, 4], 0], [[3, 0, 5, 2], 0], [[1, 0, 5, 0, 1], 1], [[1, 4, 3, 0], 2], [[4, 2], 2],
    [[2, 2, 2, 5, 1], 2], [[3, 1, 5, 0], 2], [[1, 0, 4], 1]];
  const fold = new make.data.NaiveBayesFold(6, 3);
  for (const [doc, cls] of docs) fold.add(doc, cls);
  const start = fold.network(8);
  const points = docs.map(([doc, cls]) => [[0, 1, 2, 3, 4, 5].map((t) => doc.filter((d) => d === t).length), cls]);
  const learned = perceptron(start, points, 50);
  assert.ok(learned instanceof Learned);
  assert.deepEqual([learned.mistakes, learned.passes, learned.converged],
    [[[0, 1, 2], [1, 1, 2], [2, 1, 2], [3, 1, 2]], 5, true]);
  assert.equal(String(learned.edit), "L1.W[0, 0] = -688\nL1.W[0, 2] = -688\nL1.W[0, 3] = -538\nL1.W[0, 5] = -538\n" +
    "L1.W[2, 0] = -723\nL1.W[2, 2] = -535\nL1.W[2, 3] = -723\nL1.W[2, 5] = -723\nL1.b[0] = -508\nL1.b[2] = -260");
  assert.equal(String(ground.edit.apply(start, learned.edit)), String(learned.network));
  assert.deepEqual(points.map(([x]) => ground.net.decide(learned.network, x)), points.map(([, y]) => y));
  const averaged = averagedPerceptron(start, points, 50);
  assert.ok(averaged instanceof Learned);
  assert.deepEqual([averaged.mistakes, averaged.passes, averaged.converged], [learned.mistakes, 5, true]);
  assert.equal(String(averaged.edit), "L1.W[0, 0] = -68813/100\nL1.W[0, 2] = -68813/100\nL1.W[0, 3] = -53813/100\n" +
    "L1.W[0, 5] = -53813/100\nL1.W[2, 0] = -72287/100\nL1.W[2, 2] = -53487/100\nL1.W[2, 3] = -72287/100\n" +
    "L1.W[2, 5] = -72287/100\nL1.b[0] = -50813/100\nL1.b[2] = -25987/100");
  assert.equal(String(ground.edit.apply(start, averaged.edit)), String(averaged.network));
  assert.deepEqual(points.map(([x]) => ground.net.decide(averaged.network, x)), points.map(([, y]) => y));
  const zero = ground.text.parse("arch 1-2 linear");
  assert.equal(String(averagedPerceptron(zero, [[[-1], 0], [[1], 1]], 2).edit),
    "L1.W[0, 0] = -3/4\nL1.W[1, 0] = 3/4\nL1.b[0] = -3/4\nL1.b[1] = 3/4");
  assert.throws(() => averagedPerceptron(zero, [[[-1], 0], [[1], 1]], 2n ** 63n), refusal("Overflow"));
  assert.throws(() => averagedPerceptron(start, [[[1, 2], 0]], 5), refusal("OutsideDomain"));
  const disjunction = [[[1, 1, 1], 1], [[1, 0, 0], 1], [[0, 0, 1], 0], [[0, 1, 0], 1], [[1, 0, 1], 1], [[0, 1, 1], 1]];
  for (const variant of ["eliminate", "demote"]) {
    const w = winnow(disjunction, 2, "2", variant, 5);
    assert.deepEqual([w.mistakes, w.passes, w.converged, String(w.edit)],
      [[[0, 1, 0], [0, 3, 0], [1, 1, 0], [1, 3, 0]], 3, true, "L1.W[1, 0] = 4\nL1.W[1, 1] = 4"]);
  }
  assert.equal(String(winnow([[[1, 1, 0], 0]], 2, 1, "demote", 1).edit), "L1.W[1, 0] = 1/2\nL1.W[1, 1] = 1/2");
  assert.throws(() => winnow(disjunction, 1, 2, "demote", 5), refusal("OutsideDomain"));
  // A wrong variant is refused in the words Python gives, read by the one reader of every choice.
  assert.throws(() => winnow(disjunction, 2, 2, "halve", 5),
    refusal("OutsideDomain", { operation: "Winnow", reason: '"halve" is not a variant: eliminate or demote' }));
  assert.throws(() => winnow([[[1], 0]], "7/5", -1, "demote", 1000), refusal("Overflow"));
  assert.throws(() => perceptron(start, [[[1, 2], 0]], 5), refusal("OutsideDomain"));
});

test("a ledger chains its records, and a session's ledger replays to the byte", () => {
  const { Ledger, Session, firstBreak, replay, sha256 } = measure.ledger;
  const bytes = (t) => new TextEncoder().encode(t);
  assert.equal(sha256(bytes("abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  const l = new Ledger();
  l.append("task", [["name", "D5"]]);
  l.append("call", [["n", "1"]], "s");
  l.end();
  assert.deepEqual([l.head, l.length, firstBreak(l.records)],
    ["180899deeecd9a5fc3f12b4f51f9c076c54740680ed21ccb8a7d080d40384dcf", 3, null]);
  assert.deepEqual(l.bytes(), new Uint8Array(l.records.flatMap((r) => [...r])));
  assert.throws(() => l.append("call", [["n"]]), refusal("OutsideDomain"));
  const { Batch, Budget } = measure.oracle;
  const rule = new measure.stat.SuccessRule("P2", { budget: 2 });
  const s = new Session("D5", SEED, new Budget(2), { batch: new Batch(8), rule });
  assert.deepEqual([s.evaluate(String(ref)), s.evaluate("not a network")], [["1", []], [null, ["shape"]]]);
  s.evaluate(String(ref));
  assert.throws(() => s.evaluate(String(ref)), refusal("BudgetSpent"));
  assert.deepEqual([s.report(String(ref)), s.ledger.length], ["1", 6]);
  const kept = s.finish();
  assert.deepEqual([kept.head, kept.length], ["39ec27e0a82f9e778ad99d7c5733c77872a65fd287ccf06b09107968cbecd541", 7]);
  assert.throws(() => s.finish(), refusal("OutsideDomain"));
  const records = kept.records;
  assert.deepEqual([replay(records), replay(records.slice(0, -1)), firstBreak(records)], [null, ["end", null], null]);
  const text = new TextDecoder().decode(records[1]);
  const changed = [records[0], bytes(text.replace("out.score 1\n1\n", "out.score 1\n0\n")), ...records.slice(2)];
  assert.deepEqual([replay(changed), firstBreak(changed)], [[1, "out.score"], 2]);
  assert.throws(() => replay(["not bytes"]), refusal("OutsideDomain"));
});

test("a session the caller drives writes the ledger and the record of the same answers one by one", async () => {
  const { Batch, Budget, Ticket } = measure.oracle;
  const d5 = String(ref);
  const answers = [d5, String(hot), "not a network", d5, d5];
  const opened = () => new measure.ledger.Session("D5", SEED, new Budget(2), { batch: new Batch(8) });
  const plain = opened();
  for (const a of answers) {
    try {
      plain.evaluate(a);
    } catch (e) {
      assert.equal(e.name, "BudgetSpent");
    }
  }
  plain.report(d5);
  const want = plain.finish().bytes();
  // Many at once: every answer offered, then scored and committed as the waits run out, last first.
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const s = opened();
  const tickets = answers.map((a) => s.offer(a));
  assert.ok(tickets[0] instanceof Ticket);
  assert.deepEqual(tickets.map((t) => [t.offer, t.call]), [[0, 1], [1, 2], [2, null], [3, null], [4, null]]);
  const chained = await Promise.all(tickets.map(async (t, i) => {
    await wait(4 * (tickets.length - i));
    if (i < 3) s.score(t);
    else assert.throws(() => s.score(t), refusal("BudgetSpent"));
    return s.commit(t);
  }));
  assert.deepEqual(chained, [5, 0, 0, 0, 0]);
  assert.throws(() => s.commit(tickets[0]), refusal("OutsideDomain"));
  s.report(d5);
  assert.deepEqual(s.finish().bytes(), want);
  // A socket's session: the view, two offers scored in reverse, then the answer.
  const { Outcome, Reader, Readings, Session } = host.socket;
  const fix = "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20";
  const posed = new Session("budgeted", Task.repair(table, hot, 5, parts), table, parts, new Budget(5), { seed: SEED });
  assert.deepEqual([posed.setting, posed.digest, new TextDecoder().decode(posed.view.slice(0, 13))],
    ["budgeted", "4f0811ed0fe4ce7d5c6f299e02ca90cb9842d5d3a52b4c4cec6a94ebf5ede14c", "task 6\nrepair"]);
  const offered = [String(hot), String(ground.edit.apply(hot, fix))].map((c) => posed.offer(c));
  assert.deepEqual(offered.reverse().map((t) => posed.score(t)).reverse(), [["109/255", []], ["1", []]]);
  assert.deepEqual([posed.calls, posed.remaining], [2, 3]);
  const digest = posed.digest;
  const out = posed.submit(fix);
  assert.ok(out instanceof Outcome);
  assert.deepEqual([out.form, out.answer, out.verdict, out.calls, out.view], ["edit", fix, ["1", "2/57", true], 2, digest]);
  assert.throws(() => posed.offer(d5), refusal("OutsideDomain"));
  const write = Task.write(table, NAMES, "arch 3-6-3-3 relu relu linear", 57, 0);
  assert.throws(() => new Session("once", write, table, parts, new Budget(5)), refusal("OutsideDomain"));
  assert.throws(() => new Session("reader", write, table, parts, new Budget(0)), refusal("OutsideDomain"));
  const recipe = `compile_rules("${SPEC.replaceAll("\n", "\\n")}", 3, [[0, 7], [0, 7], [0, 7]])`;
  const byRecipe = new Session("recipe", write, table, parts, new Budget(0)).submit({ recipe });
  assert.deepEqual([byRecipe.form, byRecipe.answer, byRecipe.verdict], ["recipe", { recipe }, ["1", 26, true]]);
  assert.deepEqual(new Session("recipe", write, table, parts, new Budget(0)).submit(d5).verdict,
    ["refused", ["not a recipe"]]);
  // A recipe is taken in Python's shape too, the Recipe itself, which stays the caller's.
  const made = new make.build.Recipe(recipe);
  for (const given of [made, { recipe: made }]) {
    const took = new Session("recipe", write, table, parts, new Budget(0)).submit(given);
    assert.deepEqual([took.form, took.answer, took.verdict], ["recipe", { recipe: String(made) }, ["1", 26, true]]);
  }
  assert.equal(made.name, "compile_rules");
  for (const given of [{}, { recipe: "x" }, { recipe: d5 }, ref]) {
    const took = new Session("recipe", write, table, parts, new Budget(0)).submit(given);
    assert.deepEqual([took.form, took.verdict], ["nothing", ["refused", ["not a recipe"]]]);
  }
  // The reader, answered in any order.
  const r = new Reader(Task.read(table, ref), SEED, 4);
  assert.deepEqual(r.order, ["random", "twin", "copy", "network"]);
  assert.equal(new TextDecoder().decode(r.view("network")).slice(0, 11), "task 4\nread");
  const TWIN = "if x0 < 2: 2\nelif x1 >= 1 and x0 - x2 >= 1: 0\nelif x1 >= 1: 2\nelse: 1";
  const readings = r.submit({ random: null, twin: TWIN, copy: SPEC, network: SPEC });
  assert.ok(readings instanceof Readings);
  assert.deepEqual([readings.same, readings.exists, readings.randomRight, readings.order, readings.network.verdict],
    [true, false, true, ["random", "twin", "copy", "network"], ["1", 4]]);
  assert.throws(() => r.view("weights"), refusal("OutsideDomain"));
  // A plan, its sessions driven at once with their answers landing in any order, and its judgement.
  const { judge, plan, Plan } = host.protocol;
  const fixAll = (rule, task, arms, repeats) => {
    const p = plan(task, rule, rule.digest(), arms.map(([name]) => name), repeats, SEED, 5);
    assert.ok(p instanceof Plan);
    const answer = Object.fromEntries(arms);
    return Promise.all(p.calls.map(async ([, , , arm], i) => {
      const session = p.start(i);
      await wait(3 * ((i * 7) % p.calls.length));
      return session.submit(answer[arm](session));
    })).then((outcomes) => [p, outcomes]);
  };
  const P1 = new measure.stat.SuccessRule("P1", { "size-limit": 57 });
  const [p1, o1] = await fixAll(P1, write, [["right", () => d5], ["zero", () => "arch 3-6-3-3 relu relu linear"]], 2);
  assert.deepEqual(p1.calls.map((c) => c.slice(0, 4)), [[0, 0, 5, "zero"], [0, 1, 6, "right"], [1, 0, 7, "right"], [1, 1, 8, "zero"]]);
  assert.equal(judge(p1, o1).digest(), "b1733cd85fc6932c25dda95bf50c550f58f9506d31011fde0a85be844c1734e8");
  const P2 = new measure.stat.SuccessRule("P2", { repeats: 3, budget: 2, floor: "1/2", "over-placebo": "1/4", "over-search": 2 });
  const search = (session) => {
    for (const c of [String(hot), String(hot)]) session.score(session.offer(c));
    return fix;
  };
  const [p2, o2] = await fixAll(P2, Task.repair(table, hot, 2, parts),
    [["search", search], ["lazy", () => "L1.W[3, :] *= 1/20"], ["none", () => null]], 3);
  assert.equal(judge(p2, o2).digest(), "8aa84cdc798114bc9941917c4b8eebae61b9925c79e07d017de8198d12b58262");
  assert.throws(() => judge(p2, o2.slice(1)), refusal("OutsideDomain"));
  assert.throws(() => plan(write, P1, P1.digest, ["a", "a"], 2, SEED), refusal("OutsideDomain"));
});

test("tables, splits, runs and replies read back from their bytes, and a chain gives the bytes a ledger keeps", () => {
  const { Observed, Split, SplitGiven, Table } = make.data;
  const sha = (bytes) => measure.ledger.sha256(bytes);
  // The digests Python gives for the same values: the bytes are the same in every language.
  const d8 = make.data.fromRule("D8", SEED);
  const given = make.data.splitGiven(table, table.points.slice(0, 20), SEED, 16);
  for (const [value, kind, digest] of [
    [table, Table, "b0910c11e0083196f5c7f1df47914264b729736c8ee8300afd23b79fb395b340"],
    [d8, Table, "33880825f6b18bdcb6e8123fc44d5155a22d26254571f435290d286882af8345"],
    [parts, Split, "ab08401a4b79cdb63f5e578af0ca5ff8b3fe0bcdf55fad7b6d615cdec6f7eb30"],
    [given, SplitGiven, "5e6f5e5f99fe05939ab59a8402b9a1e717eebdfb8e59cbc8c1712350f33898d2"],
  ]) {
    const bytes = value.bytes();
    assert.ok(bytes instanceof Uint8Array);
    assert.equal(value.digest(), digest);
    assert.equal(sha(bytes), digest);
    const back = kind.read(bytes);
    assert.ok(back instanceof kind);
    assert.deepEqual(back.bytes(), bytes);
  }
  assert.deepEqual(Table.read(table.bytes()).points, table.points);
  assert.throws(() => Table.read(parts.bytes()), refusal("OutsideDomain"));
  // An observed table, with names written beside it.
  const seen = make.data.fromPoints([[0, 1, 2], [0, 1]], ["no", "yes"],
    [[[0, 1], 1], [[0, 1], 0], [[2, 0], 1], [[0, 1], 1], [[1, 1], 0]]);
  assert.equal(seen.digest(), "25a3d90b352f1d11355e39571c5fcb69f45f17a16819ebdde4393151cc396cb5");
  const named = seen.bytes(["fuel", "load"]);
  assert.equal(sha(named), "7541cb7bed6e1c8600b67212ad298d9672fc64220164ed46a8892d4456aa7050");
  const back = Observed.read(named);
  assert.deepEqual([back.table.features, back.ceiling, back.conflicts], [["fuel", "load"], "4/5", [["0", "1"]]]);
  assert.deepEqual(back.bytes(), named);
  assert.throws(() => seen.bytes(["fuel"]), refusal("OutsideDomain"));
  // An arm's run, in either mode, and the size gate's limit.
  const { Budget, Host, Run } = measure.oracle;
  for (const mode of ["exact", "float"]) {
    const run = search.arm.noEdit(new Host(table, parts, new Budget(2), { mode }), hot);
    assert.equal(run.digest(), "8f2e296241e76dd26e6576c17ac9973ad8a60189d5440334ea205155662dcf27");
    assert.deepEqual(Run.read(run.bytes()).bytes(), run.bytes());
  }
  assert.equal(new Host(table, parts, new Budget(0)).maxParams, "57");
  assert.equal(new Host(table, parts, new Budget(0), { maxParams: 12 }).maxParams, "12");
  // Replies, one after another.
  const { Reply } = measure.stat;
  const replies = [new Reply("answer", 2), new Reply("ask", 1, true), new Reply("ask", null), new Reply("nothing")];
  const joined = new Uint8Array(replies.flatMap((r) => [...r.bytes()]));
  assert.equal(sha(joined), "8bc4ea675e47f5021e9d4ef1300b756914d71a509e1c0224cd3a87ddc521c6c4");
  assert.deepEqual(Reply.readAll(joined).map((r) => [r.form, r.choice, r.tie]),
    [["answer", 2, false], ["ask", 1, true], ["ask", null, false], ["nothing", null, false]]);
  // A chain hands back what a ledger keeps, and goes on from its head and count.
  const { Chain, Ledger } = measure.ledger;
  const ledger = new Ledger();
  const chain = new Chain();
  const parts2 = [];
  for (const [kind, fields, streams] of [["evaluate", [["in.candidate", "x"], ["out.score", "5/8"]], "oracle.batch@0..8"],
    ["report", [["out.score", "1"]], undefined]]) {
    ledger.append(kind, fields, streams);
    parts2.push(...chain.append(kind, fields, streams));
    assert.equal(chain.head, ledger.head);
  }
  const resumed = Chain.resume(chain.head, chain.count);
  ledger.end();
  parts2.push(...resumed.end());
  assert.deepEqual(new Uint8Array(parts2), ledger.bytes());
  assert.deepEqual([resumed.head, resumed.count, resumed.ended], [ledger.head, 3, true]);
  assert.throws(() => resumed.append("evaluate", []), refusal("OutsideDomain"));
  assert.throws(() => Chain.resume("0".repeat(64), 1), refusal("OutsideDomain"));
});

test("a network scaled to whole weights gives C times the outputs, and floats compute it exactly under its bound", () => {
  const { Scaled, forward, scaled } = ground.net;
  const { parse } = ground.text;
  // The 2-2-1 network of fractions of the Rust unit tests and tests/test_ground.py.
  const fractions = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1/2, -1/3, 2/5, 1/7]\nL1.b[:] = [1/5, -1/4]\n"
    + "L2.W[:, :] = [3/4, -5/6]\nL2.b[:] = [1/9]");
  const domain = [[0, "1/2", 1, "3/2"], [-2, 0, 3]];
  const s = scaled(fractions, domain);
  assert.ok(s instanceof Scaled);
  assert.deepEqual([s.inputScale, s.scale, s.exact], ["2", "5040", true]);
  const times = (v, k) => ground.num.Rational.parse(v).mul(k).toString();
  for (const a of domain[0]) {
    for (const b of domain[1]) {
      const want = forward(fractions, [a, b]);
      const at = [a, b].map((v) => ground.num.Rational.parse(String(v)).mul(2));
      assert.deepEqual(forward(s.network, at), want.map((v) => times(v, 5040)));
      assert.deepEqual(s.forward([a, b]), want);
    }
  }
  assert.ok(s.equals(scaled(fractions, domain)));
  const unit = scaled(fractions, [[0, 1], [0, 1]]);
  for (const x of [[2, 0], ["1/2", 0], [0]]) assert.throws(() => unit.forward(x), refusal("OutsideDomain"));
  assert.throws(() => scaled(parse("arch 1-1 tanh\nL1.W[:, :] = [1]\nL1.b[:] = [0]"), [[0]]), refusal("OutsideDomain"));
  assert.throws(() => scaled(fractions, [[0], []]), refusal("OutsideDomain"));
  // 2^27 · 2^27 reaches 2^54: scaled, and its float path refused.
  const wide = parse(`arch 1-1 linear\nL1.W[:, :] = [${2 ** 27}]\nL1.b[:] = [0]`);
  const far = scaled(wide, [[0, 2 ** 27]]);
  assert.deepEqual([far.bound, far.exact], [String(2n ** 54n), false]);
  assert.throws(() => far.forward([1]), refusal("InexactRefused"));
  const near = scaled(wide, [[0, 2 ** 25]]);
  assert.deepEqual([near.bound, near.exact, near.forward([2 ** 25])], [String(2 ** 52), true, [String(2 ** 52)]]);
  const deep = parse(`arch 1-1-1 relu linear\nL1.W[:, :] = [1/${2n ** 100n}]\nL1.b[:] = [0]\n`
    + `L2.W[:, :] = [1/${3n ** 40n}]\nL2.b[:] = [0]`);
  assert.throws(() => scaled(deep, [[0]]), refusal("Overflow"));
});

test("Capability, Stratum, Band and CheckGroup are the types of the registry's records, field for field", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const types = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/pkg/fastwsp.d.ts"), "utf8");
  const index = readFileSync(join(here, "node_modules/@fastwsp/fastwsp/js/index.d.ts"), "utf8");
  const given = { Capability: registry.capabilities(), Stratum: registry.strata(), Band: registry.bands(),
    CheckGroup: registry.conformance() };
  for (const [name, records] of Object.entries(given)) {
    const declared = types.match(new RegExp(`export type ${name} = \\{([^}]*)\\}`));
    assert.ok(declared, `pkg/fastwsp.d.ts declares the type ${name}`);
    const fields = [...declared[1].replace(/\/\*[^]*?\*\//g, "").matchAll(/(\w+):/g)].map((f) => f[1]);
    for (const r of records) assert.deepEqual(Object.keys(r), fields, name);
    assert.match(index, new RegExp(`namespace registry \\{[^}]*type ${name} = m\\.${name};`));
  }
});

test("the registry reads as Python's: every capability, stratum, band and check group, as records", () => {
  const caps = registry.capabilities();
  assert.equal(caps.length, 191);
  assert.equal(caps.reduce((t, c) => t + c.cds, 0), 16715);
  assert.deepEqual(caps.find((c) => c.code === "NET-SCALED"), {
    code: "NET-SCALED", name: "exact fractions at integer speed", stratum: "ground", module: "net",
    entry: ["net::scaled", "net::Scaled"], anchor: "ext 2.2",
    credit: "Jacob et al. 2018; Neyshabur, Salakhutdinov & Srebro 2015",
    method: "integer-arithmetic-only inference", relation: "extended",
    departure: "exact: nothing is quantized; each layer is scaled by the lcm of its denominators, relu's positive "
      + "rescaling carrying the scale through, so whole numbers carry the rational network itself, and they run in "
      + "f64 only where a bound over the domain proves that no sum or product is rounded",
    guarantee: "E", g: 40, k: 25, c: 20, s: 10, cds: 95, band: "Law", status: "implemented", extension: true,
    restsOn: ["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD"], carries: ["NUM-FLOAT"], checkedBy: [],
  });
  assert.deepEqual(caps.find((c) => c.code === "SYM-CANONICAL").checkedBy, ["SYM-PERMUTE", "SYM-RESCALE", "SYM-SIGN-FLIP"]);
  assert.equal(caps.reduce((t, c) => t + c.restsOn.length, 0), 411);
  // PROTOCOL-RUN's cost is polynomial; a batch draws itself, and the host rests on the batch.
  const run = caps.find((c) => c.code === "PROTOCOL-RUN");
  assert.deepEqual([run.guarantee, run.k, run.c, run.s, run.cds, run.band], ["E", 25, 15, 10, 90, "Proof"]);
  const batch = caps.find((c) => c.code === "ORACLE-BATCH");
  assert.deepEqual([batch.entry, batch.restsOn], [["oracle::Batch", "oracle::Batch::draw"], ["SEED-STREAMS"]]);
  const host = caps.find((c) => c.code === "ORACLE-HOST");
  assert.ok(host.restsOn.includes("ORACLE-BATCH") && !host.carries.includes("ORACLE-BATCH"));
  const codes = caps.map((c) => c.code);
  for (const c of caps) {
    assert.ok(Object.isFrozen(c) && Object.isFrozen(c.entry), c.code);
    for (const list of [c.restsOn, c.carries, c.checkedBy]) {
      assert.ok(Object.isFrozen(list), c.code);
      const at = list.map((b) => codes.indexOf(b));
      assert.ok(at.every((i, n) => i >= 0 && (n === 0 || at[n - 1] < i)) && !list.includes(c.code), c.code);
    }
    assert.equal(c.cds, c.g + c.k + c.c + c.s, c.code);
    assert.ok(c.entry.every((p) => p.startsWith(`${c.module}::`)), c.code);
  }
  const strata = registry.strata();
  assert.deepEqual(strata.map((s) => [s.name, s.rank]),
    [["ground", 1], ["law", 2], ["make", 3], ["know", 4], ["measure", 5], ["search", 6], ["host", 7]]);
  assert.deepEqual(strata[0], { name: "ground", rank: 1, modules: ["num", "seed", "net", "text", "edit", "gate", "block", "lex", "vec", "lp", "graph", "bits", "align", "span", "scan", "pick", "tally", "wide", "token", "logic", "fact", "pattern", "assign"],
    question: "What is a number, a network, a text and an edit, and is a given value admissible?" });
  for (const c of caps) assert.ok(strata.find((s) => s.name === c.stratum).modules.includes(c.module), c.code);
  assert.deepEqual(registry.bands(), [{ name: "Law", low: 95 }, { name: "Proof", low: 80 }, { name: "Bound", low: 60 },
    { name: "Trial", low: 40 }, { name: "Frontier", low: 0 }]);
  const groups = registry.conformance();
  assert.deepEqual(groups[0], { chapter: 1, name: "count", file: "nb01_count", checks: [13], total: 13 });
  assert.deepEqual([groups.length, groups.reduce((t, g) => t + g.total, 0)], [15, 165]);
  assert.ok(Object.isFrozen(registry) && Object.isFrozen(groups[0]));
});
