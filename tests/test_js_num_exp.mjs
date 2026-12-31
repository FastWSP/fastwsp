// ground.num from Node, against the packed npm package: exp of a fraction between two bounds in fixed point, and
// exp(x) < q decided or left undecided (ExpFixed, expFixed, verifyExpFixed, ExpBelow, expBelow, verifyExpBelow); the
// texts, bytes and digests are the ones Rust and Python give, each end a BigInt of any size.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { ExpBelow, ExpFixed, expBelow, expFixed, verifyExpBelow, verifyExpFixed } = ground.num;
const refused = (name, words) => (e) => e.name === name && (words === undefined || e.message.includes(words));
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const D17 = ["1/50331648", "154019550987823383580677224005633/154019547927729872281849439453184"];

// x, places, halvings, guard, terms, lo, hi (undefined where it is long), bytes().length, digest: the design's
// examples 1 to 25, the last four at 65,536 places.
const FIXED = [
  [0, 0, 0, 0, 0, 1n, 1n, 64, "081e4ef26c69ad0d6bcfa62514f5d0f596018739341407ecad0cf5c201e55fe5"],
  [0, 8, 0, 0, 0, 256n, 256n, 68, "70057a1784d3b8092bfc21021e02d561e92b69b3bba76be84fc71f4aa6e88352"],
  [1, 0, 1, 36, 11, 2n, 3n, 66, "b8899fffa86af2dcf8114387f2f90db8c1502efb151c8bf40165fc8ff8f9886f"],
  [1, 8, 1, 36, 13, 695n, 696n, 70, "76f974067cb5bdefc02b13e818e983c85682aada198569fd41c1740571aea9d0"],
  [1, 64, 1, 36, 24, 50143449209799256682n, 50143449209799256683n, 105, "3d8472c703a3c64db86f01f14e41e52cbfe6714a5316a1bed2daff6300434a09"],
  [-1, 16, 1, 36, 15, 24109n, 24110n, 76, "04b73d4a5991fc18cd1c551c97df8d96dc28760a8340de94e0735dd164605b58"],
  [-1, 64, 1, 36, 24, 6786177901268885274n, 6786177901268885275n, 104, "c836341e8ed08df7bee4e30cb8aebf717004d72cc1bf5b6431a02e3580e959b5"],
  ["1/2", 16, 0, 33, 14, 108050n, 108051n, 79, "dc946fc01f0d474bc1de8b710d155983694db7786a2ce165d2c6f50f7ca5dcf0"],
  ["-1/2", 16, 0, 33, 14, 39749n, 39750n, 78, "a62e08750bd2a34c55188d9a464e19618e0eed0f00bf12f7c6ab0dfd36327efe"],
  [2, 16, 2, 39, 15, 484249n, 484250n, 77, "b982335ba4348af25f6e051856d274053bf9545d4681590dd4e6fd6c15ad5183"],
  [10, 16, 5, 57, 17, 1443526462n, 1443526463n, 86, "6637dead2acd8d721a9cda8075cd4c2e2e59fe11e6f0eca528f205ff6995c13e"],
  [-10, 64, 5, 57, 25, 837480885292947n, 837480885292948n, 97, "eca2d8e52bdb4ee4870a8309736ef51ad4cc946c2583ca62c50a0fbedf5d834f"],
  ["1/3", 32, 0, 33, 16, 5994109723n, 5994109724n, 87, "f8d35e5c7b7b451e2208d9404a1b806a3cfbdb29b22070e8cb8271f9d425f966"],
  ["-7/3", 32, 3, 42, 17, 416491430n, 416491431n, 86, "9efa85fbb64e294905bad4beb40dcc5df5f6a432e97032f29bc30fe2749335f8"],
  [100, 8, 8, 193, 39, undefined, undefined, 159, "4a21357065d26c06131c121ec4d24e1b094a93114e2307c3e17f52baa5f93723"],
  [-100, 160, 8, 193, 60, 54368n, 54369n, 80, "9b23a3bdd68327e38dcc2e4a9eb46550937a9c34b2a87b08532b693043c606ba"],
  ["1/170141183460469231731687303715884105727", 64, 0, 33, 1, 18446744073709551616n, 18446744073709551617n, 144, "8a7b7ee29f2c0aae492a9be50ce088df180c26ca73f91a4e752f795987030d8a"],
  ["-1/170141183460469231731687303715884105727", 64, 0, 33, 1, 18446744073709551615n, 18446744073709551616n, 145, "ecd592eecea1108a32d677c707acb7ed5b9355560ecbfdfbb0b0fe52d097afef"],
  ["1/1099511627777", 40, 0, 33, 2, 1099511627776n, 1099511627778n, 104, "1d64af36488139037ffcf5fefb6388cab6342f498697a457ff3bccb7eae05265"],
  ["-1/1099511627777", 40, 0, 33, 2, 1099511627774n, 1099511627776n, 105, "5877905684d12c370120252aefbef98f34eab7817d8a284ce7cf0597cef1c2e4"],
  [4096, 0, 13, 5969, 668, undefined, undefined, 3629, "c45a9a7977d6dcd950bec668ba76d65b3d73f0aa0adb7aacff3cf695b30d1c96"],
  [-4096, 64, 13, 5969, 674, 0n, 1n, 75, "ce65fad534f38171e66b3376bb3f6c526cfc1353c45122629a014337b6e74c18"],
  [4096, 64, 13, 5969, 674, undefined, undefined, 3670, "1ba1c8f8614c7391543114f5ff5b988a15f36586a02af97ba2434ff1035f5e22"],
  ["170141183460469231731687303715884105727/41538374868278621028243970633760768", 64, 13, 5969, 674, undefined, undefined, 3741, "00b97e13dbb871d709b9e559473688ce14522df599530f94a5a3124e45214f9f"],
  ["-170141183460469231731687303715884105727/41538374868278621028243970633760768", 64, 13, 5969, 674, 0n, 1n, 146, "5ca178046b19f9bd2d8d3611daccdb48d37fe28fd47b188a9ae02622b58db7d3"],
  [4096, 65536, 13, 5969, 5916, undefined, undefined, 43092, "902699a26fe2005497c17737f17d9b7a46cd459b1fb840e09858ffacfce4494a"],
  [-4096, 65536, 13, 5969, 5916, undefined, undefined, 35977, "bdec1aa37c8fc7617c67c2b11650ddca21ac7e580d0e9bf26b0e5fadc4f503c2"],
  ["1/3", 65536, 0, 33, 5246, undefined, undefined, 39530, "a7dd20e9321849000ebaa27476189ab149e3bf27bed9053bb7e332e11bb71813"],
  ["-1/3", 65536, 0, 33, 5246, undefined, undefined, 39531, "38a1d2a7e69783b4868bd0e99cfb8de0f56d5a4b73b637f99ed7992c77e63933"],
];
const DECISIONS = [
  ["D1", 1, 3, 11, "below", 1, 137, "ee2db78df776307718053a22e4bdde355ae8e1760f465bf81f6a76a2f67675a9"],
  ["D2", 1, "679570457/250000000", 11, "at_least", 1, 158, "f51ba6bf648cdbfbccac6d3391e0328f107fa6c5393a97c59a518c67f57b9d82"],
  ["D3", 1, "2718281829/1000000000", 11, "below", 1, 157, "01042d2486e1483a7e640615830f487f989ad79cacac8451417d1dff51ea96a7"],
  ["D4", 0, 1, 0, "at_least", 0, 53, "5eb560ed86ea1eea77464bea36298a97c23fc399f0eea154e383cafcbfa7fc9c"],
  ["D5", 0, "3/2", 0, "below", 0, 52, "877367eaecf7fb0ec94355a1420a21e87d1ff23e22d8c1bb9f1275f3ece1aec5"],
  ["D6", 5, 0, 0, "at_least", 0, 53, "f9bf9e71e8f6caf84e84ab85fa041c78dbc2259c965ec2a97edc41c72059bef1"],
  ["D7", 5, -7, 0, "at_least", 0, 54, "3209a44984450461436bd727a78e1f937f62f88b2202ca1dfd46767e3e4f362c"],
  ["D8", "1/85070591730234615865843651857942052864", "85070591730234615865843651857942052865/85070591730234615865843651857942052864", 11, "at_least", 2, 293, "840ab836cdd7f6c3f7d3246811b095b25acf0c25d90051de09bcd1df1f0abd60"],
  ["D9", "1/4611686018427387904", "42535295865117307942145197965825802241/42535295865117307932921825928971026432", 11, "at_least", 2, 274, "7c8aa32e53c71f0bd51cdd656a0061c7bad9e81962603ed6d3d390d5009148dc"],
  ["D10", -100, "1/170141183460469231731687303715884105727", 11, "below", 2, 144, "84944fbd284ae7b43992f1bb1206c79f53a2160a4b994baad50f94f5790b6419"],
  ["D11", 88, "170141183460469231731687303715884105727", 11, "below", 1, 253, "b19725f6329f362719c227eaa8b45d0c57f5944c0292cad258b0e0ecfde1bdd4"],
  ["D12", 89, "170141183460469231731687303715884105727", 11, "at_least", 1, 256, "02dcb5f5314e3345b294c1b647bea368239f6c29327c267a63683f360c37a99c"],
  ["D13", -1, "36787944117/100000000000", 11, "at_least", 1, 162, "f3066c79312d635f07367c9d0559ab5889ca22e7c3e2afdcf944bd1e5173b9a8"],
  ["D14", -1, "18393972059/50000000000", 11, "below", 1, 158, "09d6d0358b0dbf4317fa7c54e29486361a61fe1c63d975dc10598dc38828d913"],
  ["D15", 4096, "170141183460469231731687303715884105727", 11, "at_least", 1, 3743, "6ff1708d270e6294358808cee051acef98cd2f2db36c6eb6cc7b55e2ba0ba86c"],
  ["D16", -4096, "1/170141183460469231731687303715884105727", 11, "below", 2, 148, "d02266ab9ae47a046a548bc35d8ea0c2a548442c9c100a444cebb745ed136ecc"],
  ["D17", "1/50331648", "154019550987823383580677224005633/154019547927729872281849439453184", 11, "at_least", 3, 332, "9fd3e189200da1a378354ed693e2feaadbda65846d2ad5476e3916786a33a7be"],
  ["U1", 1, 3, 0, "undecided", 0, 54, "fd532a3fca449e64bf11e9d1a6cf8bd7a4a04bf06ddc1914c0193dae25f85812"],
  ["U2", "1/85070591730234615865843651857942052864", "85070591730234615865843651857942052865/85070591730234615865843651857942052864", 1, "undecided", 1, 255, "ec3d9ee6629ffd9d59e3a4420a0782dc9b39c02fd1dd7da20bcc9ffd108fb24c"],
  ["U3", "1/50331648", "154019550987823383580677224005633/154019547927729872281849439453184", 1, "undecided", 1, 215, "f8097118bc945d6d56bb1b994a7355742e02e6dadf50c927243b65f9498f2d5f"],
  ["U4", "1/50331648", "154019550987823383580677224005633/154019547927729872281849439453184", 2, "undecided", 2, 254, "41205752857452b60d869b15b4a18ae08eda7ad9a0633654e079240c13dd6acc"],
];

