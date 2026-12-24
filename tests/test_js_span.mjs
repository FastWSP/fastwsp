// ground.span from Node, against the packed npm package (SPAN-UNITS, SPAN-COVER, SPAN-NEST): an offset converted
// among bytes, scalar values and UTF-16 units, labelled spans as the one partition into maximal runs, and spans as
// a forest or a crossing pair. The worked values and their digests are those of the crate's tests and of Python's.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { Cover, Forest, Nesting, Span, UnitIndex, checkCover, checkIndex, checkNesting, cover, nest } = ground.span;
const E1 = "aé€😀z"; // characters of 1, 2, 3, 4 and 1 bytes
const UNITS = ["byte", "scalar", "utf16"];
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const spans = (...triples) => triples.map(([start, end, label]) => new Span(start, end, label));
/** @type {(c: InstanceType<typeof Cover>) => import("@fastwsp/fastwsp").ground.span.Run[]} */
const runs = (c) => c.runs().map((r) => ({ start: r.start, end: r.end, labels: [...r.labels] }));
const outside = (reason) => ({ name: "OutsideDomain", ...(reason === undefined ? {} : { reason }) });
const le = (...numbers) => Buffer.concat(numbers.map((v) => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(v)); return b; }));
const head = (line, ...numbers) => new Uint8Array(Buffer.concat([Buffer.from(line), le(...numbers)]));

test("ground.span.UnitIndex: the worked text converts at every width, at every stride", () => {
  for (const stride of [1, 4, 5, 64]) {
    const ix = new UnitIndex(E1, stride);
    assert.deepEqual(UNITS.map((u) => ix.length(u)), [11, 5, 6]);
    assert.deepEqual([ix.length("utf16"), ix.stride, ix.marks], [E1.length, stride, Math.floor(11 / stride)]);
    assert.equal(ix.convert(E1, 10, "byte", "utf16"), 5);
    assert.equal(ix.convert(E1, 10, "byte", "scalar"), 4);
    assert.equal(ix.convert(E1, 3, "utf16", "byte"), 6);
    assert.equal(ix.convert(E1, 5, "utf16", "scalar"), 4);
    assert.equal(ix.convert(E1, 4, "scalar", "byte"), 10);
    assert.equal(ix.convert(E1, 11, "byte", "utf16"), 6);
    assert.equal(ix.convert(E1, 3, "byte", "byte"), 3);
    assert.deepEqual(ix.neighbours(E1, 8, "byte"), [6, 10]);
    assert.deepEqual(ix.neighbours(E1, 6, "byte"), [6, 6]);
    assert.deepEqual(ix.neighbours(E1, 4, "utf16"), [3, 5]);
    for (const [offset, source, target, reason] of [
      [2, "byte", "byte", "byte offset 2 is inside a character; the boundaries beside it are 1 and 3"],
      [2, "byte", "utf16", "byte offset 2 is inside a character; the boundaries beside it are 1 and 3"],
      [8, "byte", "scalar", "byte offset 8 is inside a character; the boundaries beside it are 6 and 10"],
      [4, "utf16", "byte", "utf16 offset 4 is inside a character; the boundaries beside it are 3 and 5"],
      [7, "utf16", "byte", "utf16 offset 7 is past the end, 6"],
      [6, "scalar", "byte", "scalar offset 6 is past the end, 5"],
    ]) {
      assert.throws(() => ix.convert(E1, offset, source, target), { name: "OutsideDomain", operation: "a unit index", reason });
    }
    assert.throws(() => ix.neighbours(E1, 7, "utf16"), outside("utf16 offset 7 is past the end, 6"));
  }
});

