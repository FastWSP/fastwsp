"""A plain reference for the claim, the ruling in force and the exposure of `fastwsp.measure.ledger`: the slow,
obvious method, standard library only.

Written from the laws as the design states them, apart from the crate: nothing here is taken from its code. A
record is built by hand, field after field, as `<name> SP <byte length> LF <value> LF`; a digest is `hashlib`'s.
The ruling in force is found by a plain walk from the first ruling; a fork by counting the rulings that replace
each id; an exposure by counting, for each differing argument, the calls equal to it.

    record(kind, prev, pairs)                      the bytes of a record, prev the 64 hex digits it is chained after
    claim_pairs(claim, certificate, checker, verdict, reasons)
    claim_bytes(...), claim_holds(record, ...)     a claim record, and whether a record is one for some prev
    ruling_bytes(key, replaces, body), ruling_id(...), read_ruling(bytes)
    answer(rulings, key)                           (standing, replaces, ids) by the definition
    true_statement(rulings, key, standing, replaces, ids)    whether a succession states what is so
    succession_bytes(key, standing, replaces, ids)
    list_digest(items), counts(calls, differ), exposure_bytes(calls, calls_digest, differ_digest, counts)
"""
import hashlib
from fractions import Fraction

ZERO = "0" * 64
MAX_REASONS = 1 << 12
MAX_REASON_BYTES = 1 << 20
MAX_RULINGS = 1 << 16
MAX_DIFFER = 1 << 15
MAX_RECOUNT = 1 << 30
U64 = (1 << 64) - 1
VERDICTS = ("holds", "refused", "nothing", "unevaluated")
STANDINGS = ("absent", "chain", "fork", "missing")
SIGHTS = ("exposed", "blind", "nothing")


class Refusal(Exception):
    """What the reference refuses, with the name of the package's variant."""

    def __init__(self, variant):
        super().__init__(variant)
        self.variant = variant


def sha(b):
    return hashlib.sha256(b).hexdigest()


def is_digest(s):
    return isinstance(s, str) and len(s) == 64 and all(c in "0123456789abcdef" for c in s)


def text(v):
    return v if isinstance(v, bytes) else v.encode("utf-8")


def record(kind, prev, pairs):
    """The record's bytes: kind, prev, streams "-", then the pairs, each written as its name, a space, the byte
    length of its value in decimal, a line feed, the value and a line feed."""
    out = b""
    for name, value in [("kind", kind), ("prev", prev), ("streams", "-")] + list(pairs):
        v = text(value)
        out += name.encode("ascii") + b" " + str(len(v)).encode("ascii") + b"\n" + v + b"\n"
    return out


def read(b):
    """A plain reader of a record's fields as (name, value bytes), or None where the bytes are no fields at all.
    Lenient on purpose: whether the bytes are the canonical ones is decided by writing them again."""
    out, i = [], 0
    while i < len(b):
        sp = b.find(b" ", i)
        if sp < 0:
            return None
        lf = b.find(b"\n", sp)
        if lf < 0:
            return None
        digits = b[sp + 1:lf]
        if not digits or not all(48 <= c <= 57 for c in digits):
            return None
        n = int(digits)
        if lf + 1 + n + 1 > len(b) or b[lf + 1 + n:lf + 2 + n] != b"\n":
            return None
        out.append((b[i:sp], b[lf + 1:lf + 1 + n]))
        i = lf + 2 + n
    return out


# LEDGER-CLAIM


def shape(verdict, reasons):
    """K1: holds and nothing carry no reason; refused and unevaluated one or more."""
    return (len(reasons) == 0) == (verdict in ("holds", "nothing"))


def claim_refusal(checker, verdict, reasons, construct=True):
    """The refusals of the constructor in their order (refusal 2, then 3 when constructing), or None."""
    if verdict not in VERDICTS:
        return "OutsideDomain"
    if checker == "":
        return "OutsideDomain"
    if len(reasons) > MAX_REASONS:
        return "OutsideDomain"
    if len(text(checker)) + sum(len(text(r)) for r in reasons) > MAX_REASON_BYTES:
        return "OutsideDomain"
    if construct and not shape(verdict, reasons):
        return "OutsideDomain"
    return None


