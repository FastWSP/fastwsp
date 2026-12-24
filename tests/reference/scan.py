"""A plain reference for fastwsp.ground.scan, written apart from the library and from its laws alone: the table of
names and its bytes, every standing occurrence by a plain search, which push gives which hit under a budget, and
the bytes of a list of hits, of a matcher and of a scan's state. Standard library only; it has no tree, no link
and no numbering of nodes. tests/test_scan.py holds the built package against it."""
import hashlib


def head(words):
    """A head line: the text, the fewest spaces that make the line with its line feed a multiple of 8 bytes."""
    line = words.encode("ascii")
    return line + b" " * (-(len(line) + 1) % 8) + b"\n"


def u64(n):
    return n.to_bytes(8, "little")


def shared(a, b):
    """How many leading bytes two names share."""
    n = 0
    while n < len(a) and n < len(b) and a[n] == b[n]:
        n += 1
    return n


def ordered(names):
    """The names in increasing byte order, or None where a table refuses them: a name of no bytes, or a repeat."""
    if any(len(x) == 0 for x in names) or len(set(names)) != len(names):
        return None
    return sorted(names)


def nodes(names):
    """One for the root and one for each distinct prefix that is not empty."""
    return 1 + len({x[:n] for x in names for n in range(1, len(x) + 1)})


def number(names, x):
    return names.index(x) if x in names else None


def longest_prefix(names, text):
    best = None
    for i, x in enumerate(names):
        if text[:len(x)] == x and (best is None or len(x) > len(names[best])):
            best = i
    return best


def names_bytes(names):
    """The bytes of a table: the head, a pair of numbers a name (shared with the one before, the rest), the rests."""
    pairs, tail, before = b"", b"", b""
    for x in names:
        s = shared(before, x)
        pairs += u64(s) + u64(len(x) - s)
        tail += x[s:]
        before = x
    return head("names %d %d" % (len(names), len(tail))) + pairs + tail


def names_read(data):
    """The names some bytes hold, or None where they are not exactly the bytes of a table."""
    end = data.find(b"\n")
    if end < 0:
        return None
    parts = data[:end].rstrip(b" ").split(b" ")
    if len(parts) != 3 or parts[0] != b"names":
        return None
    for p in parts[1:]:
        if not p.isdigit() or len(p) > 20 or (len(p) > 1 and p[:1] == b"0"):
            return None
    k, t = int(parts[1]), int(parts[2])
    h = head("names %d %d" % (k, t))
    if data[:len(h)] != h or len(data) != len(h) + 16 * k + t:
        return None
    names, before, at = [], b"", len(h) + 16 * k
    for i in range(k):
        s = int.from_bytes(data[len(h) + 16 * i:len(h) + 16 * i + 8], "little")
        r = int.from_bytes(data[len(h) + 16 * i + 8:len(h) + 16 * i + 16], "little")
        if s > len(before) or r == 0 or at + r > len(data):
            return None
        x = before[:s] + data[at:at + r]
        at += r
        if not before < x or shared(before, x) != s:
            return None
        names.append(x)
        before = x
    return names if at == len(data) else None


def class_bits(boundary):
    """32 bytes: byte value v is in the class where bit v mod 8, least first, of byte v div 8 is set."""
    out = bytearray(32)
    for v in boundary:
        out[v // 8] |= 1 << (v % 8)
    return bytes(out)


def matcher_bytes(names, boundary):
    return b"matcher\n" + class_bits(boundary) + names_bytes(names)


def window(names, boundary):
    return max(map(len, names)) + 1 if names and boundary else 0


def stands(boundary, text, s, e):
    return (s == 0 or text[s - 1] not in boundary) and (e == len(text) or text[e] not in boundary)


def occurrences(names, boundary, text):
    """Every standing occurrence (start, end, number), by the end and then the start: a plain search."""
    found = []
    for j, x in enumerate(names):
        for s in range(len(text) - len(x) + 1):
            if text[s:s + len(x)] == x and stands(boundary, text, s, s + len(x)):
                found.append((s, s + len(x), j))
    return sorted(found, key=lambda h: (h[1], h[0]))


def settled(names, boundary, text, i):
    """The hits the byte at offset i settles as it is read. With no class, those that end with it; with a class,
    those that end just before it, whose left neighbour is outside the class, where the byte itself is outside."""
    end = i if boundary else i + 1
    if boundary and text[i] in boundary:
        return []
    found = []
    for j, x in enumerate(names):
        s = end - len(x)
        if s >= 0 and text[s:end] == x and (s == 0 or text[s - 1] not in boundary):
            found.append((s, end, j))
    return sorted(found)


def closing(names, boundary, text):
    """The hits a close gives: with a class, those that end where the text ends; with none, nothing."""
    if not boundary:
        return []
    return [h for h in occurrences(names, boundary, text) if h[1] == len(text)]


def push(names, boundary, before, chunk, budget):
    """(hits, read) of one push of a chunk after the text before it, or None where the budget is spent at once."""
    hits = []
    for r in range(len(chunk)):
        new = settled(names, boundary, before + chunk[:r + 1], len(before) + r)
        if len(hits) + len(new) > budget:
            return None if r == 0 else (hits, r)
        hits += new
    return hits, len(chunk)


def most_at_once(names):
    """The size of the largest set of names in which each is a suffix of the next."""
    return max((sum(1 for y in names if x.endswith(y)) for x in names), default=0)


def suffix(names, text):
    """The longest suffix of the text that begins some name."""
    for d in range(min(len(text), max(map(len, names), default=0)), 0, -1):
        if any(x[:d] == text[len(text) - d:] for x in names):
            return text[len(text) - d:]
    return b""


def state_bytes(names, boundary, text):
    """The bytes of the state after the whole text was read from its start."""
    w, n, tail = window(names, boundary), len(text), suffix(names, text)
    bits = bytes(1 if n - w + j >= 0 and text[n - w + j] in boundary else 0 for j in range(w))
    return (b"scan   \n" + hashlib.sha256(matcher_bytes(names, boundary)).digest()
            + u64(n) + u64(len(tail)) + u64(w) + tail + bits)


def state_reads(names, boundary, data):
    """Whether some bytes are read as a state of this matcher, by the stated refusals and no more."""
    if len(data) < 64 or data[:8] != b"scan   \n":
        return False
    if data[8:40] != hashlib.sha256(matcher_bytes(names, boundary)).digest():
        return False
    position, d, w = (int.from_bytes(data[40 + 8 * i:48 + 8 * i], "little") for i in range(3))
    if w != window(names, boundary) or len(data) != 64 + d + w or d > position:
        return False
    tail, bits = data[64:64 + d], data[64 + d:]
    if d and not any(x[:d] == tail for x in names):
        return False
    for j, bit in enumerate(bits):
        if bit > 1 or (bit and position - w + j < 0):
            return False
    return all(bits[w - 1 - j] == (1 if tail[d - 1 - j] in boundary else 0) for j in range(min(d, w)))


def hits_bytes(hits):
    return head("hits %d" % len(hits)) + b"".join(u64(s) + u64(e) + u64(p) for s, e, p in hits)


def digest(data):
    return hashlib.sha256(data).hexdigest()