test("ground.span.UnitIndex: the bytes and digests are Rust's and Python's, and checkIndex confirms them", () => {
  for (const [stride, size, digest] of [
    [64, 53, "3662ebaee121a870f20d73c16f335fcb0dec954b2b1703e85e4d9f1e2c134739"],
    [4, 101, "8e9cc17552bb2f1eb83ef6522a9a9bda54c1492143b64afb75eb104e54396f08"],
    [5, 101, "28d84874d6a9152fbaf1bdd3d165c376b95f5c85c67816f4253856243209d223"],
    [1, 317, "73b080aba175d5671bda080c2a064913991be49133823553ef82e30b820a5414"],
  ]) {
    const ix = new UnitIndex(E1, stride);
    const bytes = ix.bytes();
    assert.ok(bytes instanceof Uint8Array);
    assert.deepEqual([bytes.length, ix.digest(), sha256(bytes)], [size, digest, digest]);
    assert.deepEqual(UnitIndex.read(bytes).bytes(), bytes);
    assert.equal(checkIndex(E1, ix), true);
    assert.equal(checkIndex(E1, UnitIndex.read(bytes)), true);
  }
  const empty = new UnitIndex("", 1);
  assert.deepEqual(UNITS.map((u) => empty.length(u)), [0, 0, 0]);
  for (const source of UNITS) for (const target of UNITS) {
    assert.equal(empty.convert("", 0, source, target), 0);
    assert.throws(() => empty.convert("", 1, source, target), outside());
  }
  assert.deepEqual(empty.bytes(), head("span-units 1\n", 1, 0, 0, 0, 0));
  assert.equal(empty.digest(), "4605a31ea9b36a9cd615536c69221832064e4b43470600ba61c7e4926fb50291");
  assert.equal(checkIndex("", empty), true);
  assert.equal(checkIndex("a", empty), false);
  assert.equal(checkIndex("😀€éaz", new UnitIndex(E1, 4)), false);
});

test("ground.span.UnitIndex: the examples of RFC 3629 and RFC 2781 count as they print", () => {
  for (const [text, lengths] of [
    ["\u0041\u2262\u0391\u002e", [7, 4, 4]], ["\ud55c\uad6d\uc5b4", [9, 3, 3]], ["\u65e5\u672c\u8a9e", [9, 3, 3]],
    ["\ufeff\u{233b4}", [7, 2, 3]], ["\u{12345}=Ra", [7, 4, 5]],
  ]) {
    const ix = new UnitIndex(text, 2);
    assert.deepEqual(UNITS.map((u) => ix.length(u)), lengths);
    assert.deepEqual([new TextEncoder().encode(text).length, [...text].length, text.length], lengths);
    assert.equal(checkIndex(text, ix), true);
  }
});

test("ground.span.UnitIndex: every small text converts as the platform's encoders count, and back", () => {
  let texts = [""];
  for (let size = 0, last = [""]; size < 3; size++) {
    last = last.flatMap((t) => ["a", "é", "€", "😀"].map((c) => t + c));
    texts = texts.concat(last);
  }
  const bytesOf = (t) => new TextEncoder().encode(t).length;
  for (const text of texts) {
    const chars = [...text];
    const bounds = chars.map((_, i) => chars.slice(0, i).join("")).concat([text])
      .map((prefix) => [bytesOf(prefix), [...prefix].length, prefix.length]);
    for (const stride of [1, 3, 64]) {
      const ix = new UnitIndex(text, stride);
      assert.deepEqual(UNITS.map((u) => ix.length(u)), bounds[bounds.length - 1]);
      assert.equal(checkIndex(text, ix), true);
      UNITS.forEach((source, f) => {
        for (let offset = 0; offset <= bounds[bounds.length - 1][f] + 1; offset++) {
          const at = bounds.find((b) => b[f] === offset);
          UNITS.forEach((target, t) => {
            if (at === undefined) assert.throws(() => ix.convert(text, offset, source, target), outside());
            else {
              assert.equal(ix.convert(text, offset, source, target), at[t]);
              assert.equal(ix.convert(text, at[t], target, source), offset);
            }
          });
          if (at !== undefined) assert.deepEqual(ix.neighbours(text, offset, source), [offset, offset]);
        }
      });
    }
  }
});