def claim_pairs(claim, certificate, checker, verdict, reasons):
    pairs = [
        ("in.claim", sha(claim)),
        ("in.claim.bytes", str(len(claim))),
        ("in.certificate", sha(certificate)),
        ("in.certificate.bytes", str(len(certificate))),
        ("in.checker", checker),
        ("out.verdict", verdict),
        ("out.reasons", str(len(reasons))),
    ]
    return pairs + [(f"out.reason.{i}", r) for i, r in enumerate(reasons)]


def claim_bytes(claim, certificate, checker, verdict, reasons, prev=ZERO):
    return record("claim", prev, claim_pairs(claim, certificate, checker, verdict, reasons))


def claim_holds(rec, claim, certificate, checker, verdict, reasons):
    """K3: the record is the claim record of these inputs chained after whatever prev it holds. The prev is not
    judged (the chain is first_break's): any text, which a record holds as UTF-8."""
    if not shape(verdict, reasons):
        return False
    fs = read(rec)
    if fs is None or len(fs) < 2 or fs[1][0] != b"prev":
        return False
    try:
        prev = fs[1][1].decode("utf-8")
    except UnicodeDecodeError:
        return False
    return rec == claim_bytes(claim, certificate, checker, verdict, reasons, prev)


# LEDGER-SUPERSEDE


def ruling_bytes(key, replaces, body):
    return record("ruling", replaces, [("in.key", key), ("in.body", body)])


def ruling_id(key, replaces, body):
    return sha(ruling_bytes(key, replaces, body))


def ruling_refusal(key, replaces):
    if key == "":
        return "OutsideDomain"
    if not is_digest(replaces):
        return "OutsideDomain"
    return None


def read_ruling(b):
    """The (key, replaces, body) whose bytes these are, or None: every bytes that are not exactly a ruling's."""
    fs = read(b)
    if fs is None or [n for n, _ in fs] != [b"kind", b"prev", b"streams", b"in.key", b"in.body"]:
        return None
    try:
        kind, prev, streams, key, body = (v.decode("utf-8") for _, v in fs)
    except UnicodeDecodeError:
        return None
    if kind != "ruling" or streams != "-" or ruling_refusal(key, prev) is not None:
        return None
    if ruling_bytes(key, prev, body) != b:
        return None
    return key, prev, body


def of_key(rulings, key):
    """R: the distinct rulings of the list that carry the key, as {id: replaces}."""
    return {ruling_id(*r): r[1] for r in rulings if r[0] == key}


def answer(rulings, key):
    """S1, by the definition: (standing, replaces or None, ids)."""
    if key == "":
        raise Refusal("OutsideDomain")
    if sum(1 for r in rulings if r[0] == key) > MAX_RULINGS:
        raise Refusal("OutsideDomain")
    got = of_key(rulings, key)
    if not got:
        return "absent", None, []
    replaced = {}
    for i, p in got.items():
        replaced.setdefault(p, []).append(i)
    forked = sorted(p for p, ids in replaced.items() if len(ids) > 1)
    if forked:
        return "fork", forked[0], sorted(replaced[forked[0]])
    missing = sorted(i for i, p in got.items() if p != ZERO and p not in got)
    if missing:
        return "missing", got[missing[0]], [missing[0]]
    # A plain walk: from the one that replaces ZERO, to the one that replaces it, until none does.
    chain = [replaced[ZERO][0]]
    while chain[-1] in replaced:
        chain.append(replaced[chain[-1]][0])
    if len(chain) != len(got):
        raise AssertionError("no fork, no missing and no chain: a loop of digests")
    return "chain", None, chain


