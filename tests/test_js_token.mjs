// ground.token from Node, against the packed npm package (TOKEN-SPAN, TOKEN-NAMES): words and sentences as offsets
// that tile the text, and an identifier cut into words by a delivered rule table. The worked values and their
// digests are those of the crate's tests and of Python's. The labels are the crate's constants: a gap is 0, a word
// 1 and a number 2; the first word of a name is 1 and a word begun by cut rule k is 2 + k.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { ground } from "@fastwsp/fastwsp";

const { NameRules, Tokens, checkName, checkSentences, checkWords, name, nameWords, sentences, words } = ground.token;
const { Span, UnitIndex } = ground.span;
const S = ground.lex.Splitter.read("splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations dr\n"
  + "initials yes\nlist-markers -\napostrophes ' ’\njoiners . ,");
const N_TEXT = "names\nseparators _ - .\ncuts l|U U|Ul a|9 9|a";
const N = NameRules.read(N_TEXT);
const EMPTY = "dc955754c488912be4d3cb5a6ff0994022fb62facfc3b8d561279a06b270d42a";
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const hex = (bytes) => Buffer.from(bytes).toString("hex");
const shown = (tokens) => tokens.pieces().map((p) => `${p.start}..${p.end}:${p.label}`).join(" ");
const made = (unit, length, ...triples) => new Tokens(unit, length, triples.map(([a, b, c]) => new Span(a, b, c)));
// The text of each span, the offsets being bytes of UTF-8.
const cut = (text, spans) => spans.map((p) => Buffer.from(text).subarray(p.start, p.end).toString());
const outside = (operation, said) => (e) => e.name === "OutsideDomain" && e.operation === operation
  && (said === undefined || e.reason.includes(said));

test("ground.token.words: the worked words are the ones the splitter gives, byte for byte", () => {
  const text = "It's 2.5 m.";
  const w = words(S, text);
  assert.ok(w instanceof Tokens);
  assert.equal(shown(w), "0..4:1 4..5:0 5..8:2 8..9:0 9..10:1 10..11:0");
  assert.deepEqual([w.unit, w.length, w.count], ["byte", 11, 6]);
  assert.equal(hex(w.bytes()), "746f6b656e2d7370616e7320310a" + "00" + "0b00000000000000" + "0600000000000000"
    + "040000000000000001000000" + "050000000000000000000000" + "080000000000000002000000"
    + "090000000000000000000000" + "0a0000000000000001000000" + "0b0000000000000000000000");
  assert.equal(w.digest(), "3005040053a748a721dd88cd517e1bdb20eccd274501aeec2ea3ae4b2f22d659");
  assert.equal(w.digest(), sha256(w.bytes()));
  assert.deepEqual(cut(text, w.tokens()), ["It's", "2.5", "m"]);
  assert.deepEqual(S.words(text), ["it's", "2.5", "m"]);
  assert.equal(Tokens.read(w.bytes()).digest(), w.digest());
  assert.ok(checkWords(S, text, w));
  // A piece is found by its index and by any offset inside it; past the end there is none.
  assert.deepEqual([w.piece(2).start, w.piece(2).end, w.piece(2).label], [5, 8, 2]);
  assert.deepEqual([w.at(0), w.at(5), w.at(7), w.at(10), w.at(11), w.piece(6)], [0, 2, 2, 5, undefined, undefined]);
  assert.ok(Object.isFrozen(w.pieces()) && w.pieces()[0] instanceof Span);
  for (const [text, pieces, digest] of [
    ["  ", "0..2:0", "c2f5b75ac0cbd5b82d125c16bab8c6ccecf328ccb5cbc900eb345fe836585e5a"],
    ["a", "0..1:1", "ce2418af33b1ceb9373afc35d85089ceecde28ac70f8b195c259bbf5edb99532"],
    ["3.", "0..1:2 1..2:0", "507eba07ab36feddbc5bce3ac01299555e3694d170589dfa93c20cd2eb71ca5f"],
    ["'a''b 1..2", "0..1:0 1..2:1 2..4:0 4..5:1 5..6:0 6..7:2 7..9:0 9..10:2",
      "b5ca64cd71ebcfa25e7eafeb207b0f1433db8fbe01d47926e38760d54db0151a"],
    ["café n’est 1,000.5x", "0..5:1 5..6:0 6..13:1 13..14:0 14..21:2 21..22:1",
      "02119816329ce17d5237275594fb14a3176d0155eee268de52b9ec9d0ed4ad76"],
  ]) {
    const found = words(S, text);
    assert.deepEqual([shown(found), found.digest()], [pieces, digest], text);
    assert.equal(found.bytes().length, 31 + 12 * found.count);
    assert.ok(checkWords(S, text, found), text);
  }
});

