"""A plain reference for `fastwsp.ground.token`: the slow, obvious method, standard library only.

Written from the definitions and from the byte form as the design gives them, apart from the crate: nothing here
is taken from its code, and nothing here is fast. A text is a Python `str` without a lone surrogate. A piece is a
tuple `(start, end, label)`, the half-open `[start, end)`, and a list of pieces is always in byte offsets unless a
function says otherwise. What the crate refuses, this raises as `Refusal`.

The classes of a character are read from the standard library's tables: a digit is a character of the general
categories Nd, Nl and No, a letter any other character of a category of letters, white space the characters of
the property White_Space, written out below. On the characters the tests enumerate these are the crate's classes;
elsewhere the two tables may differ, and only named examples are compared.

    splitter_lists(splitter_text)         the apostrophes and the joiners of a splitter, read from its text
    words(splitter_text, text)            the words and numbers of a text, with the gaps between them
    sentences(paragraphs, text)           the offsets of sentences given as text, found by counting
    read_rules(text), name(rules, text)   a table of name rules, and a name cut by it
    name_words(text, pieces)              the lowered text of each token
    tokens_bytes, valid_bytes, at         the byte form, what a reader may accept, and the piece at an offset
    convert(text, pieces, target)         the same pieces in another unit
    tilings(length, labels)               every way to tile a length with labelled pieces, for forged answers
"""
import hashlib
import itertools
import struct
import unicodedata

UNITS = ("byte", "scalar", "utf16")
GAP, WORD, NUMBER = 0, 1, 2
NAME_START, NAME_CUT = 1, 2
MAX_PIECES = 1 << 22
MAX_RULES = 64
HEADER = b"token-spans 1\n"
CLASSES = "Ulax9"
WHITE = frozenset(
    [0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x20, 0x85, 0xA0, 0x1680, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000]
    + list(range(0x2000, 0x200B))
)


class Refusal(Exception):
    """What the crate refuses."""


def digest(data):
    return hashlib.sha256(data).hexdigest()


# --- characters ------------------------------------------------------------------------------------------------


def is_digit(c):
    return unicodedata.category(c) in ("Nd", "Nl", "No")


def is_letter(c):
    return unicodedata.category(c).startswith("L")


def is_white(c):
    return ord(c) in WHITE


def lower(s):
    return "".join(c.lower() for c in s)  # one character at a time: no rule that reads a neighbour


def byte_offsets(text):
    """The byte offset of every boundary between characters: one more entry than the text has characters."""
    out = [0]
    for c in text:
        out.append(out[-1] + len(c.encode("utf-8")))
    return out


def with_gaps(tokens, length):
    """Tokens in order, none overlapping, made a tiling of [0, length) by the gaps between them."""
    pieces, at_ = [], 0
    for start, end, label in tokens:
        if start > at_:
            pieces.append((at_, start, GAP))
        pieces.append((start, end, label))
        at_ = end
    if at_ < length:
        pieces.append((at_, length, GAP))
    return pieces


# --- words -----------------------------------------------------------------------------------------------------


def splitter_lists(splitter_text):
    """(apostrophes, joiners) as lists of one-character strings, in the order written."""
    found = {}
    for line in splitter_text.split("\n"):
        key, _, rest = line.partition(" ")
        found[key] = rest.split(" ") if rest else []
    return found.get("apostrophes", []), found.get("joiners", [])


def words(splitter_text, text):
    apostrophes, joiners = splitter_lists(splitter_text)
    chars, off = list(text), byte_offsets(text)
    tokens, i, n = [], 0, len(chars)
    while i < n:
        if is_digit(chars[i]):
            inner, joins, label = is_digit, joiners, NUMBER
        elif is_letter(chars[i]):
            inner, joins, label = is_letter, apostrophes, WORD
        else:
            i += 1
            continue
        j = i + 1
        while j < n:
            if inner(chars[j]):
                j += 1
            elif chars[j] in joins and j + 1 < n and inner(chars[j + 1]):
                j += 2
            else:
                break
        tokens.append((off[i], off[j], label))
        i = j
    return with_gaps(tokens, off[-1])


def word_text(splitter_text, text, piece):
    """What the splitter gives for a token: each apostrophe replaced by the first one listed, then lowered."""
    apostrophes, _ = splitter_lists(splitter_text)
    s = text.encode("utf-8")[piece[0]:piece[1]].decode("utf-8")
    if piece[2] == WORD and apostrophes:
        s = "".join(apostrophes[0] if c in apostrophes else c for c in s)
    return lower(s)


# --- sentences -------------------------------------------------------------------------------------------------


def squeeze(s):
    """Every maximal run of white space that holds a line feed or a carriage return becomes one space."""
    out, i = [], 0
    while i < len(s):
        if is_white(s[i]):
            j = i
            while j < len(s) and is_white(s[j]):
                j += 1
            out.append(" " if ("\n" in s[i:j] or "\r" in s[i:j]) else s[i:j])
            i = j
        else:
            out.append(s[i])
            i += 1
    return "".join(out)