test("ground.span.UnitIndex: what is refused, and as what; a lone surrogate reaches the index as U+FFFD", () => {
  const ix = new UnitIndex(E1, 4);
  assert.throws(() => new UnitIndex("abc", 0), { name: "OutsideDomain", operation: "a unit index", reason: "a stride of 0" });
  assert.throws(() => new UnitIndex("a".repeat(2 ** 20 + 1), 1), outside());
  assert.equal(new UnitIndex("a".repeat(2 ** 20), 1).marks, 2 ** 20);
  assert.throws(() => ix.length("chars"), { name: "OutsideDomain", operation: "a unit of offsets" });
  assert.throws(() => ix.convert(E1, 0, "Byte", "utf16"), outside());
  assert.throws(() => ix.convert("abc", 1, "byte", "byte"), outside("the text has 3 bytes and the index was built from 11"));
  assert.throws(() => ix.convert("😀€éaz", 7, "byte", "scalar"), outside("the index was not built from this text"));
  // A number that is not a whole number a usize holds: below 0 and not whole are OutsideDomain, past 32 bits Overflow.
  for (const [value, name] of [[-1, "OutsideDomain"], [-(2n ** 127n), "OutsideDomain"], [1.5, "OutsideDomain"],
    ["1", "OutsideDomain"], [undefined, "OutsideDomain"], [2 ** 32, "Overflow"], [2n ** 64n, "Overflow"],
    [2n ** 127n - 1n, "Overflow"]]) {
    for (const call of [() => new UnitIndex(E1, value), () => ix.convert(E1, value, "byte", "byte"),
      () => ix.neighbours(E1, value, "byte"), () => new Span(value, 2 ** 32 - 1, 0), () => new Span(0, value, 0),
      () => new Span(0, 1, value), () => cover(value, []), () => nest([]).forest.chain(value)]) {
      assert.throws(call, { name }, String(value));
    }
  }
  assert.equal(new UnitIndex(E1, 2 ** 32 - 1).marks, 0);
  assert.equal(new UnitIndex(E1, 4n).marks, 2);
  // A lone surrogate is one UTF-16 unit of the string and is replaced by U+FFFD: three bytes, one scalar value, one unit.
  const lone = "a\ud800b";
  const replaced = new UnitIndex(lone, 64);
  assert.deepEqual(UNITS.map((u) => replaced.length(u)), [5, 3, 3]);
  assert.equal(replaced.length("utf16"), lone.length);
  assert.equal(replaced.convert(lone, 2, "utf16", "byte"), 4);
  assert.deepEqual(replaced.bytes(), new UnitIndex("a\ufffdb", 64).bytes());
  // Bytes that are not the canonical form, and a number past what a 32-bit offset holds.
  const good = ix.bytes();
  assert.throws(() => UnitIndex.read(good.slice(0, 100)), { name: "OutsideDomain", operation: "a unit index read from bytes" });
  assert.throws(() => UnitIndex.read(new Uint8Array(0)), outside());
  assert.throws(() => UnitIndex.read(head("span-units 1\n", 2 ** 40, 0, 0, 0, 0)), { name: "Overflow", operation: "a unit index read from bytes" });
  assert.throws(() => Cover.read(head("span-cover 1\n", 2 ** 40, 0)), { name: "Overflow", operation: "a cover read from bytes" });
  assert.throws(() => Nesting.read(head("span-crossing 1\n", 0, 2 ** 40)), { name: "Overflow", operation: "a nesting read from bytes" });
  const forged = Uint8Array.from([...good.slice(0, 53), ...good.slice(77, 101), ...good.slice(77)]);
  assert.equal(checkIndex(E1, UnitIndex.read(forged)), false);
});

test("ground.span: a whole number from 2^53 given as a number is not exact, and is refused as outside the domain", () => {
  // The reader of counts refuses a number past 2^53 - 1 as OutsideDomain, since it is not exact; the same number as
  // a BigInt is Overflow, as every whole number from 2^32 below 2^53 is.
  for (const value of [2 ** 53, 2 ** 64, 1e300]) {
    assert.throws(() => new Span(value, value, 0), { name: "OutsideDomain" }, String(value));
  }
  for (const value of [2 ** 32, 2 ** 53 - 1, 2n ** 64n]) {
    assert.throws(() => new Span(value, value, 0), { name: "Overflow" }, String(value));
  }
});