test("ground.token: the empty text has no piece, under words, sentences and name", () => {
  for (const tokens of [words(S, ""), sentences(S, ""), name(N, "")]) {
    assert.deepEqual([tokens.count, tokens.length, tokens.pieces().length, tokens.tokens().length], [0, 0, 0, 0]);
    assert.deepEqual([tokens.piece(0), tokens.at(0)], [undefined, undefined]);
    assert.equal(hex(tokens.bytes()), hex(Buffer.from("token-spans 1\n")) + "00".repeat(17));
    assert.equal(tokens.digest(), EMPTY);
  }
  assert.ok(checkWords(S, "", words(S, "")) && checkSentences(S, "", sentences(S, "")) && checkName(N, "", name(N, "")));
  assert.deepEqual(nameWords("", name(N, "")), []);
});

test("ground.token.sentences: the worked sentences, their paragraphs as labels, and the join with words", () => {
  const text = "Dr. Lee came. It rained!\nDid it?\n\n- one item. Two.\n";
  const s = sentences(S, text);
  assert.equal(shown(s), "0..13:1 13..14:0 14..24:1 24..25:0 25..32:1 32..34:0 34..45:2 45..46:0 46..50:2 50..51:0");
  assert.deepEqual([s.bytes().length, s.digest()], [151, "1e25578b323bbf8c8a4e8a1d644aea41debfbb3a33c4b29f478ac6880000c4f0"]);
  assert.deepEqual(cut(text, s.tokens()), ["Dr. Lee came.", "It rained!", "Did it?", "- one item.", "Two."]);
  assert.ok(checkSentences(S, text, s));
  const blank = sentences(S, " \n ");
  assert.deepEqual([shown(blank), blank.digest()], ["0..3:0", "c339d99ee5f2d08623a6fd29bc0c55cd0aa28d3221bc34407d0b3a530c668214"]);
  const one = sentences(S, "a  b \t\r\n  c. D");
  assert.deepEqual([shown(one), one.digest()], ["0..14:1", "8728d80b1fae8276da355ecdfd64f461bd63399422c4557bfc72e29559c753a3"]);
  assert.ok(checkSentences(S, "a  b \t\r\n  c. D", one));
  // Every word lies in one sentence, found by its offsets.
  const w = words(S, text);
  const holders = w.tokens().map((p) => [s.at(p.start), s.at(p.end - 1)]);
  assert.ok(holders.every(([first, last]) => first === last && s.piece(first).label !== 0));
  assert.deepEqual(holders.map(([first]) => first), [0, 0, 0, 2, 2, 4, 4, 6, 6, 8]);
});

