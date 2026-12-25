// The two Punkt folds, a collection and weighted rows written as ledger fields, from Node against the npm package:
// the bytes and digests Rust and Python give, read back to the same value, handed over at a cut and gone on with,
// and refused when they are not a value's. The digests are checked against node:crypto, not against the package.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground, measure } from "@fastwsp/fastwsp";

const { PunktContextFold, PunktFold, Splitter, punktContextFoldBytes, punktContextFoldDigest, punktContextFoldRead,
  punktFoldBytes, punktFoldDigest, punktFoldRead } = ground.lex;
const { Rows, rowsDigest, rowsRead, rowsRecord } = ground.graph;
const { Collection, collectionBytes, collectionDigest, collectionRead } = measure.rank;

const SPLITTER = "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n"
  + "list-markers\napostrophes '\njoiners . ,";
const MOST = 2n ** 64n - 1n;
const utf8 = new TextEncoder();
const text = (bytes) => new TextDecoder("utf-8", { fatal: true }).decode(bytes);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
// A record written here, apart from the package's writer.
const written = (pairs) => utf8.encode(pairs.map(([n, v]) => `${n} ${utf8.encode(v).length}\n${v}\n`).join(""));
const refusal = (operation, words) => (e) => {
  assert.ok(e instanceof Error);
  assert.equal(e.name, "OutsideDomain");
  assert.equal(e.operation, operation);
  assert.ok(String(e.reason).includes(words), `${e.reason} | ${words}`);
  return true;
};

const E1 = "record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\ntokens 1\n0\nperiods 1\n0\n";
const E2 = "record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\ntokens 1\n7\nperiods 1\n4\n"
  + "type 6\n2 0 dr\ntype 6\n0 1 it\ntype 7\n1 0 kay\ntype 7\n0 1 lee\ntype 7\n0 1 met\ntype 10\n1 0 rained\n";
const E4 = "record 10\ncollection\ndocuments 1\n3\nlength 1\n8\nterm 3\n0 1\nterm 3\n1 2\nterm 3\n2 2\nterm 3\n3 1\n";
const E5 = "record 10\ncollection\ndocuments 1\n0\nlength 1\n0\n";
const E7 = "record 4\nrows\nnodes 1\n3\nrow 7\n1 2 2 1\nrow 3\n0 5\nrow 0\n\n";
const E8 = "record 4\nrows\nnodes 1\n0\n";
const E9 = "record 4\nrows\nnodes 1\n1\nrow 22\n0 18446744073709551615\n";
const E10 = "record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\nabbreviations 3\ninc\ncollocation 6\n197/25\n"
  + "starter 2\n30\nordinals 3\nyes\ntokens 1\n0\nsure 1\n0\nnumber 5\n0 0 0\n";
const E11 = "record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\nabbreviations 0\n\ncollocation 6\n197/25\n"
  + "starter 2\n30\nordinals 2\nno\ntokens 1\n5\nsure 1\n1\nnumber 5\n1 0 0\ntype 7\n1 0 2 a\ntype 9\n2 1 3 the\n"
  + "pair 16\n1 ##number## the\n";
const DIGESTS = new Map([
  [E1, "c86650f7735dd3719c1e7f5db426ca48e60f3386aecaa60cd3ef7f2a4a11694d"],
  [E2, "9e522283971f8053bd2bd8c7932fb5cdff26c42db150bc35c60fb0fa9600e319"],
  [E4, "1dbc11a4c58b7ca3e538f582390d6be451bd0b1d1449d6679a393c68a6b73553"],
  [E5, "c77fa2969c5441642f5ad9f13d2843b3612f36dc6cdd5dba2e6feafcaaf66432"],
  [E7, "2fca9e7ae237a96cc2f226e58b08f9c13bfa27c16fde51fe72b9529a6e60e7ae"],
  [E8, "61c893edf4b0a09e1771fca480e3f523c38ab9aa6c19689f9f6ada743f12bc59"],
  [E9, "3d6a7e0f74333ac802b4df245b56e2eaf4c72efeda2a9f324801dd888f2ed742"],
  [E10, "63204f22ac165494badc6204bf42cc1d7cf14f264152f7b3ef53054b15e0aab7"],
  [E11, "8a356ebb7e4730fed264b5e92b6b12248842868c9484fffa45db8115031f7b65"],
]);

