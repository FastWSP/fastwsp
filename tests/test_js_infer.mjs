// know.infer from Node, against the packed npm package: what follows from if-then rules over atoms, each atom with
// its stage and its reason; the canonical bytes, the laws against the plain rounds written here, each refusal by its
// name, and the check that accepts one closure and no other.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { know } from "@fastwsp/fastwsp";

const { HornClosure, HornRules, hornCheck, hornClosure } = know.infer;
const NONE = 0xffffffff;
const TOP = 2n ** 127n - 1n, LOW = -(2n ** 127n);
const refused = (name) => (e) => e instanceof Error && e.name === name;
const outside = (operation, word = "") => (e) => e instanceof Error && e.name === "OutsideDomain"
  && e.operation === operation && e.reason.includes(word);
// What is not a whole number in range, with the refusal the reader of a whole number gives it.
const NOT_COUNTS = [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], ["1", "OutsideDomain"],
  [LOW, "OutsideDomain"], [2 ** 32, "Overflow"], [2n ** 32n, "Overflow"], [TOP, "Overflow"]];

// The worked examples: atoms, the rules as [body, head], stages, reasons, and the lengths and digests of both values.
const E1 = [0, [], [], [], 24, "40e30eb2177886d3b1f86fb8f358bddd84119540bd5e89d87416de6580e9ec25",
  24, "8311653955a50dcad56fa6bd1ea75f41bf9afd529725a267c0b4cadffe8a7776"];
const E2 = [3, [], [0, 0, 0], [null, null, null], 24, "8a89501dd3690f122f425928891791a13709029725dc7da492498bc743d33eaa",
  48, "5dc8f0b3cbecca9f7125d87028928413b4fdf76be6d0eb54af5c6bb94ff5ca17"];
const E3 = [4, [[[], 0], [[0], 1], [[1], 2]], [1, 2, 3, 0], [0, 1, 2, null],
  56, "fd1f1cb05d9aafd935e12ec917cdac69d404dc29fe8abacbf68d0678509660ee",
  56, "883136018da2ec67d7b3c0d7dd8f9d60ed54a367f60ce5b16db5715882e60e89"];
const E4 = [5, [[[], 0], [[], 1], [[0, 1], 2], [[0], 3], [[3], 2], [[0], 4], [[1], 4]], [1, 1, 2, 2, 2], [0, 1, 2, 4, 5],
  104, "d56be2d1c5818585622fba37d661048092fe2e1f25bc765fba02d5a05ef95e2a",
  64, "0c1e3035626685e507fe0bf9e0584ff78ee03f21d70c8d9f3414430f838c013e"];
const E5 = [2, [[[0], 1], [[1], 0]], [0, 0], [null, null],
  48, "d736a63f4d010f2afe2ef8063bada2eb1b9bec5ba8ba6e50743101eeba30a150",
  40, "77d5b6ca6bca2336e310007473d8995e4ba7610941765b3a0b58992d6eab0341"];
const E6 = [2, [[[0, 0], 1], [[0], 1], [[], 0], [[1], 1]], [1, 2], [0, 1],
  56, "3ae5854d545097ca7acac17d9cb307aa36edf9915a953a647e22104412b0bca7",
  40, "a81dd8ac168a7f01fb4bff4ba6ba989af0fc4b4679861206bfd0898ddda5a351"];
const E7 = [1, [[[], 0]], [1], [0], 32, "221c20b5dad3b3303a4cf943998d298e5360160f02a36c06fe1e10b7704a1a25",
  32, "4e9f4d611c7e21e5b05e6b824294144737706bc5e93aa21729f3ac9b4d87a00c"];
const EXAMPLES = [E1, E2, E3, E4, E5, E6, E7];
const hex = (bytes) => Buffer.from(bytes).toString("hex");
const E3_RULES = "686f726e2d72756c6573203420332032202020202020200a" + "0000000000000000" + "010000000100000000000000"
  + "020000000100000001000000";
const E3_CLOSURE = "686f726e2d636c6f7375726520342033202020202020200a" + "0100000000000000" + "0200000001000000"
  + "0300000002000000" + "00000000ffffffff";