test("ground.num.expFixed: the worked enclosures, to the byte and the digest", () => {
  for (const [x, p, k, g, d, lo, hi, size, digest] of FIXED) {
    const e = expFixed(x, p);
    assert.deepEqual([e.x, e.places, e.halvings, e.guard, e.terms], [String(x), p, k, g, d], `${x} ${p}`);
    if (lo !== undefined) assert.deepEqual([e.lo, e.hi], [lo, hi]);
    assert.ok(0n <= e.lo && e.lo <= e.hi && e.hi <= e.lo + 2n);
    assert.deepEqual([e.bytes().length, e.digest(), sha(e.bytes())], [size, digest, digest]);
    assert.equal(new TextDecoder().decode(e.bytes()), e.text());
    assert.deepEqual([...verifyExpFixed(x, e)], []);
    assert.ok(new ExpFixed(x, p, e.lo, e.hi, k, g, d).equals(e));
  }
  const e = expFixed(1, 8);
  assert.equal(e.text(), "num-exp-fixed\nx 1\nplaces 8\nlo 695\nhi 696\nhalvings 1\nguard 36\nterms 13\n");
  assert.ok(expFixed("-1/2", 16).equals(expFixed(new ground.num.Rational(-1n, 2n), 16)));
  assert.ok(Object.isFrozen(verifyExpFixed(1, e)));
});

