"""A plain reading of four values written as ledger fields: the two Punkt folds, a collection's counts and weighted
rows. Standard library only, written from the description of the form (the design's section on these bytes) and
apart from the library: it imports nothing of it and shares no line with it.

It holds the writers, the digest, and a judge of each kind of record. A judge answers True where the bytes are the
one canonical record of a value that keeps every relation the design lists, False where they are not, and None in
the few places this reading does not decide (a full stop or terminator that is no plain punctuation mark, a
fraction at the very end of 128 bits). tests/test_bytes_folds.py holds the built package to it.
"""

import hashlib
import unicodedata
from fractions import Fraction
from math import gcd

MOST = 2**64 - 1
WIDE = 2**127
NUMBER = "##number##"
# The characters with the property White_Space.
WHITE = set("\t\n\x0b\x0c\r \x85\xa0\u1680\u2028\u2029\u202f\u205f\u3000") | {chr(c) for c in range(0x2000, 0x200B)}


def field(name, value):
    """One field: the name, a space, the value's length in bytes, a line feed, the value, a line feed."""
    raw = value.encode("utf-8")
    return name.encode("utf-8") + b" " + str(len(raw)).encode("ascii") + b"\n" + raw + b"\n"


def written(pairs):
    return b"".join(field(name, value) for name, value in pairs)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def exact(value):
    """An exact number: p, or p/q in lowest terms with q above 1."""
    value = Fraction(value)
    return str(value.numerator) if value.denominator == 1 else f"{value.numerator}/{value.denominator}"


def by_bytes(word):
    return word.encode("utf-8")


# The writers. Each takes plain Python values and gives the record.


def punkt_fold(stop, alternative, threshold, tokens, periods, types):
    """types: word -> (with the full stop, without it)."""
    pairs = [("record", "punkt-fold"), ("stop", stop), ("alternative", exact(alternative)),
             ("threshold", exact(threshold)), ("tokens", str(tokens)), ("periods", str(periods))]
    pairs += [("type", f"{types[w][0]} {types[w][1]} {w}") for w in sorted(types, key=by_bytes)]
    return written(pairs)


def punkt_context_fold(stop, terminators, abbreviations, collocation, starter, ordinals, tokens, sure, number, types,
                       pairs):
    """number: (count, after, seen); types: word -> (count, after, seen); pairs: (first, second) -> count."""
    out = [("record", "punkt-context-fold"), ("stop", stop), ("terminators", " ".join(sorted(terminators))),
           ("abbreviations", " ".join(sorted(abbreviations, key=by_bytes))), ("collocation", exact(collocation)),
           ("starter", exact(starter)), ("ordinals", "yes" if ordinals else "no"), ("tokens", str(tokens)),
           ("sure", str(sure)), ("number", "%d %d %d" % tuple(number))]
    out += [("type", "%d %d %d %s" % (*types[w], w)) for w in sorted(types, key=by_bytes)]
    out += [("pair", f"{pairs[k]} {k[0]} {k[1]}") for k in sorted(pairs, key=lambda k: (by_bytes(k[0]), by_bytes(k[1])))]
    return written(out)


def collection_record(documents, length, terms):
    """terms: index -> the documents that hold it."""
    pairs = [("record", "collection"), ("documents", str(documents)), ("length", str(length))]
    return written(pairs + [("term", f"{t} {terms[t]}") for t in sorted(terms)])


def collection(documents):
    """The counts of a list of documents, each a list of term indexes: a document adds one to the documents, its
    length to the length, and one to each term it holds."""
    terms, length = {}, 0
    for document in documents:
        length += len(document)
        for term in set(document):
            terms[term] = terms.get(term, 0) + 1
    return collection_record(len(documents), length, terms)


def rows(n, weights):
    """weights: (node, target) -> a weight of at least 1. Every node has its row, the empty ones too."""
    table = [[] for _ in range(n)]
    for (u, v) in sorted(weights):
        table[u].append(f"{v} {weights[(u, v)]}")
    return written([("record", "rows"), ("nodes", str(n))] + [("row", " ".join(row)) for row in table])


# The judges.