// The digests of the rules of `minstd` and of what follows from them, with how many atoms follow.
const SEEDED = [
  ["1207508a4293b7a82655b6d56a05673f5d99d880126880854afec7538045af65",
    "805701390bb5539d77daa07f96d84c8bf922564a5f656d55d7167989e09093cd", 4],
  ["4bbfa195972af1905a1d00808641c82fcff00dc14fa29cbc8eb1ea68c34ab5ee",
    "ca392dbdb373bd3edca9e75618bb084baf73e13b16c95149be24007b8cc88fd1", 59],
  ["872cefd9343e6baf65e484dc37952d75a49cf202bfd70ee370c103c946e43710",
    "eacf49b9d13d5c3e81aebf3878d0e6592c497e3324e60cdf6da6c90a521a1767", 931],
];

// The header line: the word and its numbers, padded so that the line with its line feed fills eights.
function header(word, ...numbers) {
  const line = [word, ...numbers].join(" ");
  return Buffer.from(`${line}${" ".repeat((8 - ((line.length + 1) % 8)) % 8)}\n`);
}

function words(numbers) {
  const out = Buffer.alloc(4 * numbers.length);
  numbers.forEach((x, i) => out.writeUInt32LE(x, 4 * i));
  return out;
}

function closureBytes(stages, reasons) {
  const body = stages.flatMap((stage, a) => [stage, reasons[a] ?? NONE]);
  return Buffer.concat([header("horn-closure", stages.length, stages.filter((s) => s).length), words(body)]);
}

// The rules in the one form: each body ascending without repeats, the rules by (head, body) without repeats.
function canonical(rules) {
  const less = (a, b) => {
    for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] - b[i];
    return a.length - b.length;
  };
  const all = rules.map(([body, head]) => [head, ...[...new Set(body)].sort((x, y) => x - y)]).sort(less);
  return all.filter((r, i) => i === 0 || less(all[i - 1], r) !== 0).map(([head, ...body]) => [body, head]);
}

function rulesBytes(atoms, rules) {
  const canon = canonical(rules);
  const body = canon.flatMap(([b, head]) => [head, b.length, ...b]);
  return Buffer.concat([header("horn-rules", atoms, canon.length, canon.reduce((t, [b]) => t + b.length, 0)), words(body)]);
}

// The plain rounds: add every head whose body is already in, a round at a time, the least rule taken.
function plain(atoms, rules) {
  const canon = canonical(rules);
  const stages = Array(atoms).fill(0), reasons = Array(atoms).fill(null);
  for (let n = 1; ; n++) {
    const fresh = new Map();
    canon.forEach(([body, head], index) => {
      if (!stages[head] && !fresh.has(head) && body.every((a) => stages[a])) fresh.set(head, index);
    });
    if (fresh.size === 0) return [canon, stages, reasons];
    for (const [head, index] of fresh) [stages[head], reasons[head]] = [n, index];
  }
}

// Rules from the generator x -> 48271 x mod (2^31 - 1), the same on every surface.
function minstd(seed, atoms, count) {
  let x = seed;
  const step = () => (x = (x * 48271) % 2147483647);
  const rules = [];
  for (let i = 0; i < count; i++) {
    const size = step() % 4, body = [];
    for (let k = 0; k < size; k++) body.push(step() % atoms);
    rules.push([body, step() % atoms]);
  }
  return rules;
}

const readOf = (closure) => {
  const atoms = Array.from({ length: closure.atoms() }, (_, a) => a);
  return [atoms.map((a) => closure.stage(a)), atoms.map((a) => closure.reason(a) ?? null)];
};
const rulesOf = (rules) => Array.from({ length: rules.len() }, (_, i) => rules.rule(i));