test("ground.token.Tokens.convert: the same pieces in scalar values and in UTF-16 units", () => {
  let text = "café n’est 1,000.5x";
  let w = words(S, text);
  let index = new UnitIndex(text, 4);
  for (const unit of ["scalar", "utf16"]) {
    const there = w.convert(text, index, unit);
    assert.deepEqual([there.unit, there.length], [unit, 19]);
    assert.equal(shown(there), "0..4:1 4..5:0 5..10:1 10..11:0 11..18:2 18..19:1");
    assert.equal(there.convert(text, index, "byte").digest(), w.digest());
    assert.equal(Tokens.read(there.bytes()).digest(), there.digest());
  }
  // In UTF-16 units a piece is a slice of the string.
  text = "a😀b 1";
  w = words(S, text);
  index = new UnitIndex(text, 1);
  assert.deepEqual([w.length, shown(w)], [8, "0..1:1 1..5:0 5..6:1 6..7:0 7..8:2"]);
  const scalars = w.convert(text, index, "scalar");
  const units = w.convert(text, index, "utf16");
  assert.deepEqual([scalars.length, shown(scalars)], [5, "0..1:1 1..2:0 2..3:1 3..4:0 4..5:2"]);
  assert.deepEqual([units.length, shown(units)], [6, "0..1:1 1..3:0 3..4:1 4..5:0 5..6:2"]);
  assert.deepEqual(units.pieces().map((p) => text.slice(p.start, p.end)), ["a", "😀", "b", " ", "1"]);
  assert.equal(w.convert(text, index, "byte").digest(), w.digest());
  assert.notEqual(scalars.digest(), made("byte", 5, [0, 1, 1], [1, 2, 0], [2, 3, 1], [3, 4, 0], [4, 5, 2]).digest());
  // What the index refuses is passed on: another text, an end inside a character, a unit that is none.
  assert.throws(() => w.convert(text, new UnitIndex("another text", 2), "scalar"), outside("a unit index"));
  const inside = made("byte", 8, [0, 3, 1], [3, 8, 0]);
  for (const unit of ["scalar", "utf16", "byte"]) {
    assert.throws(() => inside.convert(text, index, unit), outside("a unit index", "byte offset 3 is inside a character"));
  }
  assert.throws(() => w.convert(text, index, "chars"), outside("a unit of offsets"));
});

test("ground.token.Tokens: what does not tile is refused, and whole numbers at their extremes", () => {
  for (const [length, pieces, said] of [
    [5, [[0, 2, 1], [3, 5, 1]], "piece 1 starts at 3"],
    [4, [[0, 5, 1]], "the pieces end at 5 and the length is 4"],
    [5, [[0, 2, 1], [2, 2, 1], [2, 5, 1]], "piece 1 is empty"],
    [5, [[0, 2, 0], [2, 5, 0]], "both gaps"],
    [5, [[1, 5, 1]], "piece 0 starts at 1"],
    [1, [], "the pieces end at 0 and the length is 1"],
  ]) {
    assert.throws(() => made("byte", length, ...pieces), outside("tokens", said));
  }
  assert.throws(() => new Tokens("chars", 0, []), outside("a unit of offsets"));
  assert.throws(() => new Tokens("byte", 1, [1]), outside("pieces"));
  assert.throws(() => new Tokens("byte", 1, "0..1"), outside("pieces"));
  // Pieces are read through their properties: a plain record serves, and a Span stays usable.
  const span = new Span(0, 2, 2);
  const abut = new Tokens("scalar", 5, [span, { start: 2, end: 3, label: 1 }, new Span(3, 4, 0), new Span(4, 5, 2 ** 32 - 1)]);
  assert.deepEqual([abut.unit, abut.count, abut.tokens().length, span.end], ["scalar", 4, 3, 2]);
  assert.equal(abut.piece(3).label, 2 ** 32 - 1);
  // The largest length a 32-bit platform counts: one piece to the end of it.
  const top = 2 ** 32 - 1;
  const all = made("byte", top, [0, top, 1]);
  assert.deepEqual([all.length, all.at(top - 1), all.at(top)], [top, 0, undefined]);
  assert.equal(Tokens.read(all.bytes()).digest(), all.digest());
  // A number that is not a whole number a usize holds: below 0 and not whole are OutsideDomain, past 32 bits Overflow.
  const w = words(S, "It's 2.5 m.");
  for (const [value, error] of [[-1, "OutsideDomain"], [1.5, "OutsideDomain"], [NaN, "OutsideDomain"], ["1", "OutsideDomain"],
    [undefined, "OutsideDomain"], [-(2n ** 127n), "OutsideDomain"], [2 ** 32, "Overflow"], [2n ** 64n, "Overflow"],
    [2n ** 127n - 1n, "Overflow"]]) {
    for (const call of [() => w.at(value), () => w.piece(value), () => N.cut(value), () => new Tokens("byte", value, [])]) {
      assert.throws(call, { name: error, operation: "a count" }, String(value));
    }
  }
  assert.deepEqual([w.at(0n), w.piece(1n).end, N.cut(0n)], [0, 5, "l|U"]);
});

