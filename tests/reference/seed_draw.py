"""A plain reference for a fraction rounded onto a grid by chance and an option drawn by its weight,
`fastwsp.ground.seed.round_onto` and `choose`: the slow, obvious method, standard library only.

Written from the laws as the design states them, apart from the method: nothing here is taken from its code, and
nothing here is fast. A fraction is a `Fraction`; a refusal is the pair of its kind and its operation, such as
`("Overflow", "rational multiplication")`, or `("BudgetSpent", budget)`, returned in place of a value. The stream
is ported line by line from the design of the seeded streams. The exact fractions' own refusals, which the method
takes as they are, are ported from the crate's `Rational`, the products and sums it forms on the way included.

    word(seed, name, k)                        word k of a stream
    below(seed, name, pos, m)                  a uniform draw below m from position pos: (the draw, words read)
    round_onto(x, grid, seed, name, at)        a dict of the value, or the refusal
    rounded_bytes(value)                       the canonical bytes of a value
    choose(weights, scale, seed, name, at, budget)   a dict of the value, or the refusal
    choice_bytes(value) / digest(data)
    verify_rounded(seed, name, record) / verify_choice(weights, seed, name, record)
                                               the refusal, or whether the record is the true outcome
"""
import hashlib
from fractions import Fraction
from math import gcd

U64 = (1 << 64) - 1
I128_MAX = (1 << 127) - 1
I128_MIN = -(1 << 127)
MAX_CHOICES = 1 << 20
GAMMA = 0x9e3779b97f4a7c15
ROUND = "a rounding onto a grid"
DRAW = "a weighted draw"


def show(v):
    v = Fraction(v)
    return str(v.numerator) if v.denominator == 1 else f"{v.numerator}/{v.denominator}"


def digest(data):
    return hashlib.sha256(data).hexdigest()


# ---- the seeded stream, as the design gives it: K = mix(seed xor fnv1a(name)), word k = mix(K + (k + 1) gamma)

def mix(z):
    """Stafford's Mix13 finalizer."""
    z = ((z ^ (z >> 30)) * 0xbf58476d1ce4e5b9) & U64
    z = ((z ^ (z >> 27)) * 0x94d049bb133111eb) & U64
    return z ^ (z >> 31)


def fnv1a(name):
    h = 0xcbf29ce484222325
    for byte in name.encode("utf-8"):
        h = ((h ^ byte) * 0x100000001b3) & U64
    return h


def key(seed, name):
    return mix(seed ^ fnv1a(name))


def word(seed, name, k):
    return mix((key(seed, name) + (k + 1) * GAMMA) & U64)


