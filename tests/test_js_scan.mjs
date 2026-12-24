// ground.scan from Node, against the packed npm package: a table of names (Names), every place its names stand in
// a text of bytes (Matcher, ScanState, a Hit a frozen record), held against a plain search; the bytes and digests
// are the ones Rust and Python give.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Matcher, Names, ScanState, hitsBytes, hitsDigest, verify } = ground.scan;
const u8 = (text) => new TextEncoder().encode(text);
const text = (bytes) => new TextDecoder().decode(bytes);
const table = (names, limit = 1 << 24) => new Names(names.map(u8), limit);
const hits = (list) => list.map(([start, end, pattern]) => ({ start, end, pattern }));
const E1 = ["he", "she", "his", "hers"];
const LOWER = "abcdefghijklmnopqrstuvwxyz";
const refused = (name, operation) => (e) => e.name === name && (operation === undefined || e.operation === operation);

// Every standing occurrence by a plain search, in the order of the end and then the start.
function plain(names, boundary, t) {
  const found = [];
  [...names].sort().forEach((name, pattern) => {
    for (let start = 0; start < t.length; start++) {
      const end = start + name.length;
      if (t.slice(start, end) === name && (start === 0 || !boundary.includes(t[start - 1]))
        && (end === t.length || !boundary.includes(t[end]))) found.push({ start, end, pattern });
    }
  });
  return found.sort((a, b) => a.end - b.end || a.start - b.start);
}

function strings(least, most) {
  const all = [];
  for (let n = least; n <= most; n++) {
    for (let code = 0; code < 1 << n; code++) {
      all.push(Array.from({ length: n }, (_, i) => "ab"[(code >> i) & 1]).join(""));
    }
  }
  return all;
}

test("ground.scan.Names: names are numbered in byte order, whatever order they came in", () => {
  const t = table(E1, 100);
  assert.deepEqual([t.len(), t.nodes()], [4, 10]);
  ["he", "hers", "his", "she"].forEach((name, i) => {
    assert.equal(t.number(u8(name)), i);
    assert.equal(text(t.name(i)), name);
  });
  assert.deepEqual([t.number(u8("h")), t.number(u8("")), t.name(4), t.name(2 ** 32 - 1)],
    [undefined, undefined, undefined, undefined]);
  assert.deepEqual(["hers and his", "her", "h", "", "ushers"].map((x) => t.longestPrefix(u8(x))),
    [1, 0, undefined, undefined, undefined]);
  assert.equal(table([...E1].reverse(), 10).digest(), t.digest());
});

test("ground.scan.Names: the bytes and the digest are the ones every surface gives", () => {
  const t = table(E1, 100);
  const b = t.bytes();
  assert.ok(b instanceof Uint8Array);
  assert.deepEqual([b.length, text(b.slice(0, 16)), text(b.slice(80))], [89, "names 4 9      \n", "hersisshe"]);
  assert.equal(t.digest(), "0bfa3ff5fcc957afc742d40d11105cbe3fa5101592e116e90524272af5f44080");
  assert.deepEqual(Names.read(b, 10).bytes(), b);
  const none = new Names([], 1);
  assert.deepEqual([none.len(), none.nodes(), text(none.bytes())], [0, 1, "names 0 0      \n"]);
  assert.equal(none.digest(), "18774fa27d426e5d407ce3468a3cf3229d43f0fc90a5e30ba440c6501eb9a5db");
  const extreme = new Names([Uint8Array.of(0), Uint8Array.of(0, 255), Uint8Array.of(255)], 9);
  assert.equal(extreme.digest(), "e556c49be0e7b2fa836126b9bef150b66e207a392bac7ad931ba84ee277b48dd");
  assert.deepEqual(new Matcher(extreme, u8("")).find(Uint8Array.of(255, 0, 255), 9),
    hits([[0, 1, 2], [1, 2, 0], [1, 3, 1], [2, 3, 2]]));
});