test("ground.token.Tokens.read: bytes that are not the form are refused", () => {
  const good = words(S, "It's 2.5 m.").bytes();
  assert.equal(hex(Tokens.read(good).bytes()), hex(good));
  const withByte = (at, byte) => { const b = good.slice(); b[at] = byte; return b; };
  const le = (v) => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(v)); return b; };
  for (const [data, said] of [
    [good.slice(0, 102), "102 bytes, where 6 pieces take 103"],
    [good.slice(0, 20), "the bytes end inside"],
    [new Uint8Array([...good, 0]), "104 bytes"],
    [withByte(0, 84), "header"],
    [withByte(14, 3), "the unit is 3"],
    [withByte(15, 12), "the length is 12"],
    [withByte(31 + 12, 4), "the end of piece 1 is 4"],
    [withByte(31, 0), "the end of piece 0 is 0"],
    [withByte(31 + 8, 0), "both gaps"],
    [new Uint8Array(Buffer.concat([good.slice(0, 23), le(2 ** 22 + 1), good.slice(31)])), "at most 4194304"],
    [new Uint8Array(0), "header"],
  ]) {
    assert.throws(() => Tokens.read(data), outside("tokens read from bytes", said), said);
  }
  assert.deepEqual([0, 1, 2].map((code) => Tokens.read(withByte(14, code)).unit), ["byte", "scalar", "utf16"]);
  // A length or an end past 32 bits is an overflow here, where an offset is 32 bits wide.
  const head = Buffer.concat([Buffer.from("token-spans 1\n"), Buffer.from([0])]);
  assert.throws(() => Tokens.read(new Uint8Array(Buffer.concat([head, le(2 ** 40), le(0)]))),
    { name: "Overflow", operation: "tokens read from bytes" });
  const piece = Buffer.concat([le(2 ** 40), Buffer.from([1, 0, 0, 0])]);
  assert.throws(() => Tokens.read(new Uint8Array(Buffer.concat([head, le(1), le(1), piece]))),
    { name: "Overflow", operation: "tokens read from bytes" });
});

test("ground.token: a text of too many pieces is refused, and the largest passes", () => {
  const most = 2 ** 22;
  const w = words(S, "a ".repeat(most / 2));
  assert.deepEqual([w.count, w.at(most - 1)], [most, most - 1]);
  for (const [call, text, operation] of [[(t) => words(S, t), "a ", "word offsets"],
    [(t) => name(N, t), "a_", "an identifier's words"], [(t) => sentences(S, t), "a\n\n", "sentence offsets"]]) {
    assert.throws(() => call(text.repeat(most / 2 + 1)), outside(operation, "more than 4194304 pieces"));
  }
});