def fields(data):
    """The fields of a byte string, or None where it is not fields from end to end."""
    out, at = [], 0
    while at < len(data):
        line = data.find(b"\n", at)
        if line < 0:
            return None
        name, space, size = data[at:line].rpartition(b" ")
        if not space or not name or not size.isdigit() or (len(size) > 1 and size[:1] == b"0") or len(size) > 20:
            return None
        end = line + 1 + int(size)
        if end >= len(data) or data[end:end + 1] != b"\n":
            return None
        try:
            out.append((name.decode("utf-8"), data[line + 1:end].decode("utf-8")))
        except UnicodeDecodeError:
            return None
        at = end + 1
    return out


def whole(text, most=MOST):
    """A whole number in its one spelling, or None."""
    if not text or not text.isascii() or not text.isdigit() or (len(text) > 1 and text[0] == "0"):
        return None
    value = int(text)
    return value if value <= most else None


def number(text):
    """An exact number in its one spelling: a Fraction, None where it is not one, or "?" at the end of 128 bits."""
    top, bar, bottom = text.partition("/")
    negative = top.startswith("-")
    p = whole(top[1:] if negative else top, WIDE)
    if p is None or (negative and p == 0):
        return None
    if bar:
        q = whole(bottom, WIDE - 1)
        if q is None or q < 2 or gcd(p, q) != 1:
            return None
    else:
        q = 1
    if p == WIDE:
        return "?" if negative else None
    return Fraction(-p if negative else p, q)


def mark(c):
    """Whether a splitter takes this character as a terminator: True, False, or None where this reading does not
    decide. Letters, digits and white space are never taken; the three plain marks always are."""
    if len(c) != 1 or c.isalpha() or c.isdigit() or unicodedata.category(c).startswith("N") or c in WHITE:
        return False
    return True if c in ".!?" else None


def plain(word):
    """A word a fold can hold: not empty, no white space, lower-cased character by character."""
    return bool(word) and not any(c in WHITE for c in word) and all(c.lower() == c for c in word)


def numeric(word):
    return all(unicodedata.category(c).startswith("N") for c in word)


def both(*answers):
    """False where any answer is False; else None where any is None; else True."""
    if any(a is False for a in answers):
        return False
    return None if any(a is None for a in answers) else True


def judge_punkt_fold(data):
    f = fields(data)
    if f is None or [n for n, _ in f[:6]] != ["record", "stop", "alternative", "threshold", "tokens", "periods"]:
        return False
    if f[0][1] != "punkt-fold" or any(n != "type" for n, _ in f[6:]) or written(f) != data:
        return False
    stop, alternative, threshold = f[1][1], number(f[2][1]), number(f[3][1])
    tokens, periods = whole(f[4][1]), whole(f[5][1])
    if alternative is None or threshold is None or tokens is None or periods is None:
        return False
    if alternative != "?" and not 0 < alternative < 1:
        return False
    with_sum = without_sum = 0
    last = None
    for _, value in f[6:]:
        parts = value.split(" ", 2)
        if len(parts) != 3 or whole(parts[0]) is None or whole(parts[1]) is None or not plain(parts[2]):
            return False
        word = by_bytes(parts[2])
        if last is not None and word <= last:
            return False
        last = word
        with_sum += int(parts[0])
        without_sum += int(parts[1])
    if periods != with_sum or tokens < with_sum + without_sum:
        return False
    return both(mark(stop), None if "?" in (alternative, threshold) else True)


def seen_holds(count, after, seen):
    """What the four facts of case keep: at most 15; upper inside only with upper; lower after a sure end only with
    lower and with an after; nothing where nothing was counted."""
    if after > count or seen > 15 or (seen & 4 and not seen & 1) or (seen & 8 and not (seen & 2 and after >= 1)):
        return False
    return not (count == 0 and seen)