test("ground.span.UnitIndex: a text of the same bytes is the caller's to vouch for, with checkIndex", () => {
  const ix = new UnitIndex("aé", 1);
  assert.equal(checkIndex("éa", ix), false);
  assert.equal(ix.convert("éa", 1, "scalar", "byte"), 1);
  assert.equal(new UnitIndex("éa", 1).convert("éa", 1, "scalar", "byte"), 2);
  assert.throws(() => new UnitIndex("aé€😀z", 4).convert("😀€éaz", 7, "byte", "scalar"), { name: "OutsideDomain" });
});

test("ground.span.cover: the worked cover, its bytes and digest, and what does not change it", () => {
  const given = spans([2, 6, 7], [4, 9, 3], [6, 9, 7], [10, 10, 5]);
  assert.deepEqual([given[0].start, given[0].end, given[0].label], [2, 6, 7]);
  const c = cover(12, given);
  assert.ok(c instanceof Cover);
  assert.deepEqual(runs(c), [{ start: 0, end: 2, labels: [] }, { start: 2, end: 4, labels: [7] },
    { start: 4, end: 9, labels: [3, 7] }, { start: 9, end: 12, labels: [] }]);
  assert.deepEqual([c.length, c.count], [12, 4]);
  assert.deepEqual(c.run(2), { start: 4, end: 9, labels: [3, 7] });
  assert.ok(Object.isFrozen(c.run(2)) && Object.isFrozen(c.run(2).labels) && Object.isFrozen(c.runs()));
  assert.equal(c.run(4), undefined);
  const bytes = c.bytes();
  assert.deepEqual([bytes.length, c.digest(), sha256(bytes)], [137,
    "85f6030cad5367c2b86034f31a3f6dd1547c72461dd901840b85c55f9ba2bc8b",
    "85f6030cad5367c2b86034f31a3f6dd1547c72461dd901840b85c55f9ba2bc8b"]);
  assert.deepEqual(Cover.read(bytes).bytes(), bytes);
  assert.equal(checkCover(12, given, c), true);
  assert.deepEqual(cover(12, [...given].reverse().concat(given.slice(0, 2))).bytes(), bytes);
  assert.deepEqual(cover(12, given.slice(0, 3)).bytes(), bytes);
  // A record with the three fields is read as a span is.
  assert.deepEqual(cover(12, [{ start: 2, end: 9, label: 7 }, { start: 4, end: 9, label: 3 }]).bytes(), bytes);
  // The spans are read, not consumed: they serve the next call.
  assert.equal(checkCover(12, given, cover(12, given)), true);
});