test("ground.num.expBelow: the worked decisions, to the byte and the digest", () => {
  for (const [tag, x, q, budget, verdict, evaluations, size, digest] of DECISIONS) {
    const d = expBelow(x, q, budget, tag[0] === "U" ? "undecided" : "refuse");
    assert.deepEqual([d.x, d.q, d.verdict, d.evaluations], [String(x), String(q), verdict, evaluations], tag);
    assert.deepEqual([d.bytes().length, d.digest(), sha(d.bytes())], [size, digest, digest]);
    assert.deepEqual([...verifyExpBelow(x, q, d)], []);
    const e = d.enclosure;
    assert.equal(e === undefined, evaluations === 0, tag);
    if (e !== undefined) {
      assert.equal(e.places, 64 * 2 ** (evaluations - 1));
      assert.deepEqual([...verifyExpFixed(x, e)], []);
    }
    assert.ok(new ExpBelow(x, q, verdict, evaluations, e).equals(d), tag);
    if (e !== undefined) assert.deepEqual([...verifyExpFixed(x, e)], [], "the caller keeps its enclosure");
  }
  const d = expBelow(0, "3/2", 0);
  assert.equal(d.text(), "num-exp-below\nx 0\nq 3/2\nverdict below\nevaluations 0\n");
  assert.ok(new ExpBelow(0, "3/2", "below", 0, null).equals(d));
});