test("know.infer.HornRules: the worked examples have their bytes and digests", () => {
  for (const [atoms, rules, , , size, digest] of EXAMPLES) {
    const value = new HornRules(atoms, rules);
    assert.ok(value instanceof HornRules);
    const data = value.bytes();
    assert.ok(data instanceof Uint8Array);
    assert.deepEqual([value.atoms(), data.length, value.digest()], [atoms, size, digest]);
    assert.equal(hex(data), hex(rulesBytes(atoms, rules)));
    assert.equal(createHash("sha256").update(data).digest("hex"), digest);
    assert.equal(value.isEmpty(), rules.length === 0);
  }
  assert.equal(hex(new HornRules(4, E3[1]).bytes()), E3_RULES);
  assert.equal(hex(new HornRules(0, []).bytes()), "686f726e2d72756c6573203020302030202020202020200a");
  assert.equal(hex(new HornRules(4n, [[[0n], 1n]]).bytes()), hex(new HornRules(4, [[[0], 1]]).bytes()));
});

test("know.infer.HornRules: the rules are read in the canonical order, and one form whatever the order", () => {
  const rules = new HornRules(5, E4[1]);
  assert.equal(rules.len(), 7);
  assert.deepEqual(rulesOf(rules), [[[], 0], [[], 1], [[0, 1], 2], [[3], 2], [[0], 3], [[0], 4], [[1], 4]]);
  assert.ok(Object.isFrozen(rules.rule(2)) && Object.isFrozen(rules.rule(2)[0]));
  assert.deepEqual([rules.rule(7), rules.rule(2 ** 31), new HornRules(3, []).len()], [undefined, undefined, 0]);
  assert.deepEqual(rulesOf(new HornRules(2, E6[1])), [[[], 0], [[0], 1], [[1], 1]]);
  for (const [bad, name] of NOT_COUNTS) {
    if (name === "OutsideDomain") assert.throws(() => rules.rule(bad), refused(name), `${bad}`);
  }
  const again = [...E4[1]].reverse().map(([body, head]) => [[...body].reverse().concat(body), head]).concat(E4[1]);
  const b = new HornRules(5, again);
  assert.deepEqual([hex(b.bytes()), b.digest()], [hex(rules.bytes()), rules.digest()]);
  assert.equal(hornClosure(b).digest(), E4[7]);
  assert.notEqual(new HornRules(5, E4[1].slice(0, -1)).digest(), rules.digest());
  assert.notEqual(new HornRules(6, E4[1]).digest(), rules.digest());
});

test("know.infer.HornRules: bytes read back, and only canonical bytes are read", () => {
  for (const [atoms, rules] of EXAMPLES) {
    const value = new HornRules(atoms, rules);
    const back = HornRules.read(value.bytes());
    assert.deepEqual([hex(back.bytes()), back.digest(), back.atoms()], [hex(value.bytes()), value.digest(), atoms]);
  }
  const e3 = Buffer.from(E3_RULES, "hex");
  const swapped = Buffer.concat([e3.subarray(0, 32), e3.subarray(44, 56), e3.subarray(32, 44)]);
  const rest = e3.subarray(24);
  for (const bad of [Buffer.alloc(0), e3.subarray(0, 55), Buffer.concat([e3, Buffer.alloc(1)]), swapped,
    Buffer.concat([header("horn-rules", "04", 3, 2), rest]), Buffer.concat([Buffer.from("horn-rules 4 3 2\n"), rest]),
    Buffer.concat([header("horn-rules", 4, 3, 3), rest]), Buffer.concat([header("horn-rules", 2, 3, 2), rest]),
    header("horn-rules", 4194305, 0, 0), header("horn-rules", 1, 16777216, 1),
    Buffer.concat([header("horn-rules", 2, 1, 2), words([0, 2, 1, 0])]),
    Buffer.concat([header("horn-rules", 2, 1, 2), words([0, 2, 1, 1])]),
    Buffer.concat([header("horn-rules", 2, 2, 0), words([0, 0, 0, 0])])]) {
    assert.throws(() => HornRules.read(bad), outside("infer::HornRules::read"), hex(bad));
  }
  assert.equal(HornRules.read(header("horn-rules", 4194304, 0, 0)).atoms(), 4194304);
});