test("ground.token.checkWords, checkSentences: a forged answer is refused", () => {
  let text = "It's 2.5 m.";
  const honest = [[0, 4, 1], [4, 5, 0], [5, 8, 2], [8, 9, 0], [9, 10, 1], [10, 11, 0]];
  assert.ok(checkWords(S, text, made("byte", 11, ...honest)));
  for (const pieces of [
    [[0, 5, 1], [5, 8, 2], [8, 9, 0], [9, 10, 1], [10, 11, 0]], // an end moved onto the next boundary
    [[0, 3, 1], [3, 5, 0], [5, 8, 2], [8, 9, 0], [9, 10, 1], [10, 11, 0]], // and back by one
    [[0, 4, 1], [4, 8, 2], [8, 9, 0], [9, 10, 1], [10, 11, 0]], // a token merged with the gap beside it
    [[0, 2, 1], [2, 4, 1], [4, 5, 0], [5, 8, 2], [8, 9, 0], [9, 10, 1], [10, 11, 0]], // a token split
    [[0, 4, 2], [4, 5, 0], [5, 8, 1], [8, 9, 0], [9, 10, 1], [10, 11, 0]], // word and number exchanged
    [[0, 4, 1], [4, 5, 0], [5, 8, 2], [8, 11, 0]], // a word given as a gap
  ]) {
    assert.equal(checkWords(S, text, made("byte", 11, ...pieces)), false, JSON.stringify(pieces));
  }
  assert.equal(checkWords(S, text, made("scalar", 11, ...honest)), false);
  assert.equal(checkWords(S, text + "!", made("byte", 11, ...honest)), false);
  assert.ok(checkWords(S, "café ab", made("byte", 8, [0, 5, 1], [5, 6, 0], [6, 8, 1])));
  assert.equal(checkWords(S, "café ab", made("byte", 8, [0, 4, 1], [4, 6, 0], [6, 8, 1])), false);
  text = "It came. It went.\n\nIt stayed.";
  const told = [[0, 8, 1], [8, 9, 0], [9, 17, 1], [17, 19, 0], [19, 29, 2]];
  assert.equal(shown(sentences(S, text)), told.map(([a, b, c]) => `${a}..${b}:${c}`).join(" "));
  assert.ok(checkSentences(S, text, made("byte", 29, ...told)));
  for (const pieces of [
    [[0, 8, 1], [8, 9, 0], [9, 17, 2], [17, 19, 0], [19, 29, 2]], // a label raised by one
    [[0, 17, 1], [17, 19, 0], [19, 29, 2]], // two sentences merged
    [[0, 8, 1], [8, 9, 0], [9, 29, 1]], // and across two paragraphs
    [[0, 9, 1], [9, 17, 1], [17, 19, 0], [19, 29, 2]], // an end moved onto the next boundary
    [[0, 7, 1], [7, 9, 0], [9, 17, 1], [17, 19, 0], [19, 29, 2]], // and back by one
    [[0, 2, 1], [2, 8, 1], [8, 9, 0], [9, 17, 1], [17, 19, 0], [19, 29, 2]], // a sentence split
  ]) {
    assert.equal(checkSentences(S, text, made("byte", 29, ...pieces)), false, JSON.stringify(pieces));
  }
  assert.equal(checkSentences(S, text, made("utf16", 29, ...told)), false);
  assert.equal(checkSentences(S, text, words(S, text)), false);
});