test("ground.num.expBelow: a spent budget is refused, or left undecided at the caller's choice", () => {
  const [x, q] = D17;
  for (const b of [0, 1, 2]) {
    assert.throws(() => expBelow(x, q, b), (e) => e.name === "BudgetSpent" && e.budget === b);
    assert.throws(() => expBelow(x, q, b, null), refused("BudgetSpent"));
    const d = expBelow(x, q, b, "undecided");
    assert.deepEqual([d.verdict, d.evaluations], ["undecided", b]);
    assert.deepEqual([...verifyExpBelow(x, q, d)], []);
  }
  assert.ok(expBelow(x, q, 3, "refuse").equals(expBelow(x, q, 3)));
});

test("ground.num.ExpFixed: the ends cross as a BigInt, a text or a safe integer, and the checker answers at the caps", () => {
  const e = expFixed(1, 64);
  for (const [lo, hi] of [[e.lo, e.hi], [String(e.lo), String(e.hi)]]) {
    assert.ok(new ExpFixed(1, 64, lo, hi, 1, 36, 24).equals(e));
  }
  assert.ok(new ExpFixed(1, 0, 2, 3, 1, 0, 2).equals(new ExpFixed(1, 0, 2n, "3", 1, 0, 2n)));
  const heavy = expFixed(4096, 65536);
  assert.equal(heavy.lo.toString(2).length, 71446);
  assert.ok(new ExpFixed(4096, 65536, heavy.lo, heavy.hi, 13, 5969, 5916).equals(heavy));
  for (const [bad, name] of [[2.5, "InexactRefused"], [2 ** 53, "InexactRefused"], [[], "OutsideDomain"],
    [null, "OutsideDomain"], ["x", "GrammarError"], ["2.5", "GrammarError"]]) {
    assert.throws(() => new ExpFixed(1, 0, 2, bad, 1, 0, 2), refused(name), String(bad));
    assert.throws(() => new ExpFixed(1, 0, bad, 3, 1, 0, 2), refused(name), String(bad));
  }
  assert.throws(() => new ExpFixed(1, 0, 2, 1n << (64n * 4096n), 1, 0, 2), (e) => e.name === "BudgetSpent" && e.budget === 4096);
  assert.equal(new ExpFixed(1, 0, 2, (1n << (64n * 4096n)) - 1n, 1, 0, 2).hi.toString(2).length, 64 * 4096);
  for (const [k, g, d, reasons] of [[16, 32768, 98306, 0], [0, 0, 1, 1], [16, 32768, 1, 2]]) {
    assert.equal(verifyExpFixed(4096, new ExpFixed(4096, 65536, heavy.lo, heavy.hi, k, g, d)).length, reasons, `${k} ${g} ${d}`);
  }
});