test("know.infer.HornRules: what the rules refuse, each by its name", () => {
  assert.throws(() => new HornRules(4194305, []), outside("infer::HornRules::new", "2^22"));
  assert.deepEqual([new HornRules(4194304, []).atoms(), new HornRules(4194304, []).len()], [4194304, 0]);
  for (const [atoms, rules] of [[2, [[[], 2]]], [0, [[[], 0]]], [2, [[[2 ** 32 - 1], 0]]], [2, [[[0, 2], 0]]],
    [2, [[[], 2 ** 32 - 1]]]]) {
    assert.throws(() => new HornRules(atoms, rules), outside("infer::HornRules::new", "not below"));
  }
  for (const [bad, name] of NOT_COUNTS) {
    assert.throws(() => new HornRules(bad, []), refused(name), `${bad}`);
    assert.throws(() => new HornRules(3, [[[bad], 0]]), refused(name), `${bad}`);
    assert.throws(() => new HornRules(3, [[[], bad]]), refused(name), `${bad}`);
  }
  for (const bad of [5, "rules", null, undefined, [5], [[[], 0, 0]], [[[]]], [[]], [[0, 0]], [["0", 0]], [[{}, 0]],
    [new Array(1000).fill(0)]]) {
    assert.throws(() => new HornRules(3, bad), refused("OutsideDomain"), `${JSON.stringify(bad)}`.slice(0, 40));
  }
});

test("know.infer.HornRules: the most occurrences are taken, and one more is refused", () => {
  const body = new Array(2 ** 24 - 1).fill(0);
  assert.equal(new HornRules(1, [[body, 0]]).digest(), new HornRules(1, [[[0], 0]]).digest());
  body.push(0);
  assert.throws(() => new HornRules(1, [[body, 0]]), outside("infer::HornRules::new", "2^24"));
  // One rule more than the count takes; the count is the first refusal the rules give, so a head out of range past it
  // is never reached.
  const facts = new Array(2 ** 24 + 1).fill([[], 0]);
  facts.push([[], 7]);
  assert.throws(() => new HornRules(1, facts), outside("infer::HornRules::new", "2^24"));
});

test("know.infer.hornClosure: the worked examples have their stages, reasons, bytes and digests", () => {
  for (const [atoms, rules, stages, reasons, , , size, digest] of EXAMPLES) {
    const value = new HornRules(atoms, rules);
    const closure = hornClosure(value);
    assert.ok(closure instanceof HornClosure);
    const data = closure.bytes();
    assert.ok(data instanceof Uint8Array);
    assert.deepEqual(readOf(closure), [stages, reasons]);
    assert.deepEqual([closure.atoms(), closure.count()], [atoms, stages.filter((s) => s).length]);
    assert.deepEqual(closure.derived(), stages.flatMap((s, a) => (s ? [a] : [])));
    assert.ok(Object.isFrozen(closure.derived()));
    assert.deepEqual(stages.map((_, a) => closure.follows(a)), stages.map((s) => s > 0));
    assert.deepEqual([data.length, closure.digest(), hex(data)], [size, digest, hex(closureBytes(stages, reasons))]);
    assert.equal(createHash("sha256").update(data).digest("hex"), digest);
    assert.equal(hornCheck(value, closure), undefined);
    assert.deepEqual(plain(atoms, rules).slice(1), [stages, reasons]);
  }
  assert.equal(hex(hornClosure(new HornRules(4, E3[1])).bytes()), E3_CLOSURE);
  assert.equal(hex(hornClosure(new HornRules(1, E7[1])).bytes()),
    "686f726e2d636c6f7375726520312031202020202020200a0100000000000000");
  assert.equal(hornClosure(new HornRules(4, E3[1])).reason(3), undefined);
});

test("know.infer.HornClosure.derivation: the worked examples", () => {
  const derivation = (example, atom) => {
    const rules = new HornRules(example[0], example[1]);
    return hornClosure(rules).derivation(rules, atom);
  };
  assert.deepEqual([derivation(E3, 2), derivation(E3, 3)], [[0, 1, 2], []]);
  assert.deepEqual([derivation(E4, 2), derivation(E4, 4)], [[0, 1, 2], [0, 5]]);
  assert.deepEqual([derivation(E6, 1), derivation(E7, 0), derivation(E5, 0)], [[0, 1], [0], []]);
  assert.ok(Object.isFrozen(derivation(E3, 2)));
});

