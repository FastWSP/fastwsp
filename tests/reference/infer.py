"""A plain reference for `fastwsp.know.infer`: the slow, obvious method, standard library only.

Written from the definitions and from the byte forms as the design gives them, apart from the crate: nothing here
is taken from its code, and nothing here is fast. Atoms are the whole numbers below `atoms`. A rule is a pair
`(body, head)` as it is handed in, and `(head, body)` with the body a sorted tuple once it is in the one form. A
closure is two lists, a stage for each atom (0: it does not follow) and a reason (`None` where the stage is 0).
What the crate refuses, this raises as `Refusal`.

    canonical(atoms, rules)                      the rules in the one form, or Refusal
    rules_bytes(atoms, canon), read_rules(data)  the bytes of rules, and the one value some bytes are
    rounds(atoms, canon)                         stages and reasons by the plain rounds
    closure_bytes(stage, reason), read_closure   the bytes of a closure, and the one value some bytes are
    failing(atoms, canon, stage, reason)         the first of the check's four tests a closure fails, or None
    derivation(atoms, canon, stage, reason, a)   the rules that lead to an atom, or Refusal
"""
import hashlib
import struct

MOST_ATOMS = 2**22
MOST_OCCURRENCES = 2**24
NO_REASON = 2**32 - 1  # what a missing reason is in bytes
TESTS = ("same universe", "membership", "well founded", "closed and least")


class Refusal(Exception):
    """What the crate refuses."""


def digest(data):
    return hashlib.sha256(data).hexdigest()


def header(word, *numbers):
    """The word and its numbers in decimal, single spaces between, padded with spaces to a multiple of 8 bytes."""
    line = " ".join([word, *(str(n) for n in numbers)])
    return (line + " " * (-(len(line) + 1) % 8) + "\n").encode("ascii")


def read_header(data, word, count):
    """The numbers of a header and the bytes after it, or Refusal: the line must be exactly what `header` writes."""
    end = data.find(b"\n")
    if end < 0:
        raise Refusal("no header line")
    words = data[:end].decode("ascii", "replace").split(" ")
    words = [w for w in words if w != ""]
    if len(words) != count + 1 or words[0] != word or not all(w.isascii() and w.isdigit() for w in words[1:]):
        raise Refusal("not the header")
    numbers = [int(w) for w in words[1:]]
    if data[: end + 1] != header(word, *numbers):
        raise Refusal("not the header as it is written")
    return numbers, data[end + 1 :]


# --- rules -----------------------------------------------------------------------------------------------------


def canonical(atoms, rules):
    """Each body ascending without repeats; the rules ascending by (head, body) without repeats."""
    if atoms > MOST_ATOMS:
        raise Refusal("more than 2^22 atoms")
    if sum(1 + len(body) for body, _ in rules) > MOST_OCCURRENCES:
        raise Refusal("more than 2^24 occurrences")
    for body, head in rules:
        if not 0 <= head < atoms or any(not 0 <= a < atoms for a in body):
            raise Refusal("an atom that is not below the number of atoms")
    return sorted({(head, tuple(sorted(set(body)))) for body, head in rules})


def rules_bytes(atoms, canon):
    out = [header("horn-rules", atoms, len(canon), sum(len(body) for _, body in canon))]
    for head, body in canon:
        out.append(struct.pack(f"<II{len(body)}I", head, len(body), *body))
    return b"".join(out)


def read_rules(data):
    """`(atoms, canon)` where the bytes are those of rules in the one form, and Refusal for every other string."""
    (atoms, count, bodies), rest = read_header(data, "horn-rules", 3)
    if atoms > MOST_ATOMS or count + bodies > MOST_OCCURRENCES or len(rest) != 8 * count + 4 * bodies:
        raise Refusal("a count the bytes do not keep")
    canon, at = [], 0
    for _ in range(count):
        if at + 8 > len(rest):
            raise Refusal("a rule past the end")
        head, length = struct.unpack_from("<II", rest, at)
        at += 8
        if at + 4 * length > len(rest):
            raise Refusal("a body past the end")
        canon.append((head, struct.unpack_from(f"<{length}I", rest, at)))
        at += 4 * length
    try:
        again = canonical(atoms, [(list(body), head) for head, body in canon])
    except Refusal:
        raise Refusal("an atom that is not below the number of atoms") from None
    if again != canon or rules_bytes(atoms, canon) != data:
        raise Refusal("not the one form")
    return atoms, canon