test("ground.scan.Names: what is outside the domain is refused", () => {
  const most = 1 << 24;
  for (const [names, limit] of [[[""], 9], [["a", "a"], 9], [["a"], most + 1], [["ab"], 2], [[], 0]]) {
    assert.throws(() => table(names, limit), refused("OutsideDomain", "a table of names"));
  }
  assert.equal(table(["ab"], 3).nodes(), 3);
  assert.equal(table(["a"], most).len(), 1);
  assert.throws(() => table(["a"], 2 ** 32), refused("Overflow"));
  for (const limit of [-1, 1.5, "9", undefined]) assert.throws(() => new Names([u8("a")], limit), refused("OutsideDomain"));
  assert.throws(() => new Names(["a"], 9), refused("OutsideDomain"));
  assert.throws(() => new Names("a", 9), refused("OutsideDomain"));
  const good = table(E1, 100).bytes();
  const spoiled = [good.slice(0, 88), Uint8Array.of(...good, 32), u8(""), u8("names 0 0\n"), u8("named 0 0      \n"),
    u8("names 00 0     \n"), good.with(24, 1)];
  for (const data of spoiled) assert.throws(() => Names.read(data, 100), refused("OutsideDomain", "a table of names read from bytes"));
  for (const limit of [9, most + 1]) assert.throws(() => Names.read(good, limit), refused("OutsideDomain"));
});

test("ground.scan.Matcher: a name inside a longer one is given, and the failure chain gives those that end inside", () => {
  const m = new Matcher(table(E1, 100), u8(""));
  const found = m.find(u8("ushers"), 3);
  assert.deepEqual(found, hits([[1, 4, 3], [2, 4, 0], [2, 6, 1]]));
  assert.ok(Object.isFrozen(found) && Object.isFrozen(found[0]));
  assert.equal(m.digest(), "c8bb3664ff82fdd9a0d33fa6c214e79dabf822da444a92d62e836452e25687d4");
  assert.deepEqual([m.mostAtOnce(), m.boundary().length, m.names().digest()], [2, 0, table(E1).digest()]);
  assert.deepEqual(m.bytes(), Uint8Array.of(...u8("matcher\n"), ...new Uint8Array(32), ...table(E1).bytes()));
  const s = m.start();
  assert.ok(s instanceof ScanState);
  assert.deepEqual(m.push(s, u8("ush"), 0), { hits: [], read: 3 });
  assert.equal(s.position(), 3);
  const b = m.stateBytes(s);
  assert.deepEqual([b.length, text(b.slice(0, 8)), text(b.slice(64))], [66, "scan   \n", "sh"]);
  assert.equal(m.stateDigest(s), "a83d9d2f9a6b28e3a80f4ec0bdd4e2be86baf5ce9a1c4d36b164294af10b3dbb");
  assert.deepEqual(m.close(s), []);
  const t = table(["a", "ab", "bab", "bc", "bca", "c", "caa"], 100);
  const seven = new Matcher(t, u8("")).find(u8("abccab"), 7);
  assert.deepEqual(seven, hits([[0, 1, 0], [0, 2, 1], [1, 3, 3], [2, 3, 5], [3, 4, 5], [4, 5, 0], [4, 6, 1]]));
  assert.deepEqual(verify(t, u8(""), u8("abccab"), seven), []);
});

test("ground.scan.Matcher: a class settles a hit at the byte after it, or at the close", () => {
  const t = table(["he", "she"], 100);
  const m = new Matcher(t, u8([...LOWER].reverse().join("") + "aa"));
  const whole = u8("he she ushers he");
  const s = m.start();
  assert.deepEqual(m.push(s, whole, 9), { hits: hits([[0, 2, 0], [3, 6, 1]]), read: 16 });
  assert.deepEqual([m.close(s), m.close(s), s.position()], [hits([[14, 16, 0]]), hits([[14, 16, 0]]), 16]);
  assert.equal(text(m.boundary()), LOWER);
  assert.equal(m.digest(), "16eb1332d31ee3f511c776b0be2ada68a716c8ad708f39be075b88681c45414e");
  const b = m.stateBytes(s);
  assert.deepEqual([b.length, [...b.slice(64)]], [70, [104, 101, 1, 0, 1, 1]]);
  assert.equal(m.stateDigest(s), "c3263d4ee3356ef1eaa749d8981a3906f9d1062ed11f1bfd9060f37ab74dc218");
  assert.deepEqual(new Matcher(t, u8("")).find(whole, 6),
    hits([[0, 2, 0], [3, 6, 1], [4, 6, 0], [8, 11, 1], [9, 11, 0], [14, 16, 0]]));
  const x = new Matcher(t, u8("x"));
  assert.deepEqual([x.find(u8("hex"), 9), x.find(u8("xhe"), 9), x.find(u8("she"), 9)],
    [[], [], hits([[0, 3, 1], [1, 3, 0]])]);
});