test("ground.lex: the two Punkt folds are written as Rust and Python write them, and read back", () => {
  for (const [data, digest] of DIGESTS) assert.equal(sha(utf8.encode(data)), digest);
  const splitter = Splitter.read(SPLITTER);
  const fold = new PunktFold(splitter);
  assert.ok(punktFoldBytes(fold) instanceof Uint8Array);
  assert.equal(text(punktFoldBytes(fold)), E1);
  assert.equal(punktFoldDigest(fold), DIGESTS.get(E1));
  fold.add("Dr. Lee met Dr. Kay. It rained.");
  assert.equal(text(punktFoldBytes(fold)), E2);
  assert.equal(punktFoldDigest(fold), DIGESTS.get(E2));
  assert.equal(punktFoldDigest(fold), sha(punktFoldBytes(fold)));
  // Hand-over: begun, written, read and gone on with.
  const begun = new PunktFold(splitter);
  begun.add("Dr. Lee met Dr. Kay.");
  const carried = punktFoldRead(punktFoldBytes(begun));
  assert.ok(carried instanceof PunktFold);
  carried.add("It rained.");
  assert.equal(punktFoldDigest(carried), DIGESTS.get(E2));
  assert.ok(carried.equals(fold));
  // Merge after hand-over.
  const rest = new PunktFold(splitter);
  rest.add("It rained.");
  const merged = punktFoldRead(punktFoldBytes(begun));
  merged.merge(punktFoldRead(punktFoldBytes(rest)));
  assert.equal(punktFoldDigest(merged), DIGESTS.get(E2));

  const context = new PunktContextFold(splitter, ["inc"]);
  assert.equal(text(punktContextFoldBytes(context)), E10);
  assert.equal(punktContextFoldDigest(context), DIGESTS.get(E10));
  const read = punktContextFoldRead(utf8.encode(E11));
  assert.ok(read instanceof PunktContextFold);
  assert.equal(text(punktContextFoldBytes(read)), E11);
  assert.equal(punktContextFoldDigest(read), DIGESTS.get(E11));
  assert.deepEqual([Number(read.tokens), Number(read.sure), read.distinct, read.pairs], [5, 1, 2, 1]);
  read.result().free();
  const texts = ["We wrote to Acme Inc. about the bill.", "The bill was paid on 3. May.", "A. Lee signed it. Twice!"];
  const whole = new PunktContextFold(splitter, ["inc"]);
  for (const t of texts) whole.add(t);
  for (let cut = 0; cut <= texts.length; cut += 1) {
    const first = new PunktContextFold(splitter, ["inc"]);
    const last = new PunktContextFold(splitter, ["inc"]);
    for (const t of texts.slice(0, cut)) first.add(t);
    const on = punktContextFoldRead(punktContextFoldBytes(first));
    for (const t of texts.slice(cut)) { on.add(t); last.add(t); }
    assert.equal(punktContextFoldDigest(on), punktContextFoldDigest(whole), `cut at ${cut}`);
    assert.ok(on.equals(whole));
    const both = punktContextFoldRead(punktContextFoldBytes(first));
    both.merge(punktContextFoldRead(punktContextFoldBytes(last)));
    assert.equal(punktContextFoldDigest(both), sha(punktContextFoldBytes(whole)), `cut at ${cut}`);
    for (const f of [first, last, on, both]) f.free();
  }

  // The ends of the whole numbers: the longest exact numbers and the largest counts.
  const most = 2n ** 127n - 1n;
  const far = new PunktFold(splitter, `1/${most}`, most);
  far.addCounts("a", MOST, 0);
  const farBytes = punktFoldBytes(far);
  assert.equal(text(farBytes), text(written([["record", "punkt-fold"], ["stop", "."], ["alternative", `1/${most}`],
    ["threshold", `${most}`], ["tokens", `${MOST}`], ["periods", `${MOST}`], ["type", `${MOST} 0 a`]])));
  assert.equal(farBytes.length, 236);
  assert.equal(punktFoldDigest(far), "fa1fed082be81ac86c27ac632d9e3328f9bbdd5dd340490b78ee7ecef4e3874f");
  const farRead = punktFoldRead(farBytes);
  assert.equal(BigInt(farRead.tokens), MOST);
  for (const more of [() => farRead.add("a."), () => farRead.addCounts("b", 1, 0), () => farRead.addTokens(1),
    () => farRead.merge(far)]) {
    assert.throws(more, (e) => e.name === "Overflow");
  }
  assert.equal(text(punktFoldBytes(farRead)), text(farBytes));
  // Where a ratio leaves i128, past the 2^63 tokens below which result says it never does: the
  // number token twice, once after each of two sure boundaries, among all the tokens there can be.
  // One token fewer, and every count the same, the ratio is decided.
  const tokenStage = (n) => punktContextFoldRead(written([["record", "punkt-context-fold"], ["stop", "."],
    ["terminators", "."], ["abbreviations", ""], ["collocation", "197/25"], ["starter", "30"], ["ordinals", "yes"],
    ["tokens", `${n}`], ["sure", "2"], ["number", "2 1 2"]]));
  const overflowing = tokenStage(MOST);
  assert.throws(() => overflowing.result(),
    (e) => e.name === "Overflow" && e.message === "Punkt's token stage would overflow");
  overflowing.free();
  for (const n of [2n ** 63n - 1n, 2n ** 63n, MOST - 1n]) {
    const decided = tokenStage(n);
    const found = decided.result();
    assert.equal(BigInt(found.tokens), n);
    found.free();
    decided.free();
  }

  // Refused, each naming what does not read.
  const types = "a Punkt fold read from bytes";
  const tokens = "a Punkt context fold read from bytes";
  const one = (pairs) => written([["record", "punkt-fold"], ["stop", "."], ["alternative", "99/100"],
    ["threshold", "3/10"], ...pairs]);
  assert.throws(() => punktFoldRead(utf8.encode("record")), refusal(types, "its bytes are not ledger fields"));
  assert.throws(() => punktFoldRead(Uint8Array.of(114, 32, 49, 10, 255, 10)), refusal(types, "its bytes are not ledger fields"));
  assert.throws(() => punktFoldRead(utf8.encode(E10)), refusal(types, "its first field is not `record punkt-fold`"));
  assert.throws(() => punktContextFoldRead(utf8.encode(E1)), refusal(tokens, "its first field is not `record punkt-context-fold`"));
  assert.throws(() => punktFoldRead(one([["tokens", "1"], ["periods", "1"], ["type", "1 1 a"]])),
    refusal(types, "`tokens` is 1; the types hold 2 tokens"));
  assert.throws(() => punktFoldRead(one([["tokens", "1"], ["periods", "0"], ["type", "1 0 a"]])),
    refusal(types, "`periods` is 0; the types hold 1 tokens with a full stop"));
  assert.throws(() => punktFoldRead(one([["tokens", "1"], ["periods", "1"], ["type", "1 0 Dr"]])),
    refusal(types, "the type `Dr` is not written as a fold holds a type"));
  // A type whose lower case ends in the full stop: a fold holds one, and its bytes are read back.
  const dotted = Splitter.read(SPLITTER.replace("terminators . ! ?", "terminators \u0307 . ! ?"));
  const dottedFold = new PunktFold(dotted);
  dottedFold.add("\u0130 met \u0130\u0307 here.");
  const dottedRead = punktFoldRead(punktFoldBytes(dottedFold));
  for (const f of [dottedFold, dottedRead]) f.add("It rained on \u0130\u0307");
  assert.ok(text(punktFoldBytes(dottedFold)).includes("type 7\n2 1 i\u0307\n"));
  assert.equal(punktFoldDigest(dottedRead), punktFoldDigest(dottedFold));
  for (const f of [dotted, dottedFold, dottedRead]) f.free();
  assert.throws(() => punktFoldRead(one([["tokens", "00"], ["periods", "0"]])),
    refusal(types, "it does not write back to the same bytes"));
  assert.throws(() => punktFoldRead(one([["tokens", "-1"], ["periods", "0"]])),
    refusal(types, "`tokens` is not a whole number"));
  assert.throws(() => punktFoldRead(one([["periods", "0"], ["tokens", "0"]])), refusal(types, "`tokens` belongs"));
  assert.throws(() => punktContextFoldRead(utf8.encode(E11.replace("pair 16\n1 ##", "pair 16\n2 ##"))),
    refusal(tokens, "the pairs that begin with `##number##` are counted 2 times"));
  assert.throws(() => punktContextFoldRead(utf8.encode(E11.replace("type 7\n1 0 2 a", "type 8\n1 0 16 a"))),
    refusal(tokens, "`type` is not counts a fold could hold"));
  assert.throws(() => punktContextFoldRead(utf8.encode(E11.replace("type 7\n1 0 2 a", "type 7\n1 0 8 a"))),
    refusal(tokens, "`type` is not counts a fold could hold"));
  assert.throws(() => punktContextFoldRead(utf8.encode(E11.replace("terminators 5\n! . ?", "terminators 5\n. ! ?"))),
    refusal(tokens, "not in code-point order"));
  // Every one-byte change of an example is refused, or reads to a fold that writes exactly the changed bytes.
  const example = utf8.encode(E11);
  for (let at = 0; at < example.length; at += 1) {
    for (const value of [0, 10, 32, 48, 49, 57, 97, 255]) {
      if (value === example[at]) continue;
      const changed = Uint8Array.from(example);
      changed[at] = value;
      let got;
      try { got = punktContextFoldRead(changed); } catch (e) { assert.equal(e.name, "OutsideDomain"); continue; }
      assert.deepEqual(punktContextFoldBytes(got), changed);
      got.free();
    }
  }
  for (const f of [fold, begun, carried, rest, merged, context, read, whole, far, farRead, splitter]) f.free();
});