test("ground.span.cover: the extremes, the refusals and a forged cover", () => {
  const none = cover(0, []);
  assert.deepEqual([none.count, none.length, none.runs(), none.run(0)], [0, 0, [], undefined]);
  assert.deepEqual(none.bytes(), head("span-cover 1\n", 0, 0));
  assert.equal(none.digest(), "9a952ae2faabeb56cd084f0bdb875064fd8a95c90d85517b3710fb6f9885c678");
  assert.equal(cover(5, []).digest(), "286ad727f22de05124de548ebd3492371d5c8dde4f9cc977c100e52f87f658c4");
  assert.deepEqual(runs(cover(5, [])), [{ start: 0, end: 5, labels: [] }]);
  const top = 2 ** 32 - 1; // the largest offset and the largest label a 32-bit platform holds
  const whole = spans([0, top, top]);
  assert.deepEqual(runs(cover(top, whole)), [{ start: 0, end: top, labels: [top] }]);
  assert.equal(checkCover(top, whole, cover(top, whole)), true);
  assert.deepEqual(runs(cover(4, spans([0, 2, 1], [2, 4, 1]))), [{ start: 0, end: 4, labels: [1] }]);
  assert.deepEqual(runs(cover(4, spans([0, 2, 1], [2, 4, 2]))),
    [{ start: 0, end: 2, labels: [1] }, { start: 2, end: 4, labels: [2] }]);
  assert.throws(() => new Span(5, 4, 0), { name: "OutsideDomain", operation: "a span", reason: "the start 5 is past the end 4" });
  assert.throws(() => cover(3, spans([0, 4, 0])),
    { name: "OutsideDomain", operation: "a cover of spans", reason: "interval 0 ends at 4, past the length 3" });
  assert.throws(() => cover(3, spans([0, 3, 0], [4, 4, 0])), outside());
  assert.throws(() => cover(3, [7]), { name: "OutsideDomain", operation: "spans" });
  assert.throws(() => cover(3, "spans"), { name: "OutsideDomain", operation: "spans" });
  assert.throws(() => cover(3, [{ start: 0, end: 1 }]), outside());
  // n spans [i, 2n - i) labelled i give 2n - 1 runs and n² labels: 2,048 is the most that is held.
  const stairs = (n) => Array.from({ length: n }, (_, i) => new Span(i, 2 * n - i, i));
  const held = cover(4096, stairs(2048));
  assert.deepEqual([held.count, held.runs().reduce((t, r) => t + r.labels.length, 0)], [4095, 2 ** 22]);
  assert.throws(() => cover(4098, stairs(2049)), outside("more than MAX_CELLS, 4194304, labels over the runs"));
  const given = spans([2, 6, 7], [4, 9, 3]);
  const good = cover(12, given);
  assert.equal(checkCover(12, given.slice(0, 1), good), false);
  assert.equal(checkCover(13, given, good), false);
  assert.equal(checkCover(12, given, cover(12, spans([2, 6, 7], [4, 8, 3]))), false);
  const bytes = good.bytes();
  assert.throws(() => Cover.read(bytes.slice(0, bytes.length - 1)), { name: "OutsideDomain", operation: "a cover read from bytes" });
  assert.throws(() => Cover.read(new TextEncoder().encode("span-cover 2\n")), outside());
  const moved = Uint8Array.from(bytes);
  moved[37] = 3;
  moved[53] = 3;
  assert.deepEqual(runs(Cover.read(moved)).slice(0, 2), [{ start: 0, end: 3, labels: [] }, { start: 3, end: 4, labels: [7] }]);
  assert.equal(checkCover(12, given, Cover.read(moved)), false);
});

test("ground.span.nest: the worked forest has a tie and answers each position", () => {
  const given = spans([0, 10, 1], [2, 5, 2], [2, 5, 3], [6, 9, 2], [7, 8, 4], [12, 14, 1]);
  const nesting = nest(given);
  assert.ok(nesting instanceof Nesting);
  assert.deepEqual([nesting.kind, nesting.crossing], ["laminar", undefined]);
  const forest = nesting.forest;
  assert.ok(forest instanceof Forest);
  assert.equal(forest.length, 6);
  const six = [0, 1, 2, 3, 4, 5];
  assert.deepEqual(six.map((i) => forest.parent(i)), [undefined, 0, 1, 0, 3, undefined]);
  assert.deepEqual(six.map((i) => forest.depth(i)), [0, 1, 2, 1, 2, 0]);
  assert.deepEqual(six.map((i) => { const s = forest.span(i); return [s.start, s.end, s.label]; }),
    given.map((s) => [s.start, s.end, s.label]));
  assert.deepEqual([forest.parent(6), forest.depth(6), forest.span(6)], [undefined, undefined, undefined]);
  for (const [position, chain] of [[0, [0]], [2, [0, 1, 2]], [4, [0, 1, 2]], [5, [0]], [7, [0, 3, 4]], [9, [0]],
    [10, []], [11, []], [14, []], [2 ** 32 - 1, []], [13, [5]]]) {
    assert.deepEqual(forest.chain(position), chain);
    assert.equal(forest.innermost(position), chain[chain.length - 1]);
  }
  const bytes = nesting.bytes();
  assert.deepEqual([bytes.length, nesting.digest(), sha256(bytes)], [190,
    "8e049ae2f337908355aa3e2f89f62e70bc0bdde2275b5fda6b2b7e2817b22114",
    "8e049ae2f337908355aa3e2f89f62e70bc0bdde2275b5fda6b2b7e2817b22114"]);
  assert.deepEqual(Nesting.read(bytes).bytes(), bytes);
  assert.deepEqual(Nesting.read(bytes).forest.chain(7), [0, 3, 4]);
  assert.equal(checkNesting(given, nesting), true);
  assert.equal(checkNesting(given.slice(0, 5), nesting), false);
});