test("ground.scan.Matcher: a budget stops before the byte that would pass it, and loses nothing", () => {
  const names = ["a", "aa", "aaa"];
  const m = new Matcher(table(names, 100), u8(""));
  assert.equal(m.mostAtOnce(), 3);
  const s = m.start();
  assert.deepEqual(m.push(s, u8("aaaa"), 2), { hits: hits([[0, 1, 0]]), read: 1 });
  assert.deepEqual(m.push(s, u8("aaa"), 2), { hits: hits([[0, 2, 1], [1, 2, 0]]), read: 1 });
  const before = m.stateBytes(s);
  assert.throws(() => m.push(s, u8("aa"), 2), (e) => e.name === "BudgetSpent" && e.budget === 2);
  assert.deepEqual([s.position(), m.stateBytes(s)], [2, before]);
  assert.deepEqual(m.push(s, u8("aa"), 3), { hits: hits([[0, 3, 2], [1, 3, 1], [2, 3, 0]]), read: 1 });
  assert.deepEqual(m.push(s, u8("a"), 3), { hits: hits([[1, 4, 2], [2, 4, 1], [3, 4, 0]]), read: 1 });
  assert.throws(() => m.find(u8("aaaa"), 8), refused("BudgetSpent"));
  assert.deepEqual(m.find(u8("aaaa"), 9), plain(names, "", "aaaa"));
  assert.equal(m.find(u8("aaaa"), 2 ** 32 - 1).length, 9);
  assert.throws(() => m.push(m.start(), u8("a"), 0), refused("BudgetSpent"));
  assert.deepEqual(m.push(m.start(), u8("bbb"), 0), { hits: [], read: 3 });
  for (const budget of [-1, 2 ** 32, 1.5, "1"]) assert.throws(() => m.find(u8("a"), budget));
});

test("ground.scan.Matcher: every small scan is the plain search, however it is cut", () => {
  const pool = strings(1, 2);
  const texts = strings(0, 5);
  const sets = [[]];
  pool.forEach((a, i) => {
    sets.push([a]);
    pool.slice(i + 1).forEach((b) => sets.push([a, b]));
  });
  for (const names of sets) {
    const t = table(names);
    for (const boundary of ["", "a", "b", "ab"]) {
      const m = new Matcher(t, u8(boundary));
      const budget = m.mostAtOnce();
      for (const whole of texts) {
        const want = plain(names, boundary, whole);
        assert.deepEqual(m.find(u8(whole), 2 ** 32 - 1), want);
        assert.deepEqual(verify(t, u8(boundary), u8(whole), want), []);
        const end = m.start();
        m.push(end, u8(whole), 2 ** 32 - 1);
        for (let cut = 0; cut <= whole.length; cut++) {
          let state = m.start();
          const got = [];
          for (let chunk of [u8(whole.slice(0, cut)), u8(whole.slice(cut))]) {
            while (chunk.length > 0) {
              const pushed = m.push(state, chunk, budget);
              assert.ok(pushed.read > 0 && pushed.hits.length <= budget);
              got.push(...pushed.hits);
              chunk = chunk.slice(pushed.read);
            }
            state = m.readState(m.stateBytes(state));
          }
          assert.equal(m.stateDigest(state), m.stateDigest(end));
          assert.deepEqual([...got, ...m.close(state)], want, JSON.stringify([names, boundary, whole, cut]));
        }
      }
    }
  }
});