test("measure.rank: a collection is written as Rust and Python write it, and read back", () => {
  const empty = new Collection();
  assert.ok(collectionBytes(empty) instanceof Uint8Array);
  assert.equal(text(collectionBytes(empty)), E5);
  assert.equal(collectionDigest(empty), DIGESTS.get(E5));
  const docs = [[0, 1, 1], [1, 2], [2, 2, 3]];
  const whole = new Collection();
  for (const d of docs) whole.add(d);
  assert.equal(text(collectionBytes(whole)), E4);
  assert.equal(collectionDigest(whole), DIGESTS.get(E4));
  assert.equal(collectionDigest(whole), sha(collectionBytes(whole)));
  for (let cut = 0; cut <= docs.length; cut += 1) {
    const first = new Collection();
    const last = new Collection();
    for (const d of docs.slice(0, cut)) first.add(d);
    const on = collectionRead(collectionBytes(first));
    assert.ok(on instanceof Collection);
    for (const d of docs.slice(cut)) { on.add(d); last.add(d); }
    assert.equal(collectionDigest(on), DIGESTS.get(E4), `cut at ${cut}`);
    const both = collectionRead(collectionBytes(first));
    both.merge(collectionRead(collectionBytes(last)));
    assert.equal(text(collectionBytes(both)), E4, `cut at ${cut}`);
    assert.equal(on.bm25([0], docs[0], "6/5", "3/4", 16), whole.bm25([0], docs[0], "6/5", "3/4", 16));
    for (const c of [first, last, on, both]) c.free();
  }
  const read = "a collection read from bytes";
  const of = (documents, length, ...terms) => written([["record", "collection"], ["documents", documents],
    ["length", length], ...terms.map((t) => ["term", t])]);
  assert.throws(() => collectionRead(utf8.encode("record")), refusal(read, "its bytes are not ledger fields"));
  assert.throws(() => collectionRead(utf8.encode(E1)), refusal(read, "its first field is not `record collection`"));
  assert.throws(() => collectionRead(of("3", "8", "0 4")), refusal(read, "the term 0 is in 4 of 3 documents"));
  assert.throws(() => collectionRead(of("3", "8", "1 2", "0 1")), refusal(read, "the term 0 is out of order or twice"));
  assert.throws(() => collectionRead(of("3", "1", "0 1", "1 1")),
    refusal(read, "`length` is 1; the terms' documents hold at least 2 terms"));
  assert.throws(() => collectionRead(of("0", "5")), refusal(read, "`length` is 5 where there is no document"));
  assert.throws(() => collectionRead(of("00", "0")), refusal(read, "it does not write back to the same bytes"));
  assert.throws(() => collectionRead(of("18446744073709551616", "0")), refusal(read, "`documents` is not a whole number"));
  assert.throws(() => collectionRead(utf8.encode(`${E4}x 1\ny\n`)), refusal(read, "where the end belongs"));
  // The largest counts fit a count; an index past what this platform holds is refused, never wrapped: the package
  // is built for 32 bits.
  const largest = of(`${MOST}`, `${MOST}`, `7 ${MOST}`);
  const far = collectionRead(largest);
  assert.equal(text(collectionBytes(far)), text(largest));
  assert.throws(() => far.add([7]), (e) => e.name === "Overflow");
  assert.throws(() => far.merge(whole), (e) => e.name === "Overflow");
  assert.equal(text(collectionBytes(far)), text(largest));
  assert.throws(() => collectionRead(of(`${MOST}`, `${MOST}`, `${MOST} ${MOST}`)),
    refusal(read, "`term` is not an index and a number of documents"));
  assert.throws(() => collectionRead(of("1", "1", "4294967296 1")),
    refusal(read, "`term` is not an index and a number of documents"));
  const edge = collectionRead(of("1", "1", "4294967295 1"));
  assert.equal(edge.containing(4294967295), 1);
  const example = utf8.encode(E4);
  for (let at = 0; at < example.length; at += 1) {
    for (const value of [0, 10, 32, 48, 49, 57, 97, 255]) {
      if (value === example[at]) continue;
      const changed = Uint8Array.from(example);
      changed[at] = value;
      let got;
      try { got = collectionRead(changed); } catch (e) { assert.equal(e.name, "OutsideDomain"); continue; }
      assert.deepEqual(collectionBytes(got), changed);
      got.free();
    }
  }
  for (const c of [empty, whole, far, edge]) c.free();
});