def sentences(paragraphs, text):
    """The offsets of the sentences of `paragraphs` (lists of sentences as text) in `text`, by counting the
    characters that are not white space; the label is one more than the paragraph's index."""
    chars, off = list(text), byte_offsets(text)
    tokens, i = [], 0
    for p, paragraph in enumerate(paragraphs):
        for sentence in paragraph:
            need = sum(1 for c in sentence if not is_white(c))
            while i < len(chars) and is_white(chars[i]):
                i += 1
            start = i
            while need:
                if i >= len(chars):
                    raise Refusal("the sentences hold more than the text")
                if not is_white(chars[i]):
                    need -= 1
                i += 1
            tokens.append((off[start], off[i], p + 1))
    return with_gaps(tokens, off[-1])


# --- names -----------------------------------------------------------------------------------------------------


def read_rules(text):
    """(separators, cuts) of a table of three lines, or a Refusal."""
    lines = text.split("\n")
    if len(lines) != 3 or lines[0] != "names":
        raise Refusal("three lines, the first `names`")
    lists = []
    for line, key in zip(lines[1:], ("separators", "cuts")):
        if line == key:
            lists.append([])
            continue
        if not line.startswith(key + " "):
            raise Refusal(f"the line of {key}")
        entries = line[len(key) + 1:].split(" ")
        if len(entries) > MAX_RULES or len(set(entries)) != len(entries) or "" in entries:
            raise Refusal(f"the entries of {key}")
        lists.append(entries)
    separators, cuts = lists
    for s in separators:
        if len(s) != 1 or is_white(s):
            raise Refusal("a separator is one character that is not white space")
    for cut in cuts:
        sides = cut.split("|")
        if len(sides) != 2 or not all(1 <= len(side) <= 4 and all(c in CLASSES for c in side) for side in sides):
            raise Refusal("a cut is LEFT|RIGHT, one to four class letters a side")
    return separators, cuts


def in_class(letter, c):
    if letter == "x":
        return True
    if letter == "9":
        return is_digit(c)
    if is_digit(c) or not is_letter(c):
        return False
    return letter == "a" or (letter == "U" and c.isupper()) or (letter == "l" and c.islower())


def holds(cut, chars, low, high, boundary):
    """Whether a rule holds at the boundary before chars[boundary], all of it inside the run [low, high)."""
    left, right = cut.split("|")
    if boundary - len(left) < low or boundary + len(right) > high:
        return False
    return all(in_class(k, chars[boundary - len(left) + t]) for t, k in enumerate(left)) and all(
        in_class(k, chars[boundary + t]) for t, k in enumerate(right)
    )


def name(rules_text, text):
    separators, cuts = read_rules(rules_text)
    chars, off = list(text), byte_offsets(text)
    pieces, i, n = [], 0, len(chars)
    while i < n:
        j = i
        if chars[i] in separators:
            while j < n and chars[j] in separators:
                j += 1
            pieces.append((off[i], off[j], GAP))
            i = j
            continue
        while j < n and chars[j] not in separators:
            j += 1
        start, label = i, NAME_START
        for boundary in range(i + 1, j):
            rule = next((k for k, cut in enumerate(cuts) if holds(cut, chars, i, j, boundary)), None)
            if rule is not None:
                pieces.append((off[start], off[boundary], label))
                start, label = boundary, NAME_CUT + rule
        pieces.append((off[start], off[j], label))
        i = j
    return pieces


def name_words(text, pieces):
    data = text.encode("utf-8")
    return [lower(data[s:e].decode("utf-8")) for s, e, label in pieces if label != GAP]


# --- the value -------------------------------------------------------------------------------------------------


def tokens_bytes(unit, length, pieces):
    out = [HEADER, bytes([UNITS.index(unit)]), struct.pack("<QQ", length, len(pieces))]
    out += [struct.pack("<QI", end, label) for _, end, label in pieces]
    return b"".join(out)


def valid_bytes(data):
    """Whether bytes are the form of a value: what a reader may accept, and nothing else."""
    if len(data) < 31 or data[:14] != HEADER or data[14] > 2:
        return False
    length, n = struct.unpack_from("<QQ", data, 15)
    if n > MAX_PIECES or len(data) != 31 + 12 * n or (n == 0) != (length == 0):
        return False
    before, gap_before = 0, False
    for i in range(n):
        end, label = struct.unpack_from("<QI", data, 31 + 12 * i)
        if end <= before or (gap_before and label == GAP):
            return False
        before, gap_before = end, label == GAP
    return before == length


def at(pieces, offset):
    return next((i for i, (start, end, _) in enumerate(pieces) if start <= offset < end), None)


def convert(text, pieces, target):
    """Pieces in byte offsets, in another unit: (the text's length in that unit, the pieces)."""
    table, b, u = {0: 0}, 0, 0
    for c in text:
        b += len(c.encode("utf-8"))
        u += {"byte": len(c.encode("utf-8")), "scalar": 1, "utf16": len(c.encode("utf-16-le")) // 2}[target]
        table[b] = u
    return u, [(table[s], table[e], label) for s, e, label in pieces]


def tilings(length, labels):
    """Every tiling of [0, length) by non-empty pieces with labels out of `labels`, no two gaps side by side."""
    for cuts in itertools.product((False, True), repeat=max(length - 1, 0)):
        ends = [i + 1 for i, cut in enumerate(cuts) if cut] + ([length] if length else [])
        for chosen in itertools.product(labels, repeat=len(ends)):
            if any(a == GAP and b == GAP for a, b in zip(chosen, chosen[1:])):
                continue
            yield [(start, end, label) for start, end, label in zip([0] + ends, ends, chosen)]