test("ground.scan.ScanState: a state belongs to one matcher, and reads back only as written", () => {
  const m = new Matcher(table(E1, 100), u8(""));
  for (const other of [new Matcher(table(["a"], 100), u8("")), new Matcher(table(E1, 100), u8("x"))]) {
    const s = other.start();
    assert.throws(() => m.push(s, u8("he"), 9), refused("OutsideDomain", "a scan"));
    assert.throws(() => m.close(s), refused("OutsideDomain", "a scan"));
    assert.throws(() => m.stateBytes(s), refused("OutsideDomain", "a scan"));
    assert.throws(() => m.stateDigest(s), refused("OutsideDomain", "a scan"));
    assert.throws(() => m.readState(other.stateBytes(s)), refused("OutsideDomain", "a scan's state read from bytes"));
    assert.equal(s.position(), 0);
  }
  const c = new Matcher(table(["he", "she"], 100), u8(LOWER));
  const s = c.start();
  c.push(s, u8("a he"), 9);
  const good = c.stateBytes(s);
  assert.deepEqual([...good.slice(64)], [104, 101, 1, 0, 1, 1]);
  for (const [at, to] of [[4, 120], [8, good[8] ^ 1], [56, 5], [48, 5], [48, 3], [65, 120], [66, 2], [69, 0], [68, 0]]) {
    assert.throws(() => c.readState(good.with(at, to)), refused("OutsideDomain"), String(at));
  }
  for (const data of [u8(""), good.slice(0, 63), good.slice(0, 69), Uint8Array.of(...good, 0)]) {
    assert.throws(() => c.readState(data), refused("OutsideDomain"));
  }
});

test("ground.scan.ScanState: the last position refuses one more byte, and a position past 2^53 - 1 is a BigInt", () => {
  const m = new Matcher(table(E1, 100), u8(""));
  const b = m.stateBytes(m.start());
  const last = m.readState(Uint8Array.of(...b.slice(0, 40), ...new Uint8Array(8).fill(255), ...b.slice(48)));
  assert.equal(last.position(), 2n ** 64n - 1n);
  assert.throws(() => m.push(last, u8("h"), 2 ** 32 - 1), refused("Overflow", "a scan"));
  assert.equal(last.position(), 2n ** 64n - 1n);
  assert.deepEqual(m.stateBytes(last).slice(40, 48), new Uint8Array(8).fill(255));
  assert.deepEqual(m.push(last, u8(""), 0), { hits: [], read: 0 });
  const safe = m.readState(Uint8Array.of(...b.slice(0, 40), ...new Uint8Array(6).fill(255), 31, 0, ...b.slice(48)));
  assert.equal(safe.position(), 2 ** 53 - 1);
  // A hit past the largest safe integer: its offsets are BigInts, and they are read back as they are given.
  const far = m.readState(Uint8Array.of(...b.slice(0, 40), ...new Uint8Array(7), 1, ...b.slice(48)));
  assert.deepEqual(m.push(far, u8("he"), 9), { hits: [{ start: 2n ** 56n, end: 2n ** 56n + 2n, pattern: 0 }], read: 2 });
  assert.equal(far.position(), 2n ** 56n + 2n);
  const empty = m.start();
  assert.deepEqual([m.push(empty, u8(""), 0), m.close(empty), m.find(u8(""), 0)], [{ hits: [], read: 0 }, [], []]);
});

test("ground.scan.verify: every spoiled list is refused, and the true one passes", () => {
  const t = table(["he", "she"], 100);
  const whole = "he she ushers he";
  const found = new Matcher(t, u8(LOWER)).find(u8(whole), 9);
  assert.deepEqual(found, hits([[0, 2, 0], [3, 6, 1], [14, 16, 0]]));
  assert.deepEqual(verify(t, u8(LOWER), u8(whole), found), []);
  assert.deepEqual(verify(table(["she", "he"], 100), u8("zz" + [...LOWER].reverse().join("")), u8(whole), found), []);
  const spoiled = [found.slice(1), found.slice(0, 2), [found[0], ...found], [found[1], found[0], found[2]],
    [found[0], found[1], { start: 9, end: 11, pattern: 0 }, found[2]]];
  found.forEach(({ start, end, pattern }, i) => {
    for (const forged of [{ start: start + 1, end, pattern }, { start, end: end + 1, pattern },
      { start, end, pattern: pattern ^ 1 }, { start, end, pattern: 2 }, { start: end, end: start, pattern }]) {
      spoiled.push(found.with(i, forged));
    }
    assert.notDeepEqual(verify(t, u8(LOWER), u8(whole).with(start, 122), found), []);
  });
  for (const list of spoiled) assert.notDeepEqual(verify(t, u8(LOWER), u8(whole), list), [], JSON.stringify(list));
  assert.equal(verify(t, u8(LOWER), u8(whole), Array(20).fill({ start: 0, end: 1, pattern: 9 })).length, 8);
  assert.equal(verify(t, u8(""), u8("he"), [{ start: 2n ** 64n - 1n, end: 2n ** 64n - 1n, pattern: 2 ** 32 - 1 }]).length, 1);
  for (const hit of [{ start: -1, end: 1, pattern: 0 }, { start: 0, end: 1, pattern: 2 ** 32 }, { start: 0.5, end: 1, pattern: 0 }, {}, 7]) {
    assert.throws(() => verify(t, u8(""), u8("he"), [hit]));
  }
  assert.throws(() => verify(t, u8(""), u8("he"), "hits"));
});