test("ground.num: every refusal by its name and operation", () => {
  const e = expFixed(1, 64);
  const calls = [(n) => expFixed(1, n), (n) => expBelow(1, 3, n), (n) => new ExpFixed(1, n, 2, 3, 1, 0, 2),
    (n) => new ExpFixed(1, 0, 2, 3, n, 0, 2), (n) => new ExpFixed(1, 0, 2, 3, 1, n, 2),
    (n) => new ExpFixed(1, 0, 2, 3, 1, 0, n), (n) => new ExpBelow(1, 3, "below", n, e)];
  for (const [n, name] of [[1.5, "OutsideDomain"], [true, "OutsideDomain"], [-1, "OutsideDomain"], ["8", "OutsideDomain"],
    [null, "OutsideDomain"], [2 ** 32, "Overflow"], [2n ** 64n, "Overflow"]]) {
    for (const call of calls) assert.throws(() => call(n), refused(name), String(n));
  }
  for (const call of [() => expFixed(0.5, 8), () => expBelow(0.5, 3, 1), () => expBelow(1, 2.5, 1),
    () => verifyExpFixed(0.5, e), () => verifyExpBelow(1, 0.5, expBelow(1, 3, 1)),
    () => new ExpFixed(0.5, 64, e.lo, e.hi, 1, 36, 24), () => new ExpBelow(1, 0.5, "below", 1, e)]) {
    assert.throws(call, refused("InexactRefused"));
  }
  for (const word of ["Below", "at-least", "above", "", 7]) {
    assert.throws(() => new ExpBelow(1, 3, word, 1, e), refused("OutsideDomain", "a verdict on an exponential"));
  }
  for (const word of ["Refuse", "undecide", "", 5]) {
    assert.throws(() => expBelow(1, 3, 0, word), refused("OutsideDomain", "the end of a budget"));
  }
  for (const other of ["an enclosure", 1, {}, expBelow(1, 3, 1)]) {
    assert.throws(() => new ExpBelow(1, 3, "below", 1, other), refused("OutsideDomain", "an enclosure"));
  }
  for (const p of [65537, 2 ** 32 - 1]) assert.throws(() => expFixed(1, p), refused("OutsideDomain", "an exponential in fixed point"));
  for (const x of [4097, -4097, "8193/2", Number.MAX_SAFE_INTEGER, "-170141183460469231731687303715884105728"]) {
    assert.throws(() => expFixed(x, 0), refused("OutsideDomain", "an exponential in fixed point"), String(x));
  }
  for (const [b, x] of [[12, 1], [2 ** 32 - 1, 1], [0, 4097]]) {
    assert.throws(() => expBelow(x, 0, b, "undecided"), refused("OutsideDomain", "a decision on an exponential"));
  }
  for (const args of [[1, 65537, 0, 1, 0, 33, 1], [4097, 0, 0, 1, 0, 33, 1], [1, 0, -1, 1, 1, 36, 11],
    [1, 0, 3, 2, 1, 36, 11], [1, 0, 2, 3, 17, 36, 11], [1, 0, 2, 3, 1, 32769, 11], [0, 0, 1, 1, 0, 0, 1],
    [1, 0, 2, 3, 1, 0, 0], [1, 0, 2, 3, 1, 0, 3]]) {
    assert.throws(() => new ExpFixed(...args), refused("OutsideDomain", "an exponential in fixed point"), String(args));
  }
  for (const [x, n, enc] of [[1, 12, undefined], [4097, 0, undefined], [1, 1, null], [1, 0, e], [2, 1, e], [1, 2, e]]) {
    assert.throws(() => new ExpBelow(x, 3, "below", n, enc), refused("OutsideDomain", "a decision on an exponential"));
  }
  assert.equal(expBelow(4096, "-170141183460469231731687303715884105728", 0).verdict, "at_least");
});

test("ground.num: forged ends and turned verdicts are refused, loosened ends pass", () => {
  const [x, p] = ["-7/3", 16];
  const e = expFixed(x, p);
  const made = (lo, hi, places = p) => new ExpFixed(x, places, lo, hi, e.halvings, e.guard, e.terms);
  assert.equal(verifyExpFixed(x, made(e.lo + 1n, e.hi)).length, 1);
  assert.equal(verifyExpFixed(x, made(e.lo, e.hi - 1n)).length, 1);
  assert.deepEqual([...verifyExpFixed(x, made(e.lo - 1n, e.hi + 1n))], []);
  assert.notEqual(verifyExpFixed(x, made(e.lo, e.hi, p + 1)).length, 0);
  assert.equal(verifyExpFixed("-4/3", e).length, 1);
  const d = expBelow(1, 3, 11);
  for (const verdict of ["at_least", "undecided"]) {
    assert.equal(verifyExpBelow(1, 3, new ExpBelow(1, 3, verdict, 1, d.enclosure)).length, 1);
  }
  assert.equal(verifyExpBelow(2, 3, d).length, 1);
  assert.equal(verifyExpBelow(1, 4, d).length, 1);
});