# --- what follows ----------------------------------------------------------------------------------------------


def rounds(atoms, canon):
    """Repeat: add every head whose body is already in, a round at a time, by the least rule that gives it."""
    stage, reason = [0] * atoms, [None] * atoms
    n = 0
    while True:
        n += 1
        new = {}
        for index, (head, body) in enumerate(canon):
            if stage[head] == 0 and head not in new and all(stage[a] != 0 for a in body):
                new[head] = index
        if not new:
            return stage, reason
        for head, index in new.items():
            stage[head], reason[head] = n, index


def closure_bytes(stage, reason):
    out = [header("horn-closure", len(stage), sum(1 for s in stage if s != 0))]
    for s, r in zip(stage, reason):
        out.append(struct.pack("<II", s, NO_REASON if r is None else r))
    return b"".join(out)


def read_closure(data):
    """`(stage, reason)` where the bytes are those of a closure the type can hold, and Refusal otherwise."""
    (atoms, count), rest = read_header(data, "horn-closure", 2)
    if atoms > MOST_ATOMS or len(rest) != 8 * atoms:
        raise Refusal("a length the header does not give")
    stage, reason = [], []
    for a in range(atoms):
        s, r = struct.unpack_from("<II", rest, 8 * a)
        if s > atoms or (s == 0) != (r == NO_REASON) or (s != 0 and r >= MOST_OCCURRENCES):
            raise Refusal("a stage or a reason the type does not hold")
        stage.append(s)
        reason.append(None if r == NO_REASON else r)
    if count != sum(1 for s in stage if s != 0) or closure_bytes(stage, reason) != data:
        raise Refusal("a count that is not the number of stages")
    return stage, reason


def body_round(stage, body):
    """The round a rule gives its head in: one past the largest stage in its body."""
    return 1 + max((stage[a] for a in body), default=0)


def failing(atoms, canon, stage, reason):
    """The first test of the check a closure fails, as `(test, atom or rule)`, or None where it passes all four.

    The order is fixed: the universe; then membership and well-foundedness for each atom ascending; then closed
    and least for each rule ascending.
    """
    if len(stage) != atoms:
        return (TESTS[0], None)
    for a in range(atoms):
        if stage[a] == 0:
            continue
        if reason[a] >= len(canon) or canon[reason[a]][0] != a:
            return (TESTS[1], a)
        body = canon[reason[a]][1]
        if any(stage[b] == 0 for b in body) or stage[a] != body_round(stage, body):
            return (TESTS[2], a)
    for r, (head, body) in enumerate(canon):
        if all(stage[b] != 0 for b in body):
            n = body_round(stage, body)
            if stage[head] == 0 or stage[head] > n or (stage[head] == n and reason[head] > r):
                return (TESTS[3], r)
    return None


def derivation(atoms, canon, stage, reason, atom):
    """The reasons of an atom and of every atom reached through the bodies of reasons, by (stage, atom).

    Empty where the atom does not follow. Refusal where the atom is not there, the closure is over another number
    of atoms, or the way meets a reason that is no rule, a rule with another head, or a body atom whose stage is 0
    or is not below its head's: so it ends on any closure, true or not.
    """
    if len(stage) != atoms or not 0 <= atom < atoms:
        raise Refusal("an atom or a closure that is not of these rules")
    if stage[atom] == 0:
        return []
    seen, todo = set(), [atom]
    while todo:
        a = todo.pop()
        if a in seen:
            continue
        seen.add(a)
        if reason[a] >= len(canon) or canon[reason[a]][0] != a:
            raise Refusal("a reason that is not a rule with this head")
        for b in canon[reason[a]][1]:
            if stage[b] == 0 or stage[b] >= stage[a]:
                raise Refusal("a body atom whose stage is not below its head's")
            todo.append(b)
    return [reason[a] for a in sorted(seen, key=lambda a: (stage[a], a))]