class Words:
    """The words of one stream from a position, the position wrapping past 2^64 - 1 to 0."""

    def __init__(self, seed, name, at):
        self.key, self.pos, self.used = key(seed, name), at, 0

    def next(self):
        w = mix((self.key + (self.pos + 1) * GAMMA) & U64)
        self.pos = (self.pos + 1) & U64
        self.used += 1
        return w

    def below(self, m):
        limit = ((1 << 64) // m) * m
        w = self.next()
        while w >= limit:
            w = self.next()
        return w % m


def below(seed, name, pos, m):
    s = Words(seed, name, pos)
    return s.below(m), s.used


# ---- the exact fractions, with the refusals of their checked operations

def fits(n):
    return I128_MIN <= n <= I128_MAX


class Refusal(Exception):
    def __init__(self, kind, operation):
        super().__init__(kind, operation)
        self.kind, self.operation = kind, operation


def over(op):
    return Refusal("Overflow", op)


def reduce(n, d):
    g = gcd(n, d)
    n, d = n // g, d // g
    if d < 0:
        n, d = -n, -d
    if not (fits(n) and fits(d)):
        raise over("reducing a rational")
    return Fraction(n, d)


def neg(x):
    if x.numerator == I128_MIN:
        raise over("rational negation")
    return -x


def add(x, y):
    op = "rational addition"
    if y == 0:
        return x
    if x == 0:
        return y
    if x.denominator == 1 and y.denominator == 1:
        s = x.numerator + y.numerator
        if not fits(s):
            raise over(op)
        return Fraction(s)
    g = gcd(x.denominator, y.denominator)
    b, d = x.denominator // g, y.denominator // g
    p1, p2 = x.numerator * d, y.numerator * b
    if not (fits(p1) and fits(p2) and fits(p1 + p2)):
        raise over(op)
    den = x.denominator * d
    if not fits(den):
        raise over(op)
    return reduce(p1 + p2, den)


def sub(x, y):
    return add(x, neg(y))


def mul(x, y):
    op = "rational multiplication"
    if x == 0 or y == 0:
        return Fraction(0)
    if x.denominator == 1 and y.denominator == 1:
        p = x.numerator * y.numerator
        if not fits(p):
            raise over(op)
        return Fraction(p)
    g1 = max(gcd(x.numerator, y.denominator), 1)
    g2 = max(gcd(y.numerator, x.denominator), 1)
    n = (x.numerator // g1) * (y.numerator // g2)
    if not fits(n):
        raise over(op)
    d = (x.denominator // g2) * (y.denominator // g1)
    if not fits(d):
        raise over(op)
    return reduce(n, d)


def div(x, y):
    # y is never zero here; the reciprocal is reduced as a rational is
    return mul(x, reduce(y.denominator, y.numerator))


# ---- SEED-ROUND

def round_onto(x, grid, seed, name, at):
    x, grid = Fraction(x), Fraction(grid)
    if grid <= 0:
        return ("OutsideDomain", ROUND)
    try:
        t = div(x, grid)
    except Refusal as r:
        return (r.kind, r.operation)
    b = t.denominator
    q = t.numerator // b
    a = t.numerator % b
    if a == 0:
        return {"x": x, "grid": grid, "low": x, "high": x, "chance": Fraction(0), "at": at, "used": 0,
                "up": False}
    try:
        low = mul(Fraction(q), grid)
        high = mul(Fraction(q + 1), grid)
    except Refusal as r:
        return (r.kind, r.operation)
    if b > U64:
        return ("Overflow", ROUND)
    s = Words(seed, name, at)
    u = s.below(b)
    return {"x": x, "grid": grid, "low": low, "high": high, "chance": Fraction(a, b), "at": at,
            "used": s.used, "up": u < a}


def rounded_bytes(v):
    lines = ["seed-rounded", f"x {show(v['x'])}", f"grid {show(v['grid'])}", f"low {show(v['low'])}",
             f"high {show(v['high'])}", f"chance {show(v['chance'])}", f"at {v['at']}", f"used {v['used']}",
             f"up {'yes' if v['up'] else 'no'}"]
    return "".join(line + "\n" for line in lines).encode("utf-8")


def rounded_refused(x, grid, low, high, chance, at, used, up):
    """Whether the constructor refuses these fields."""
    chance = Fraction(chance)
    if Fraction(grid) <= 0 or not (0 <= chance < 1):
        return True
    if chance == 0 and (used != 0 or up):
        return True
    return chance != 0 and used == 0


def verify_rounded(seed, name, record):
    """The refusal, or True when the record is the true outcome of its own x, grid and at, and False otherwise."""
    true = round_onto(record["x"], record["grid"], seed, name, record["at"])
    if isinstance(true, tuple):
        return true
    return all(true[f] == record[f] for f in ("low", "high", "chance", "used", "up"))


# ---- SEED-CHOICE

class Spent(Exception):
    pass


def ratios(weights, scale):
    """The weights' chances of acceptance as fractions (plain) or their gaps below the largest (exp), or the
    refusal, in the order the method refuses."""
    n = len(weights)
    if n == 0 or n > MAX_CHOICES:
        return ("OutsideDomain", DRAW)
    weights = [Fraction(w) for w in weights]
    if scale == "plain":
        if any(w < 0 for w in weights):
            return ("OutsideDomain", DRAW)
        if all(w == 0 for w in weights):
            return ("OutsideDomain", DRAW)
    top = max(weights)
    out = []
    for w in weights:
        try:
            if scale == "plain":
                r = div(w, top)
            else:
                r = Fraction(0) if w == top else sub(top, w)
        except Refusal as e:
            return (e.kind, e.operation)
        if r.denominator > U64:
            return ("Overflow", DRAW)
        out.append(r)
    return out


def choose(weights, scale, seed, name, at, budget):
    rs = ratios(weights, scale)
    if isinstance(rs, tuple):
        return rs
    n = len(rs)
    s = Words(seed, name, at)
    count = {"draws": 0}

    def uniform(m):
        if count["draws"] == budget:
            raise Spent()
        count["draws"] += 1
        return s.below(m)

    def flip(g, k):
        a, b = g.numerator, g.denominator
        if a < b and uniform(b) >= a:
            return 0
        if k == 1:
            return 1
        return 1 if uniform(k) == 0 else 0

    def coin(g):
        if g == 0:
            return 1
        if g <= 1:
            k = 1
            while flip(g, k) == 1:
                k += 1
            return k % 2
        whole = g.numerator // g.denominator
        for _ in range(whole):
            if coin(Fraction(1)) == 0:
                return 0
        return coin(g - whole)

    refused = 0
    try:
        while True:
            i = uniform(n)
            r = rs[i]
            if scale == "plain":
                if r == 0:
                    ok = False
                elif r == 1:
                    ok = True
                else:
                    ok = uniform(r.denominator) < r.numerator
            else:
                ok = coin(r) == 1
            if ok:
                break
            refused += 1
    except Spent:
        return ("BudgetSpent", budget)
    return {"scale": scale, "options": n, "index": i, "at": at, "used": s.used, "draws": count["draws"],
            "refused": refused}


def choice_bytes(v):
    lines = ["seed-choice", f"scale {v['scale']}", f"options {v['options']}", f"at {v['at']}", f"used {v['used']}",
             f"draws {v['draws']}", f"refused {v['refused']}", f"index {v['index']}"]
    return "".join(line + "\n" for line in lines).encode("utf-8")


def choice_refused(scale, options, index, at, used, draws, refused):
    """Whether the constructor refuses these fields."""
    if options == 0 or options > MAX_CHOICES or index >= options:
        return True
    return draws == 0 or used < draws or refused >= draws


def verify_choice(weights, seed, name, record):
    """The refusal, or True when the record is the true outcome of its own scale and at, and False otherwise."""
    rs = ratios(weights, record["scale"])
    if isinstance(rs, tuple):
        return rs
    if record["options"] != len(weights):
        return False
    true = choose(weights, record["scale"], seed, name, record["at"], record["draws"])
    if isinstance(true, tuple):
        return False
    return all(true[f] == record[f] for f in ("index", "used", "draws", "refused"))
