"""A plain reference for a decimal as shown, `fastwsp.ground.num.Shown`: the slow, obvious method, standard library
only.

Written from the laws as the design states them, apart from the crate: nothing here is taken from its code, and
nothing here is fast. A fraction is a `Fraction`; a refusal is the name of its kind, `"GrammarError"` or
`"OutsideDomain"`, returned in place of a value. The text is read character by character; the ends are half a unit
of the last digit shown either side; the verdict is the comparison of the ends with the threshold, stated directly.

    read(decimal)                         a dict of the value, or the name of the refusal
    new(value, digits)                    the same, from a number already rounded to `digits` places
    decimal(value, digits)                the one decimal text of a value with that many digits
    against(lo, hi, q)                    "below", "at-or-above" or "cannot-tell"
    shown_bytes(value) / digest(data)     the canonical bytes of a value and their SHA-256
    verify_reading(decimal, q, lo, hi, side)   the name of the refusal, or whether the reading holds
    rounds_to(x, k)                       x rounded to k places, a tie to the even neighbour
"""
import hashlib
from fractions import Fraction

MAX_SHOWN_DIGITS = 36
SIDES = ("below", "at-or-above", "cannot-tell")
DIGITS = "0123456789"


def show(v):
    """A fraction as `p` or `p/q` in lowest terms."""
    v = Fraction(v)
    return str(v.numerator) if v.denominator == 1 else f"{v.numerator}/{v.denominator}"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def scan(text):
    """The sign, the whole number the digits name and the count of places, or the name of the refusal."""
    if not isinstance(text, str):
        return "GrammarError"
    i, negative = 0, False
    if text[:1] == "-":
        negative, i = True, 1
    whole = ""
    while i < len(text) and text[i] in DIGITS:
        whole += text[i]
        i += 1
    if whole == "":
        return "GrammarError"
    places = ""
    if i < len(text) and text[i] == ".":
        i += 1
        while i < len(text) and text[i] in DIGITS:
            places += text[i]
            i += 1
        if places == "":
            return "GrammarError"
    if i != len(text):
        return "GrammarError"
    if len(whole) + len(places) > MAX_SHOWN_DIGITS:
        return "OutsideDomain"
    m = int(whole + places)
    return (-m if negative else m), len(places)


def value_of(m, k):
    unit = Fraction(1, 10**k)
    value = m * unit
    return {"value": value, "digits": k, "lo": value - unit / 2, "hi": value + unit / 2}


def read(text):
    s = scan(text)
    if isinstance(s, str):
        return s
    return value_of(*s)


def new(value, digits):
    value = Fraction(value)
    if digits > MAX_SHOWN_DIGITS - 1:
        return "OutsideDomain"
    scaled = value * 10**digits
    if scaled.denominator != 1:
        return "OutsideDomain"
    if abs(scaled.numerator) >= 10**MAX_SHOWN_DIGITS:
        return "OutsideDomain"
    return value_of(scaled.numerator, digits)


def decimal(value, digits):
    m = Fraction(value) * 10**digits
    assert m.denominator == 1
    m = m.numerator
    sign = "-" if m < 0 else ""
    body = str(abs(m)).rjust(digits + 1, "0")
    if digits == 0:
        return sign + body
    return sign + body[:-digits] + "." + body[-digits:]


def against(lo, hi, q):
    if hi < q:
        return "below"
    if lo >= q:
        return "at-or-above"
    return "cannot-tell"


def shown_bytes(v):
    lines = ["num-shown", f"value {show(v['value'])}", f"digits {v['digits']}", f"lo {show(v['lo'])}",
             f"hi {show(v['hi'])}"]
    return "".join(line + "\n" for line in lines).encode("utf-8")


def verify_reading(text, q, lo, hi, side):
    """The name of the refusal, or True when the reading holds and False when it does not."""
    v = read(text)
    if isinstance(v, str):
        return v
    if side not in SIDES:
        return "OutsideDomain"
    return v["lo"] == lo and v["hi"] == hi and against(lo, hi, q) == side


def rounds_to(x, k):
    """x rounded to k places, a tie to the even neighbour: the rule of `Rational.round`, stated directly."""
    t = Fraction(x) * 10**k
    floor = t.numerator // t.denominator
    rest = t - floor
    if rest > Fraction(1, 2) or (rest == Fraction(1, 2) and floor % 2 == 1):
        floor += 1
    return Fraction(floor, 10**k)