test("ground.token.NameRules: a table is a value with one text, and a text that is not one is refused", () => {
  assert.deepEqual([N.text(), N.bytes().length, hex(N.bytes())], [N_TEXT, 44, hex(Buffer.from(N_TEXT))]);
  assert.equal(N.digest(), "0c33e69c7343bc314b4ebafcf7924870f88605e459ae3810338079a6d0cea10c");
  assert.equal(N.digest(), sha256(N.bytes()));
  assert.deepEqual([N.separators(), N.cuts], [["_", "-", "."], 4]);
  assert.deepEqual([N.cut(0), N.cut(3), N.cut(4)], ["l|U", "9|a", undefined]);
  assert.equal(NameRules.read(N.text()).digest(), N.digest());
  assert.equal(NameRules.read(" names \nseparators  _ -  .\ncuts   l|U U|Ul  a|9 9|a \n").digest(), N.digest());
  assert.notEqual(NameRules.read("names\nseparators _ - .\ncuts U|Ul l|U a|9 9|a").digest(), N.digest());
  const none = NameRules.read("names\nseparators\ncuts");
  assert.deepEqual([none.text(), none.separators(), none.cuts, none.cut(0)], ["names\nseparators\ncuts", [], 0, undefined]);
  const lines = (text) => {
    try { NameRules.read(text); } catch (e) { assert.equal(e.name, "GrammarError"); return e.errors.map(([n]) => n); }
    return assert.fail(`${JSON.stringify(text)} was read`);
  };
  assert.throws(() => NameRules.read("names\nseparators _ _\ncuts"),
    (e) => e.name === "GrammarError" && e.errors.length === 1 && e.errors[0][0] === 2
      && e.errors[0][1] === "separators: `_` is listed twice");
  for (const bad of ["l|", "|U", "lU", "q|U", "lllll|U", "l|UUUUU", "l|U|x"]) {
    assert.deepEqual(lines(`names\nseparators\ncuts ${bad}`), [3], bad);
  }
  assert.deepEqual(lines("names\nseparators\ncuts l|U l|U"), [3]);
  assert.deepEqual(lines("names\nseparators ab\ncuts"), [2]);
  assert.deepEqual(lines("names\nseparators __\ncuts l"), [2, 3]);
  assert.deepEqual(lines("names\nseparators _"), [2]);
  assert.deepEqual(lines("names\nseparators _\ncuts\ncuts"), [4]);
  assert.deepEqual(lines(""), [1]);
  assert.deepEqual(lines("names\r\nseparators\r\ncuts"), [1]);
  const cuts = [...'Ula9'].flatMap((a) => [...'Ula9'].flatMap((b) => [...'Ula9'].map((c) => `${a}${b}${c}|x`)));
  assert.equal(NameRules.read(`names\nseparators\ncuts ${cuts.join(" ")}`).cuts, 64);
  assert.deepEqual(lines(`names\nseparators\ncuts ${[...cuts, "x|x"].join(" ")}`), [3]);
  const separators = Array.from({ length: 65 }, (_, k) => String.fromCodePoint(0x100 + k));
  assert.equal(NameRules.read(`names\nseparators ${separators.slice(0, 64).join(" ")}\ncuts`).separators().length, 64);
  assert.deepEqual(lines(`names\nseparators ${separators.join(" ")}\ncuts`), [2]);
});