test("ground.graph: weighted rows are written as Rust and Python write them, and read back", () => {
  const rows = new Rows(3, [0, 0, 1], [1, 2, 0], [2, 1, 5]);
  assert.ok(rowsRecord(rows) instanceof Uint8Array);
  assert.equal(text(rowsRecord(rows)), E7);
  assert.equal(rowsDigest(rows), DIGESTS.get(E7));
  assert.equal(rowsDigest(rows), sha(rowsRecord(rows)));
  const back = rowsRead(rowsRecord(rows));
  assert.ok(back instanceof Rows);
  assert.ok(back.equals(rows));
  assert.deepEqual([back.nodes, back.edges, back.total(0), back.share(0, 1)], [3, 3, "3", "2/3"]);
  // The bytes the rows hold are still a number.
  assert.equal(typeof rows.bytes, "number");
  assert.equal(back.bytes, rows.bytes);
  const none = new Rows(0, [], [], []);
  assert.equal(text(rowsRecord(none)), E8);
  assert.equal(rowsDigest(none), DIGESTS.get(E8));
  const most = new Rows(1, [0], [0], [MOST]);
  assert.equal(text(rowsRecord(most)), E9);
  assert.equal(rowsDigest(most), DIGESTS.get(E9));
  const mostBack = rowsRead(utf8.encode(E9));
  assert.equal(mostBack.total(0), `${MOST}`);
  const weighted = Rows.fromWeights(3, [0, 0, 1], [1, 2, 0], [1, "1/2", 1]);
  assert.equal(text(rowsRecord(weighted)), "record 4\nrows\nnodes 1\n3\nrow 7\n1 2 2 1\nrow 3\n0 1\nrow 0\n\n");
  assert.equal(rowsDigest(weighted), "b5f8d9f39fe6f5577c9d4e8e34f91c37fbc2e95a7b41c23715704d33e8fc92af");
  assert.ok(rowsRead(rowsRecord(weighted)).equals(weighted));

  const read = "rows read from bytes";
  const of = (nodes, ...list) => written([["record", "rows"], ["nodes", nodes], ...list.map((r) => ["row", r])]);
  assert.throws(() => rowsRead(utf8.encode("record")), refusal(read, "its bytes are not ledger fields"));
  assert.throws(() => rowsRead(utf8.encode(E5)), refusal(read, "its first field is not `record rows`"));
  // 34 bytes that name four thousand million nodes: refused before anything of that size is asked for.
  const forged = utf8.encode("record 4\nrows\nnodes 10\n4294967295\n");
  assert.equal(forged.length, 34);
  assert.throws(() => rowsRead(forged), refusal(read, "`nodes` is 4294967295; the record holds 0 `row` fields"));
  assert.throws(() => rowsRead(of("4294967296")), refusal(read, "past u32::MAX"));
  assert.throws(() => rowsRead(of("2", "")), refusal(read, "the record holds 1 `row` fields"));
  assert.throws(() => rowsRead(of("1", "1 1")), refusal(read, "not below the 1 nodes"));
  assert.throws(() => rowsRead(of("1", "0 0")), refusal(read, "a weight of 0"));
  assert.throws(() => rowsRead(of("2", "1 1 0 1", "")), refusal(read, "out of order or twice"));
  assert.throws(() => rowsRead(of("1", "0 1 1")), refusal(read, "is not targets and weights"));
  assert.throws(() => rowsRead(of("01", "")), refusal(read, "it does not write back to the same bytes"));
  assert.throws(() => rowsRead(utf8.encode(`${E7}x 1\ny\n`)), refusal(read, "where the end belongs"));
  const example = utf8.encode(E7);
  for (let at = 0; at < example.length; at += 1) {
    for (let value = 0; value < 256; value += 1) {
      if (value === example[at]) continue;
      const changed = Uint8Array.from(example);
      changed[at] = value;
      let got;
      try { got = rowsRead(changed); } catch (e) { assert.equal(e.name, "OutsideDomain"); continue; }
      assert.deepEqual(rowsRecord(got), changed);
      got.free();
    }
  }
  for (const r of [rows, back, none, most, mostBack, weighted]) r.free();
});

test("measure.rank.Collection: a count past 2^53 - 1 is a BigInt, exact, as Rust and Python hold it", () => {
  // Before 0.9.6 the counts were cast to a double: 9007199254740993 was told as 9007199254740992.
  const far = collectionRead(written([["record", "collection"], ["documents", "9007199254740993"],
    ["length", "9007199254740993"]]));
  assert.equal(far.documents, 9007199254740993n);
  assert.equal(far.length, 9007199254740993n);
  assert.equal(far.terms, 0);
  const near = collectionRead(written([["record", "collection"], ["documents", "9007199254740991"],
    ["length", "9007199254740991"]]));
  assert.equal(near.documents, 9007199254740991);
  assert.equal(typeof new Collection().documents, "number");
});