def true_statement(rulings, key, s_key, standing, replaces, ids):
    """S5: whether a succession states what is so of the list for the key."""
    if s_key != key:
        return False
    got = of_key(rulings, key)
    if standing == "absent" or standing == "chain":
        return answer(rulings, key) == (standing, replaces, list(ids))
    if standing == "fork":
        return len(ids) >= 2 and all(i in got and got[i] == replaces for i in ids)
    if standing == "missing":
        return len(ids) == 1 and ids[0] in got and got[ids[0]] == replaces and replaces not in got
    return False


def succession_refusal(key, standing, replaces, ids):
    """Refusal 5, or None."""
    if key == "" or standing not in STANDINGS:
        return "OutsideDomain"
    if replaces is not None and not is_digest(replaces):
        return "OutsideDomain"
    if not all(is_digest(i) for i in ids) or len(ids) > MAX_RULINGS:
        return "OutsideDomain"
    if standing == "absent" and (ids or replaces is not None):
        return "OutsideDomain"
    if standing == "chain" and (not ids or len(set(ids)) != len(ids) or replaces is not None):
        return "OutsideDomain"
    if standing == "fork" and (replaces is None or len(ids) < 2 or any(a >= b for a, b in zip(ids, ids[1:]))):
        return "OutsideDomain"
    if standing == "missing" and (len(ids) != 1 or replaces is None or replaces == ZERO):
        return "OutsideDomain"
    return None


def succession_bytes(key, standing, replaces, ids):
    return record("succession", ZERO, [
        ("in.key", key),
        ("out.standing", standing),
        ("out.replaces", replaces if replaces is not None else "-"),
        ("out.ids", ",".join(ids) if ids else "-"),
    ])


# LEDGER-EXPOSURE


def list_digest(items):
    return sha(b"".join(str(len(x)).encode("ascii") + b"\n" + x + b"\n" for x in items))


def exposure_refusal(calls, differ):
    if len(differ) > MAX_DIFFER:
        return "OutsideDomain"
    if len(calls) * len(differ) > MAX_RECOUNT:
        return "OutsideDomain"
    if len(set(differ)) != len(differ):
        return "OutsideDomain"
    return None


def counts(calls, differ):
    """X1, the plain count: for each differing argument, the calls equal to it."""
    return [sum(1 for c in calls if c == d) for d in differ]


def value_refusal(calls, calls_digest, differ_digest, cs):
    """Refusals 9 to 11 of the value's constructor, or None."""
    if not is_digest(calls_digest) or not is_digest(differ_digest):
        return "OutsideDomain"
    if len(cs) > MAX_DIFFER:
        return "OutsideDomain"
    if sum(cs) > U64:
        return "Overflow"
    if sum(cs) > calls:
        return "OutsideDomain"
    return None


def sight(calls, cs):
    if not cs:
        return "nothing"
    return "blind" if sum(cs) == 0 else "exposed"


def share(calls, cs):
    return None if calls == 0 else Fraction(sum(cs), calls)


def share_text(q):
    if q is None:
        return "-"
    return str(q.numerator) if q.denominator == 1 else f"{q.numerator}/{q.denominator}"


def exposure_pairs(calls, calls_digest, differ_digest, cs):
    return [
        ("in.calls", str(calls)),
        ("in.calls.digest", calls_digest),
        ("in.differ", str(len(cs))),
        ("in.differ.digest", differ_digest),
        ("out.sight", sight(calls, cs)),
        ("out.exposed", str(sum(cs))),
        ("out.share", share_text(share(calls, cs))),
        ("out.met", str(sum(1 for c in cs if c > 0))),
        ("out.counts", ",".join(str(c) for c in cs) if cs else "-"),
    ]


def exposure_bytes(calls, calls_digest, differ_digest, cs):
    return record("exposure", ZERO, exposure_pairs(calls, calls_digest, differ_digest, cs))


def exposure_of(calls, differ):
    """The (calls, calls_digest, differ_digest, counts) of the true exposure, or a Refusal."""
    why = exposure_refusal(calls, differ)
    if why:
        raise Refusal(why)
    return len(calls), list_digest(calls), list_digest(differ), counts(calls, differ)