test("ground.scan.hitsBytes and hitsDigest: a head and three numbers a Hit", () => {
  assert.equal(text(hitsBytes([])), "hits 0 \n");
  const b = hitsBytes(hits([[1, 4, 3], [2n ** 64n - 1n, 0n, 2 ** 32 - 1]]));
  assert.deepEqual([text(b.slice(0, 8)), b.length], ["hits 2 \n", 56]);
  const read = new DataView(b.buffer, b.byteOffset);
  assert.deepEqual([0, 1, 2, 3, 4, 5].map((i) => read.getBigUint64(8 + 8 * i, true)),
    [1n, 4n, 3n, 2n ** 64n - 1n, 0n, 2n ** 32n - 1n]);
  assert.equal(hitsDigest(hits([[1, 4, 3], [2, 4, 0], [2, 6, 1]])),
    "9f219310abfb98ffb3ff8a6d1be3e3e4405392d4f909d2edd9a3d577ecc03202");
  assert.notEqual(hitsDigest(hits([[1, 4, 3]])), hitsDigest([]));
});

test("ground.scan: each whole number that crosses is taken, or refused by name", () => {
  const t = table(["he", "she"], 100);
  const m = new Matcher(t, u8(""));
  const [low, high] = [-(2n ** 127n), 2n ** 127n - 1n];
  // 32 bits: the limit, the budget, the number given to name and a hit's pattern. 2^64 as a number is no safe integer.
  const small = [[-1, "OutsideDomain"], [-1n, "OutsideDomain"], [2 ** 32, "Overflow"], [2n ** 32n, "Overflow"],
    [2 ** 64, "OutsideDomain"], [2n ** 64n, "Overflow"], [low, "OutsideDomain"], [high, "Overflow"]];
  for (const [value, name] of small) {
    const hit = { start: 0, end: 2, pattern: value };
    for (const call of [() => table(["a"], value), () => Names.read(t.bytes(), value), () => m.find(u8("he"), value),
      () => m.push(m.start(), u8("he"), value), () => t.name(value), () => verify(t, u8(""), u8("he"), [hit]),
      () => hitsBytes([hit]), () => hitsDigest([hit])]) {
      assert.throws(call, refused(name), String(value));
    }
  }
  // 64 bits: a hit's start and end, where 2^32 fits.
  const wide = [[-1, "OutsideDomain"], [-1n, "OutsideDomain"], [2 ** 64, "OutsideDomain"], [2n ** 64n, "Overflow"],
    [low, "OutsideDomain"], [high, "Overflow"]];
  for (const [value, name] of wide) {
    for (const hit of [{ start: value, end: 2, pattern: 0 }, { start: 0, end: value, pattern: 0 }]) {
      for (const call of [() => verify(t, u8(""), u8("he"), [hit]), () => hitsBytes([hit]), () => hitsDigest([hit])]) {
        assert.throws(call, refused(name), String(value));
      }
    }
  }
  assert.equal(verify(t, u8(""), u8("he"), [{ start: 2 ** 32, end: 2 ** 32 + 2, pattern: 0 }]).length, 1);
  assert.equal(hitsBytes([{ start: 2n ** 32n, end: 2n ** 64n - 1n, pattern: 2 ** 32 - 1 }]).length, 32);
  assert.deepEqual([t.name(2 ** 32 - 1), m.find(u8("he"), 2 ** 32 - 1)], [undefined, hits([[0, 2, 0]])]);
});