test("ground.span.nest: crossing, abutting, shared ends, nothing, the refusals and a forged nesting", () => {
  const crossed = nest(spans([0, 5, 0], [3, 8, 0]));
  assert.deepEqual([crossed.kind, crossed.crossing, crossed.forest], ["crossing", [0, 1], undefined]);
  assert.deepEqual(crossed.bytes(), head("span-crossing 1\n", 0, 1));
  assert.equal(crossed.digest(), "2cdf5eb3a7b1835a301f89364d004ebb3fafb1d30282965566495d230cbef813");
  assert.deepEqual(nest(spans([3, 8, 0], [0, 5, 0])).crossing, [1, 0]);
  const parents = (given) => { const f = nest(given).forest; return given.map((_, i) => f.parent(i)); };
  assert.deepEqual(parents(spans([0, 5, 0], [5, 8, 0])), [undefined, undefined]);
  assert.deepEqual(parents(spans([0, 5, 0], [0, 8, 0])), [1, undefined]);
  const three = spans([0, 4, 0], [2, 6, 0], [5, 9, 0], [1, 3, 0]);
  assert.deepEqual(nest(three).crossing, [3, 1]);
  assert.equal(nest(three).digest(), "4a059a837faadc681d4bf05df735647615680a471a756e5b521cb1cea878b3e5");
  assert.equal(checkNesting(three, nest(three)), true);
  const nothing = nest([]);
  assert.deepEqual([nothing.kind, nothing.forest.length, nothing.forest.chain(0)], ["laminar", 0, []]);
  assert.deepEqual(nothing.bytes(), head("span-forest 1\n", 0));
  assert.equal(nothing.digest(), "ca9a46ec5370f75ceef6508010ac9835bce2e4a47be958e1560ef2dbcd6ad688");
  assert.equal(checkNesting([], nothing), true);
  const top = 2 ** 32 - 1;
  const far = nest(spans([0, top, top], [top - 1, top, 0])).forest;
  assert.deepEqual([far.chain(top - 1), far.innermost(top)], [[0, 1], undefined]);
  assert.throws(() => nest(spans([0, 4, 0], [3, 3, 0])), { name: "OutsideDomain", operation: "a nesting of spans",
    reason: "interval 1 is empty: it contains no position and has no place in a nesting" });
  assert.throws(() => nest([[0, 1, 0]]), outside());
  const crossing = (first, second) => Nesting.read(head("span-crossing 1\n", first, second));
  const pair = spans([0, 5, 0], [3, 8, 0]);
  assert.equal(checkNesting(pair, crossing(0, 1)), true);
  assert.equal(checkNesting(pair, crossing(1, 0)), false);
  assert.equal(checkNesting(pair, crossing(0, 0)), false);
  assert.equal(checkNesting(pair, crossing(0, 2)), false);
  assert.equal(checkNesting(spans([0, 5, 0], [5, 8, 0]), crossing(0, 1)), false);
  assert.equal(checkNesting(pair, nest(spans([0, 5, 0], [5, 8, 0]))), false);
  // The grandparent in place of the parent reads as a forest, and the checker refuses it.
  const given = spans([0, 10, 1], [2, 5, 2], [2, 5, 3]);
  const bytes = nest(given).bytes();
  const forged = Uint8Array.from(bytes);
  forged[22 + 28 * 2 + 20] = 0;
  assert.equal(Nesting.read(forged).forest.parent(2), 0);
  assert.equal(checkNesting(given, Nesting.read(forged)), false);
  forged[22 + 28 * 2 + 20] = 2;
  assert.throws(() => Nesting.read(forged), { name: "OutsideDomain", operation: "a nesting read from bytes",
    reason: "an interval is its own ancestor" });
});