test("ground.token.name, nameWords, checkName: the worked names, one normal form, and forged answers", () => {
  for (const [text, pieces, inWords, digest] of [
    ["fooBar", "0..3:1 3..6:2", ["foo", "bar"], "b8090417ac326f21828889f537956764562164322a43aa976c75f04a0e4a922b"],
    ["HTTPServer2Go", "0..4:1 4..10:3 10..11:4 11..13:5", ["http", "server", "2", "go"],
      "2ed1720ad2acf0b29b30da4aa9d362d25c1bca3b20ea71056f76d78733e3a9d4"],
    ["foo_bar", "0..3:1 3..4:0 4..7:1", ["foo", "bar"], "a3aafcb4ed2de26c3136db000b1513711a2203ecdf8e1a0bb5ffaefb868baf4a"],
    ["FOO__BAR", "0..3:1 3..5:0 5..8:1", ["foo", "bar"], "b97f93fee52420ecd005600dccb7caa62b51cad0c65a491d2005799722f7bef6"],
    ["_", "0..1:0", [], "25158561510689f434f55c581b4c660f6a86a175ab13ee94fde6f87f1a4452f7"],
    ["x86_64", "0..1:1 1..3:4 3..4:0 4..6:1", ["x", "86", "64"], "26830cbddc4813062812b38468a3fcf73851d971fa23dd66aa5b405ab22431d4"],
    ["report.final.PDF", "0..6:1 6..7:0 7..12:1 12..13:0 13..16:1", ["report", "final", "pdf"],
      "e44492c9a8535f7b272223f14240d56c8e3b97fc3cf1056f5fb26c3232f25abd"],
    ["étéChaud", "0..5:1 5..10:2", ["été", "chaud"], "52fe8d227ce52225230507b85ef561e454ff89c1f9bccf547cab431a7d80f52c"],
  ]) {
    const found = name(N, text);
    assert.deepEqual([shown(found), found.digest()], [pieces, digest], text);
    assert.deepEqual(nameWords(text, found), inWords, text);
    assert.ok(checkName(N, text, found), text);
  }
  for (const text of ["fooBar", "FooBar", "foo_bar", "FOO__BAR", "foo-bar", "foo.bar"]) {
    assert.deepEqual(nameWords(text, name(N, text)), ["foo", "bar"]);
  }
  // A table with no separator and no cut: one piece for a name that is not empty.
  assert.equal(shown(name(NameRules.read("names\nseparators\ncuts"), "foo_Bar9")), "0..8:1");
  // The words of a name are refused where the tokens do not fit it.
  const found = name(N, "étéChaud");
  const scalars = found.convert("étéChaud", new UnitIndex("étéChaud", 8), "scalar");
  assert.throws(() => nameWords("étéChaud", scalars), outside("an identifier's words", "counted in scalar, not in bytes"));
  assert.throws(() => nameWords("étéChau", found), outside("an identifier's words", "the tokens cover 10 bytes and the text has 9"));
  assert.throws(() => nameWords("étéChaud", made("byte", 10, [0, 1, 1], [1, 10, 1])),
    outside("an identifier's words", "byte 1 is inside a character"));
  assert.deepEqual(nameWords("İx", name(N, "İx")), ["i\u0307x"]);
  // Forged answers.
  const text = "HTTPServer2Go";
  const honest = [[0, 4, 1], [4, 10, 3], [10, 11, 4], [11, 13, 5]];
  assert.ok(checkName(N, text, made("byte", 13, ...honest)));
  for (const pieces of [
    [[0, 4, 1], [4, 10, 2], [10, 11, 4], [11, 13, 5]], // a rule that does not hold there
    [[0, 4, 1], [4, 10, 1], [10, 11, 4], [11, 13, 5]], // a cut labelled as a start
    [[0, 4, 1], [4, 10, 6], [10, 11, 4], [11, 13, 5]], // a rule the table does not have
    [[0, 10, 1], [10, 11, 4], [11, 13, 5]], // a cut removed
    [[0, 2, 1], [2, 4, 2], [4, 10, 3], [10, 11, 4], [11, 13, 5]], // a cut added where no rule holds
    [[0, 4, 3], [4, 10, 3], [10, 11, 4], [11, 13, 5]], // the first word labelled as a cut
  ]) {
    assert.equal(checkName(N, text, made("byte", 13, ...pieces)), false, JSON.stringify(pieces));
  }
  assert.equal(checkName(N, text, made("scalar", 13, ...honest)), false);
  // A later rule that also holds: under `l|U a|U` both hold between `o` and `B`, and the first is the answer.
  const both = NameRules.read("names\nseparators _\ncuts l|U a|U");
  assert.ok(checkName(both, "fooBar", made("byte", 6, [0, 3, 1], [3, 6, 2])));
  assert.equal(checkName(both, "fooBar", made("byte", 6, [0, 3, 1], [3, 6, 3])), false);
  assert.equal(checkName(N, "foo__bar", made("byte", 8, [0, 4, 1], [4, 5, 0], [5, 8, 1])), false);
  assert.equal(checkName(N, "foo__bar", made("byte", 8, [0, 3, 0], [3, 5, 1], [5, 8, 0])), false);
  assert.equal(checkName(N, "étéChaud", made("byte", 10, [0, 1, 1], [1, 5, 1], [5, 10, 2])), false);
});