test("know.infer: a chain of 65,536 atoms and the largest universe", () => {
  const n = 65536;
  const chain = [[[], 0]];
  for (let i = 1; i < n; i++) chain.push([[i - 1], i]);
  const rules = new HornRules(n, chain);
  const closure = hornClosure(rules);
  assert.deepEqual([rules.bytes().length, rules.digest()],
    [786460, "e7d9eaaaf328abb9df771df21bb71622e951b9aa2f7db3543884a7cebb746b4f"]);
  assert.deepEqual([closure.bytes().length, closure.digest()],
    [524320, "634a15ed89663291b07737d8b918357c04d89eeb304462890a4f37902378df3c"]);
  assert.deepEqual([closure.count(), closure.stage(n - 1), closure.reason(n - 1)], [n, n, n - 1]);
  const steps = closure.derivation(rules, n - 1);
  assert.ok(steps.length === n && steps.every((r, i) => r === i));
  assert.equal(hornCheck(rules, closure), undefined);
  assert.equal(HornClosure.read(closure.bytes()).digest(), closure.digest());
  const top = 2 ** 22 - 1;
  const widest = new HornRules(2 ** 22, [[[], top], [[top], 0]]);
  const wide = hornClosure(widest);
  assert.deepEqual([wide.atoms(), wide.derived(), wide.stage(0), wide.reason(top)], [2 ** 22, [0, top], 2, 1]);
  assert.equal(wide.bytes().length, 24 + 8 * 2 ** 22);
  assert.equal(hornCheck(widest, wide), undefined);
  assert.deepEqual(wide.derivation(widest, 0), [1, 0]);
});

test("know.infer: the laws against the plain rounds, on seeded rules", () => {
  let x = 1984;
  const below = (n) => (x = (x * 48271) % 2147483647) % n;
  const drawn = (atoms, mostRules, mostBody) => Array.from({ length: below(mostRules + 1) },
    () => [Array.from({ length: below(mostBody + 1) }, () => below(atoms)), below(atoms)]);
  for (let trial = 0; trial < 300; trial++) {
    const atoms = 1 + below(7);
    const given = drawn(atoms, 10, 3);
    const rules = new HornRules(atoms, given);
    const closure = hornClosure(rules);
    const [canon, stages, reasons] = plain(atoms, given);
    // Least: the stages and reasons of the plain rounds, and so the bytes.
    assert.deepEqual(readOf(closure), [stages, reasons], JSON.stringify(given));
    assert.equal(hex(closure.bytes()), hex(closureBytes(stages, reasons)));
    assert.deepEqual(rulesOf(rules), canon);
    assert.equal(hex(rules.bytes()), hex(rulesBytes(atoms, given)));
    for (const atom of closure.derived()) {
      // Sound, and a rule that holds its own head is never a reason.
      const [body, head] = rules.rule(closure.reason(atom));
      assert.equal(head, atom);
      assert.ok(!body.includes(atom));
      assert.ok(body.every((a) => closure.stage(a) > 0 && closure.stage(a) < closure.stage(atom)));
    }
    // Closed.
    for (const [body, head] of canon) assert.ok(stages[head] || !body.every((a) => stages[a]));
    // One fixed point, whatever the order of arrival.
    const shuffled = [...given];
    for (let i = shuffled.length - 1; i > 0; i--) {
      const j = below(i + 1);
      [shuffled[i], shuffled[j]] = [shuffled[j], shuffled[i]];
    }
    assert.equal(hornClosure(new HornRules(atoms, shuffled)).digest(), closure.digest());
    // One certificate, and bytes that read back.
    assert.equal(hornCheck(rules, closure), undefined);
    assert.equal(hex(HornClosure.read(closure.bytes()).bytes()), hex(closure.bytes()));
    // Derivation: empty exactly where the atom does not follow, no repeat, each body given before.
    for (let atom = 0; atom < atoms; atom++) {
      const steps = closure.derivation(rules, atom);
      assert.equal(steps.length > 0, stages[atom] > 0);
      assert.equal(new Set(steps).size, steps.length);
      assert.ok(steps.length <= closure.count());
      const before = new Set();
      for (const index of steps) {
        const [body, head] = rules.rule(index);
        assert.ok(body.every((a) => before.has(a)));
        before.add(head);
      }
      if (steps.length) assert.equal(steps.at(-1), reasons[atom]);
    }
    // Monotone: more rules never remove an atom and never raise a stage.
    const more = hornClosure(new HornRules(atoms, given.concat(drawn(atoms, 4, 2))));
    for (const atom of closure.derived()) assert.ok(more.stage(atom) > 0 && more.stage(atom) <= stages[atom]);
    // Idempotent: what follows, added as facts, follows in round 1 and nothing else follows.
    const facts = hornClosure(new HornRules(atoms, given.concat(closure.derived().map((a) => [[], a]))));
    assert.deepEqual(facts.derived(), closure.derived());
    assert.ok(facts.derived().every((a) => facts.stage(a) === 1));
  }
});