def judge_punkt_context_fold(data):
    f = fields(data)
    names = ["record", "stop", "terminators", "abbreviations", "collocation", "starter", "ordinals", "tokens",
             "sure", "number"]
    if f is None or [n for n, _ in f[:10]] != names or f[0][1] != "punkt-context-fold" or written(f) != data:
        return False
    rest = [n for n, _ in f[10:]]
    types_end = 10 + sum(1 for n in rest if n == "type")
    if rest != ["type"] * (types_end - 10) + ["pair"] * (len(f) - types_end):
        return False
    stop, terminators, abbreviations = f[1][1], f[2][1].split(" "), f[3][1]
    marks = [mark(c) for c in terminators]
    if False in marks or stop not in terminators or any(a >= b for a, b in zip(terminators, terminators[1:])):
        return False
    held = abbreviations.split(" ") if abbreviations else []
    if any(not plain(a) or a.endswith(stop) for a in held):
        return False
    if any(by_bytes(a) >= by_bytes(b) for a, b in zip(held, held[1:])):
        return False
    collocation, starter = number(f[4][1]), number(f[5][1])
    tokens, sure = whole(f[7][1]), whole(f[8][1])
    if collocation is None or starter is None or f[6][1] not in ("yes", "no") or tokens is None or sure is None:
        return False
    parts = f[9][1].split(" ")
    if len(parts) != 3 or any(whole(p) is None for p in parts):
        return False
    counted = {NUMBER: int(parts[0])}
    if not seen_holds(*map(int, parts)):
        return False
    count_sum, after_sum, last = int(parts[0]), int(parts[1]), None
    for _, value in f[10:types_end]:
        parts = value.split(" ", 3)
        if len(parts) != 4 or any(whole(p) is None for p in parts[:3]):
            return False
        count, after, seen, word = int(parts[0]), int(parts[1]), int(parts[2]), parts[3]
        if not plain(word) or numeric(word) or word == NUMBER or count < 1 or not seen_holds(count, after, seen):
            return False
        if last is not None and by_bytes(word) <= last:
            return False
        last = by_bytes(word)
        counted[word] = count
        count_sum += count
        after_sum += after
    if count_sum > tokens or after_sum > sure or sure > tokens:
        return False
    firsts, seconds, last = {}, {}, None
    for _, value in f[types_end:]:
        parts = value.split(" ")
        if len(parts) != 3 or whole(parts[0]) is None or int(parts[0]) < 1:
            return False
        count, first, second = int(parts[0]), parts[1], parts[2]
        if counted.get(first, 0) < 1 or counted.get(second, 0) < 1:
            return False
        key = (by_bytes(first), by_bytes(second))
        if last is not None and key <= last:
            return False
        last = key
        firsts[first] = firsts.get(first, 0) + count
        seconds[second] = seconds.get(second, 0) + count
    if any(firsts[w] > counted[w] for w in firsts) or any(seconds[w] > counted[w] for w in seconds):
        return False
    return both(*marks, None if "?" in (collocation, starter) else True)


def judge_collection(data):
    f = fields(data)
    if f is None or [n for n, _ in f[:3]] != ["record", "documents", "length"] or f[0][1] != "collection":
        return False
    if any(n != "term" for n, _ in f[3:]) or written(f) != data:
        return False
    documents, length = whole(f[1][1]), whole(f[2][1])
    if documents is None or length is None or (documents == 0 and length != 0):
        return False
    total, last = 0, -1
    for _, value in f[3:]:
        parts = value.split(" ")
        if len(parts) != 2 or whole(parts[0]) is None or whole(parts[1]) is None:
            return False
        index, count = int(parts[0]), int(parts[1])
        if index <= last or count < 1 or count > documents:
            return False
        last = index
        total += count
    return total <= length


def judge_rows(data):
    f = fields(data)
    if f is None or [n for n, _ in f[:2]] != ["record", "nodes"] or f[0][1] != "rows":
        return False
    if any(n != "row" for n, _ in f[2:]) or written(f) != data:
        return False
    n = whole(f[1][1], 2**32 - 1)
    if n is None or len(f) - 2 != n:
        return False
    edges = 0
    for _, value in f[2:]:
        parts = value.split(" ") if value else []
        if len(parts) % 2 or any(whole(p) is None for p in parts):
            return False
        targets = [int(p) for p in parts[0::2]]
        if any(a >= b for a, b in zip(targets, targets[1:])) or any(t >= n for t in targets):
            return False
        if any(int(w) < 1 for w in parts[1::2]):
            return False
        edges += len(targets)
    return edges <= 2**32 - 1