// Aho & Corasick 1975, Fig. 1 (p. 334): each state of the machine for he, she, his and hers by the string that
// represents it (p. 337), in the order Algorithm 2 enters them (p. 336).
const STATES = ["", "h", "he", "s", "sh", "she", "hi", "his", "her", "hers"];
// The string that represents the state a scan stands in, after the chunks: the suffix the state's bytes carry.
function after(m, ...chunks) {
  const s = m.start();
  for (const chunk of chunks) m.push(s, chunk, 2 ** 32 - 1);
  const b = m.stateBytes(s);
  return text(b.slice(64, 64 + Number(new DataView(b.buffer, b.byteOffset).getBigUint64(48, true))));
}

test("ground.scan: Aho and Corasick's Fig. 1 (p. 334), the goto, failure and output functions", () => {
  const m = new Matcher(table(E1, 100), u8(""));
  assert.equal(m.names().nodes(), STATES.length);
  // (a) Each state is reached by its string, and from state 0 every symbol but h and s leads back to 0.
  for (const u of STATES) assert.equal(after(m, u8(u)), u);
  const away = [];
  for (let b = 0; b < 256; b++) if (after(m, Uint8Array.of(b)) !== "") away.push(b);
  assert.deepEqual(away, [..."hs"].map((c) => c.charCodeAt(0)));
  // (b) f(s) is the state of the longest proper suffix that begins a keyword (Lemma 1, p. 337).
  [0, 0, 0, 1, 2, 0, 3, 0, 3].forEach((f, i) => assert.equal(after(m, u8(STATES[i + 1].slice(1))), STATES[f], `f(${i + 1})`));
  // (c) The output function: the keywords that end where the state's string ends.
  const output = { 2: ["he"], 5: ["she", "he"], 7: ["his"], 9: ["hers"] };
  STATES.forEach((u, s) => {
    const ending = m.find(u8(u), 9).filter((h) => h.end === u.length).map((h) => text(m.names().name(h.pattern)));
    assert.deepEqual(ending, output[s] ?? [], `output(${s})`);
  });
});

test("ground.scan: Aho and Corasick's Fig. 2 (p. 334) on ushers and Fig. 3 (p. 339), the next moves", () => {
  const m = new Matcher(table(E1, 100), u8(""));
  const ushers = "ushers";
  assert.deepEqual([0, 1, 2, 3, 4, 5, 6].map((i) => after(m, u8(ushers.slice(0, i)))), [0, 0, 3, 4, 5, 8, 9].map((s) => STATES[s]));
  assert.deepEqual(m.find(u8(ushers), 3), hits([[1, 4, 3], [2, 4, 0], [2, 6, 1]]));
  const moves = [[[0], { h: 1, s: 3 }], [[1], { e: 2, i: 6, h: 1, s: 3 }], [[9, 7, 3], { h: 4, s: 3 }],
    [[5, 2], { r: 8, h: 1, s: 3 }], [[6], { s: 7, h: 1 }], [[4], { e: 5, i: 6, h: 1, s: 3 }], [[8], { s: 9, h: 1 }]];
  let cells = 0;
  for (const [states, named] of moves) {
    for (const s of states) {
      for (let b = 0; b < 256; b++) {
        const to = named[String.fromCharCode(b)] ?? 0;
        assert.equal(after(m, u8(STATES[s]), Uint8Array.of(b)), STATES[to], `δ(${s}, ${b})`);
        cells++;
      }
    }
  }
  assert.equal(cells, 10 * 256);
});

test("ground.scan.Names: Fredkin's Fig. 1 (p. 490), nine words in seventeen registers", () => {
  const words = ["DAB", "BAD", "BADE", "BE", "BED", "BEAD", "CAB", "CAD", "A"];
  const t = table(words, 17);
  assert.deepEqual([t.len(), t.nodes()], [9, 17]);
  [...words].sort().forEach((w, i) => assert.equal(t.number(u8(w)), i));
  // "DE... and A..., for example, do not have paths in Fig. 1" (p. 491), and a path that ends at no word is none.
  for (const other of ["B", "BA", "BEA", "C", "CA", "D", "DA", "DE", "AB", "BEDS", "E"]) assert.equal(t.number(u8(other)), undefined, other);
  assert.equal(t.longestPrefix(u8("BEADS")), t.number(u8("BEAD")));
  assert.throws(() => table(words, 16), refused("OutsideDomain"));
});