test("know.infer: seeded rules give the digests every surface gives", () => {
  const found = [[1, 8, 12], [20261224, 64, 200], [48271, 1000, 3000]].map(([seed, atoms, count]) => {
    const rules = new HornRules(atoms, minstd(seed, atoms, count));
    const closure = hornClosure(rules);
    assert.equal(hornCheck(rules, closure), undefined);
    return [rules.digest(), closure.digest(), closure.count()];
  });
  assert.deepEqual(found, SEEDED);
});

test("know.infer.HornClosure.read: bytes read back, and only what bytes writes is read", () => {
  for (const [stages, reasons] of [[[0, 2, 3, 0], [null, 1, 2, null]], [[1, 2], [0, 1]],
    [[4, 4, 4, 4], Array(4).fill(2 ** 24 - 1)]]) {
    const data = closureBytes(stages, reasons);
    const closure = HornClosure.read(data);
    assert.deepEqual([hex(closure.bytes()), readOf(closure)], [hex(data), [stages, reasons]]);
  }
  const e3 = Buffer.from(E3_CLOSURE, "hex");
  const rest = e3.subarray(24);
  const five = Buffer.concat([e3.subarray(0, 24), words([5]), e3.subarray(28)]);
  for (const bad of [Buffer.alloc(0), e3.subarray(0, 55), Buffer.concat([e3, Buffer.alloc(1)]),
    Buffer.concat([e3.subarray(0, 52), Buffer.alloc(4)]), five, Buffer.concat([header("horn-closure", 4, 2), rest]),
    Buffer.concat([header("horn-closure", "04", 3), rest]), Buffer.concat([Buffer.from("horn-closure 4 3\n"), rest]),
    Buffer.concat([header("horn-closures", 4, 3), rest]), closureBytes([1], [null]), closureBytes([1], [2 ** 24]),
    closureBytes([0], [0]), closureBytes([2], [0])]) {
    assert.throws(() => HornClosure.read(bad), outside("infer::HornClosure::read"), hex(bad));
  }
});

test("know.infer.HornClosure: an atom that is not there is refused", () => {
  const rules = new HornRules(4, E3[1]);
  const closure = hornClosure(rules);
  const calls = { follows: (a) => closure.follows(a), stage: (a) => closure.stage(a), reason: (a) => closure.reason(a),
    derivation: (a) => closure.derivation(rules, a) };
  for (const [name, call] of Object.entries(calls)) {
    for (const atom of [4, 2 ** 32 - 1]) assert.throws(() => call(atom), outside(`infer::HornClosure::${name}`));
    for (const [bad, refusal] of NOT_COUNTS) assert.throws(() => call(bad), refused(refusal), `${name} ${bad}`);
  }
  assert.throws(() => hornClosure(new HornRules(0, [])).follows(0), outside("infer::HornClosure::follows"));
  assert.equal(closure.stage(2n), 3);
});

test("know.infer.HornClosure.derivation: it ends on a closure that is not of these rules", () => {
  const e3 = new HornRules(4, E3[1]), e5 = new HornRules(2, E5[1]);
  const op = "infer::HornClosure::derivation";
  assert.throws(() => hornClosure(e3).derivation(e5, 0), outside(op));
  const eachFromTheOther = HornClosure.read(closureBytes([1, 2], [0, 1]));
  for (const atom of [0, 1]) assert.throws(() => eachFromTheOther.derivation(e5, atom), outside(op));
  const noFact = HornClosure.read(closureBytes([0, 2, 3, 0], [null, 1, 2, null]));
  assert.throws(() => noFact.derivation(e3, 2), outside(op));
  assert.deepEqual(noFact.derivation(e3, 0), []);
  for (const [stages, reasons] of [[[1, 2, 3, 0], [0, 1, 7, null]], [[1, 2, 3, 0], [0, 1, 1, null]]]) {
    assert.throws(() => HornClosure.read(closureBytes(stages, reasons)).derivation(e3, 2), outside(op));
  }
});

test("know.infer.hornCheck: each forged closure is refused by its test, and only the true one passes", () => {
  const [e2, e3, e4, e5] = [E2, E3, E4, E5].map((e) => new HornRules(e[0], e[1]));
  const forged = [[e5, [1, 2], [0, 1], "well founded"], [e3, [1, 2, 0, 0], [0, 1, null, null], "closed and least"],
    [e4, [1, 1, 2, 2, 2], [0, 1, 2, 4, 6], "closed and least"], [e4, [1, 1, 2, 2, 2], [0, 1, 3, 4, 5], "well founded"],
    [e3, [1, 2, 4, 0], [0, 1, 2, null], "well founded"], [e3, [1, 2, 3, 0], [0, 2, 2, null], "membership"],
    [e3, [1, 2, 3, 0], [0, 3, 2, null], "membership"], [e3, [1, 2, 3, 1], [0, 1, 2, 0], "membership"]];
  for (const [rules, stages, reasons, word] of forged) {
    const closure = HornClosure.read(closureBytes(stages, reasons));
    assert.throws(() => hornCheck(rules, closure), outside("infer::horn_check", word), JSON.stringify(stages));
  }
  assert.throws(() => hornCheck(e3, hornClosure(e2)), outside("infer::horn_check", "same universe"));
  const doubled = new HornRules(5, [...E4[1]].reverse().concat([...E4[1]].reverse()));
  assert.equal(hornCheck(doubled, hornClosure(e4)), undefined);
  for (const [atoms, given, stages, reasons] of [E3, E4, E6]) {
    const rules = new HornRules(atoms, given);
    let passed = 0;
    for (let atom = 0; atom < atoms; atom++) {
      for (let stage = 0; stage < 9; stage++) {
        for (const reason of [null, 0, 1, 2, 3, 4, 5, 6, 7, 8]) {
          const s = [...stages], r = [...reasons];
          [s[atom], r[atom]] = [stage, reason];
          const same = JSON.stringify([s, r]) === JSON.stringify([stages, reasons]);
          try {
            hornCheck(rules, HornClosure.read(closureBytes(s, r)));
          } catch (e) {
            assert.ok(refused("OutsideDomain")(e) && !same, JSON.stringify([s, r]));
            continue;
          }
          assert.ok(same, JSON.stringify([s, r]));
          passed += 1;
        }
      }
    }
    assert.equal(passed, atoms);
  }
});

test("know.infer.HornRules.rule: an index past every list is absent, as on the other surfaces", () => {
  const rules = new HornRules(4, E3[1]);
  assert.deepEqual(rules.rule(2n), [[1], 2]);
  // WebAssembly's word holds no index from 2^32 up: it is past the end all the same, and never cut to fit.
  for (const index of [3, 2 ** 24, 2 ** 32 - 1, 2 ** 32, 2 ** 32 + 2, 2 ** 53 - 1, 2n ** 32n + 2n, 2n ** 64n - 1n]) {
    assert.equal(rules.rule(index), undefined, String(index));
  }
  assert.throws(() => rules.rule(2n ** 64n), refused("Overflow"));
  for (const bad of [-1, 1.5, "1", true]) assert.throws(() => rules.rule(bad), refused("OutsideDomain"), String(bad));
});
