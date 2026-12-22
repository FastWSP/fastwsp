"""tools/cds.py: the capability index and its Core Determinism Score (CDS), rendered from the crate.

Every number comes from the installed fastwsp package, whose fastwsp.registry is the Rust crate's
fastwsp::registry, and from lib/js/js/api.js, which places the npm package's names. This file holds only
words: what each CDS level and band means, the worked examples, the readings that settle how code is scored, and how
the tables are laid out. CAPABILITIES.csv holds both kinds of column: the index, rendered from the crate, and the
second scoring, which is data written once. This file renders the first, carries the second from the file itself, and
checks it against the crate before it renders LLD §4.5 from it.

    python tools/cds.py                          print every block a coverage document quotes
    python tools/cds.py --check DOC.md           confirm DOC.md quotes each block verbatim and names every code
    python tools/cds.py --readme FILE...         rewrite the generated index section of each README
    python tools/cds.py --readme-check FILE...   confirm each README's generated index section is current
    python tools/cds.py --csv FILE               write the whole index and the second scoring as one CSV
    python tools/cds.py --csv-check FILE         confirm the CSV is what the crate renders, beside the second scoring
    python tools/cds.py --rustdoc                write the crate's index and levels pages, lib/rust/doc/*.md
    python tools/cds.py --rustdoc-check          confirm both pages are what the crate renders

Run it with the Python that has fastwsp installed (tools/gate.sh builds it into the local virtualenv).
"""
import csv
import importlib
import io
import json
import re
import sys
from pathlib import Path

import fastwsp
from fastwsp import registry

# ---------------------------------------------------------------------------------------------------------------
# The words. The levels and their points are the crate's; what they mean is said here.
# ---------------------------------------------------------------------------------------------------------------
GUARANTEE = {  # class letter: (word, meaning); the points come from the crate
    "E": ("exact", "The output is the mathematical answer: an equality, with no tolerance."),
    "C": ("certified", "The output is a sound enclosure or a proof. It is never wrong, but it may be "
                       "loose, or answer \"unknown\"."),
    "B": ("bounded", "Right within a stated error, or complete only within a declared class."),
    "S": ("seeded", "A random procedure, reproducible from the seed. Its meaning is a distribution."),
    "O": ("open", "Decided by a programmer outside the crate. fastwsp hosts it, measures it and records it."),
}
CHECK = {  # K points: meaning
    25: "**An independent check**: cheaper than producing the output, and trusting nothing of the "
        "producer. Examples: recount, re-evaluate, verify a certificate.",
    18: "**Exhaustive**: only by enumerating a finite domain or a finite class.",
    10: "**Statistical**: only across repeats or seeds, with a standard error.",
    0: "No check.",
}
COST = {  # C points: meaning
    20: "Linear in the size of the input: weights, characters or table points.",
    15: "Polynomial.",
    8: "Exponential in one declared small parameter (input bits, unstable units, a size cap), and "
       "polynomial otherwise.",
    0: "No law: the cost is whatever a programmer spends within the budget.",
}
SCOPE = {  # S points: meaning
    15: "The whole core class: every feed-forward network of NB §1.1, both activations, every architecture.",
    10: "A declared subclass: ReLU only, tanh only, integer inputs, or a finite domain.",
    5: "One construction family: the networks the compiler writes, or the four planted faults.",
    0: "One convention: it relies on a layout that the symmetries destroy.",
}
BAND_MEANING = {
    "Law": "Ships as a law: exact, cheap and general. A failure is a bug.",
    "Proof": "Exact or certified, but costlier or narrower. A failure is a bug in its domain.",
    "Bound": "Guaranteed within a declared error or class. The declaration is part of the API.",
    "Trial": "Judged across seeds and repeats. Its result is a distribution with a spread.",
    "Frontier": "An interface. The content belongs to whoever plugs in.",
}
EXAMPLES = [  # code, short name, reading
    ("COUNT-PARAMS", "the parameter-count law",
     "Exact. Anyone can recount it. Linear. Holds for every network."),
    ("BOUND-BRANCH-AND-BOUND", "the complete bound",
     "Exact, with an independently checkable certificate. Exponential in the number of unstable units. ReLU only."),
    ("READ-POSITION", "the position reader",
     "Exact on what it reads, but it relies on the compiler's unit order: it reads none of the symmetric "
     "copies (NB §13, takeaway 4). **It exists as the control the structure reader must beat.**"),
    ("READ-GENERAL", "the general reader",
     "Bounded: its rule list is the least within a declared cap, not globally. A second party confirms it only "
     "at every point of the table. Exponential in the cap. ReLU on a finite integer domain."),
    ("ARM-RANDOM-SEARCH", "random search under a budget",
     "Seeded: what it gains is a distribution, known only across seeds. The budget times an edit and a scoring. "
     "A tanh layer is refused on a curve."),
    ("SOCKET-PROGRAMMER", "the programmer interface",
     "Open. The host's verdict on the answer is recounted exactly. Its cost is whatever the programmer spends. "
     "Scored exactly, on class tables."),
]
READINGS = {  # name: (component, words); LLD §4.4 states them, and a ruling of the second scoring cites them
    "entry": ("G", "The guarantee is that of the entry's own output: what its functions return, not what a caller "
                   "makes of it."),
    "seeded": ("G", "A procedure driven by a seed is seeded (S) when its output is a sample whose meaning is a "
                    "distribution, and exact (E) when the seed only chooses among outputs that each keep the exact "
                    "promise."),
    "proved": ("G", "An output that is right whenever it answers, but may answer none or leave what it cannot prove, "
                    "is certified (C)."),
    "recompute": ("K", "K is 25 when a second party computes the output again without the producer: a count, a "
                       "closed form, a construction written again, a certificate."),
    "every": ("K", "K is 18 when the output is a claim about every point of a finite domain or every member of a "
                   "finite class, which no construction gives."),
    "sample": ("K", "K is 10 when the output is a sample."),
    "verdict": ("K", "An open output's K is that of the host's verdict on it, which a second party recounts "
                     "exactly (25)."),
    "pass": ("C", "Linear counts one pass over each input, and a pass of the network for each point or statement "
                  "is one pass."),
    "depth": ("C", "Depth is part of the shape: a copy or a lookup once for each layer adds nothing."),
    "sort": ("C", "A sort counts as linear."),
    "repeat": ("C", "A pass repeated for each unit, pair, candidate or removed unit, a product of declared counts, "
                    "or a matrix product is polynomial (15)."),
    "grid": ("C", "Visiting every point of the product of the inputs' value lists is exponential in the number of "
                  "inputs (8)."),
    "open-cost": ("C", "An open capability's cost is the programmer's: no law (0)."),
    "refusal": ("S", "The scope follows the refusals: a capability that refuses a tanh layer in any case is scoped "
                     "to a subclass (10), whatever its method covers."),
    "mode": ("S", "A tanh layer taken only in float mode, where no exact guarantee holds, does not widen the "
                  "scope."),
    "finite": ("S", "Whole-number inputs, finite tables and a closed set the crate names are a declared "
                    "subclass (10)."),
    "family": ("S", "The networks one construction writes, or named families the crate compiles, are one "
                    "family (5)."),
    "no-refusal": ("S", "A capability that refuses no network of the core class covers it (15)."),
}
COMPONENT = {"G": "the guarantee", "K": "checkability", "C": "the cost law", "S": "the scope"}
RULING = {  # how a disagreement of the second scoring was settled: meaning
    "first": "The first score stands against the second, for the reason given.",
    "second": "The second score is taken: the code, read by the reading cited, decides it.",
    "reading": "A reading gives a score that neither scorer gave.",
    "code": "The code changed: the second scoring found a defect, and the changed code decides.",
}
README_BEGIN = "<!-- fastwsp:index:begin (generated by tools/cds.py --readme; do not edit by hand) -->"
README_END = "<!-- fastwsp:index:end -->"
# The README is also the crates.io, PyPI and npm page, so it links into the repository by absolute URL.
REPO_URL = "https://github.com/FastWSP/fastwsp/blob/main/"
NOTEBOOK_NAME = "FASTWSP-NOTEBOOK.ipynb"
NOTEBOOK_URL = REPO_URL + NOTEBOOK_NAME
NOTEBOOK_CHECK = re.compile(r'@check\(\s*"\w+"((?:\s*,\s*"[A-Z0-9-]+")*)')
SPEC_URL = REPO_URL + "FASTWSP-SPEC-LLD.md"
CSV_NAME = "CAPABILITIES.csv"
# The second scoring's columns: data written once, carried by CAPABILITIES.csv after the index's columns.
SECOND_COLUMNS = ["code", "exposed",
                  "first_class", "first_K", "first_C", "first_S", "first_CDS",
                  "second_class", "second_K", "second_C", "second_S", "second_CDS",
                  "second_reason_G", "second_reason_K", "second_reason_C", "second_reason_S",
                  "settled_G", "settled_K", "settled_C", "settled_S"]
SETTLED = re.compile(r"^(first|second|reading|code): (.+?)(?: \(([a-z-]+(?:, [a-z-]+)*)\))?$")
ROOT = Path(__file__).resolve().parents[1]
JS_API = ROOT / "lib" / "js" / "js" / "api.js"
JS_TYPES = JS_API.with_name("index.d.ts")
CSV_COLUMNS = ["code", "stratum", "module", "name", "entry", "class", "G", "K", "C", "S", "CDS", "band", "anchor",
               "status", "credit", "method", "relation", "departure", "rests_on", "carries", "checked_by", "level"]


# ---------------------------------------------------------------------------------------------------------------
# The crate's data
# ---------------------------------------------------------------------------------------------------------------
class Index:
    def __init__(self):
        self.caps = registry.capabilities()
        self.strata = registry.strata()
        self.bands = registry.bands()
        self.groups = registry.conformance()
        self.order = [s.name for s in self.strata]
        self.modules = [m for s in self.strata for m in s.modules]
        self.stratum_of = {m: s.name for s in self.strata for m in s.modules}
        self.points = {c.guarantee: c.g for c in self.caps}
        for letter in GUARANTEE:
            assert letter in self.points, f"class {letter} has a meaning but no capability in the crate"
        for c in self.caps:
            assert c.guarantee in GUARANTEE and c.k in CHECK and c.c in COST and c.s in SCOPE, c.code
        for b in self.bands:
            assert b.name in BAND_MEANING, b.name

    def code_pattern(self):
        """A capability code in running text: a module prefix, then capital words joined by dashes."""
        prefixes = "|".join(sorted((m.upper() for m in self.modules), key=len, reverse=True))
        return re.compile(rf"\b(?:{prefixes})-[A-Z0-9]+(?:-[A-Z0-9]+)*\b")

    def by_stratum(self, st):
        return [c for c in self.caps if c.stratum == st]

    def mean(self, caps):
        return sum(c.cds for c in caps) / len(caps)

    def checks(self):
        return sum(g.total for g in self.groups)


def below(caps, code):
    """Every capability that `code` rests on, directly or through others; `caps` maps each code to its capability."""
    seen, stack = set(), list(caps[code].rests_on)
    while stack:
        b = stack.pop()
        if b not in seen:
            seen.add(b)
            stack.extend(caps[b].rests_on)
    return seen


def levels(caps):
    """Each capability's level, as Parnas defines levels over a loop-free uses relation (Proc. 3rd ICSE, 1978, p. 269):
    level 0 rests on nothing, and level i on something of level i - 1 and nothing higher. A ValueError names the
    capabilities that rest on one another, or on those that do."""
    caps, level = list(caps), {}
    while len(level) < len(caps):
        ready = [c for c in caps if c.code not in level and all(b in level for b in c.rests_on)]
        if not ready:
            left = ", ".join(c.code for c in caps if c.code not in level)
            raise ValueError(f"{left} rest on one another, or on those that do")
        for c in ready:
            level[c.code] = 1 + max((level[b] for b in c.rests_on), default=-1)
    return {c.code: level[c.code] for c in caps}


def reduction(caps):
    """The tree: what each capability rests on directly, less each edge that a longer path implies. For a relation
    without loops it is unique, the transitive reduction (Aho, Garey & Ullman, SIAM J. Comput. 1(2), 1972,
    Theorem 1, p. 132)."""
    caps = {c.code: c for c in caps}
    levels(caps.values())
    reach = {a: below(caps, a) for a in caps}
    return {a: tuple(b for b in c.rests_on if not any(b in reach[x] for x in c.rests_on if x != b))
            for a, c in caps.items()}


def words(n):
    return ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"][n] if n < 10 else str(n)


def join_and(items):
    return items[0] if len(items) == 1 else ", ".join(items[:-1]) + " and " + items[-1]


def anchor(a, prefix="§"):
    is_ext = a.startswith("ext ")
    s = ", ".join(x if x.startswith("P") else prefix + x for x in (a[4:] if is_ext else a).split(", "))
    return "ext of " + s if is_ext else s


# ---------------------------------------------------------------------------------------------------------------
# Tables
# ---------------------------------------------------------------------------------------------------------------
def strata_table(ix):
    t = ["| # | Stratum | The question it answers | Modules | Caps | Mean CDS |", "|--:|---|---|---|--:|--:|"]
    for s in ix.strata:
        caps = ix.by_stratum(s.name)
        t.append(f"| {s.rank} | **{s.name}** | {s.question} | {' '.join(f'`{m}`' for m in s.modules)} | "
                 f"{len(caps)} | {ix.mean(caps):.1f} |")
    return "\n".join(t)


def component_tables(ix):
    out = [("§4.1 G", "\n".join(["| Class | G | Meaning |", "|:-:|--:|---|"]
                                 + [f"| **{k}** {word} | {ix.points[k]} | {meaning} |"
                                    for k, (word, meaning) in GUARANTEE.items()]))]
    for letter, table in (("K", CHECK), ("C", COST), ("S", SCOPE)):
        out.append((f"§4.1 {letter}", "\n".join([f"| {letter} | Meaning |", "|--:|---|"]
                                                + [f"| {p} | {m} |" for p, m in table.items()])))
    return out


def bands_table(ix):
    t = ["| Band | CDS | What it means for fastwsp | Count |", "|---|---|---|--:|"]
    for i, b in enumerate(ix.bands):
        lows = [x.low for x in ix.bands]
        rng = f"≥ {b.low}" if i == 0 else f"< {lows[i - 1]}" if i == len(lows) - 1 else f"{b.low}–{lows[i - 1] - 1}"
        t.append(f"| **{b.name}** | {rng} | {BAND_MEANING[b.name]} | {sum(c.band == b.name for c in ix.caps)} |")
    return "\n".join(t)


def examples_table(ix):
    t = ["| Capability | G | K | C | S | CDS | Reading |", "|---|--:|--:|--:|--:|--:|---|"]
    for code, short, reading in EXAMPLES:
        c = next(x for x in ix.caps if x.code == code)
        t.append(f"| {code}, {short} | {c.g} | {c.k} | {c.c} | {c.s} | **{c.cds}** | {reading} |")
    return "\n".join(t)


def readings_list():
    out = []
    for letter, title in COMPONENT.items():
        out.append(f"- **{letter}, {title}.**")
        out += [f"  - **{name}.** {words}" for name, (comp, words) in READINGS.items() if comp == letter]
    return "\n".join(out)


# ---------------------------------------------------------------------------------------------------------------
# The second scoring: data, checked against the crate
# ---------------------------------------------------------------------------------------------------------------
def second_scoring(ix, text=None):
    """The rows of the second scoring, each with its first, second and final scores as dicts of G, K, C and S.

    Refused with a ValueError naming every fault: a capability missing, repeated or out of the registry's order; a
    score outside the tables or a sum that is not its components; a ruling missing where the first, the second and
    the final score do not all agree, or present where they do; a ruling of a kind that does not fit the three; and a
    reading cited that LLD §4.4 does not name for that component.
    """
    if text is None:
        text = (ROOT / CSV_NAME).read_text(encoding="utf-8")
    rows = list(csv.DictReader(io.StringIO(text)))
    faults = []
    if not rows or list(rows[0]) != CSV_COLUMNS + SECOND_COLUMNS[1:]:
        raise ValueError(f"{CSV_NAME}: the columns are not {', '.join(CSV_COLUMNS + SECOND_COLUMNS[1:])}")
    rows = [{k: r[k] for k in SECOND_COLUMNS} for r in rows]
    if [r["code"] for r in rows] != [c.code for c in ix.caps]:
        faults.append("the rows are not the registry's capabilities, once each and in its order")
    final = {c.code: {"G": c.guarantee, "K": c.k, "C": c.c, "S": c.s} for c in ix.caps}
    for r in rows:
        code = r["code"]
        if code not in final:
            continue
        r["final"] = final[code]
        if r["exposed"] not in ("", "yes"):
            faults.append(f"{code}: exposed is yes or empty")
        for who in ("first", "second"):
            try:
                s = {"G": r[who + "_class"], "K": int(r[who + "_K"]), "C": int(r[who + "_C"]),
                     "S": int(r[who + "_S"])}
                total = int(r[who + "_CDS"])
            except ValueError:
                faults.append(f"{code}: a {who} score that is not a number")
                continue
            if s["G"] not in GUARANTEE or s["K"] not in CHECK or s["C"] not in COST or s["S"] not in SCOPE:
                faults.append(f"{code}: a {who} score outside the tables of §4.1")
            elif ix.points[s["G"]] + s["K"] + s["C"] + s["S"] != total:
                faults.append(f"{code}: the {who} CDS {total} is not the sum of its components")
            r[who] = s
        if "first" not in r or "second" not in r:
            continue
        for comp in "GKCS":
            a, b, f = r["first"][comp], r["second"][comp], r["final"][comp]
            cell = r["settled_" + comp]
            if a == b == f:
                if cell:
                    faults.append(f"{code} {comp}: a ruling where the first, the second and the final score agree")
                continue
            m = SETTLED.match(cell)
            if not m:
                faults.append(f"{code} {comp}: first {a}, second {b}, final {f}, and no ruling of the form "
                              f"`<ruling>: <fact> (<readings>)`")
                continue
            kind, names = m.group(1), m.group(3).split(", ") if m.group(3) else []
            if not {"first": f == a != b, "second": f == b != a, "reading": f not in (a, b), "code": True}[kind]:
                faults.append(f"{code} {comp}: a ruling of {kind} does not fit first {a}, second {b}, final {f}")
            if kind != "code" and not names:
                faults.append(f"{code} {comp}: a ruling of {kind} cites no reading")
            wrong = [n for n in names if READINGS.get(n, ("",))[0] != comp]
            if wrong:
                faults.append(f"{code} {comp}: cites {', '.join(wrong)}, not a reading of {comp} (§4.4)")
    if faults:
        raise ValueError(f"{CSV_NAME}:\n" + "\n".join(faults))
    return rows


def score_text(ix, s):
    return f"{s['G']}/{s['K']}/{s['C']}/{s['S']} = {ix.points[s['G']] + s['K'] + s['C'] + s['S']}"


def agreement_table(ix, rows):
    def same(x, y, comps):
        return sum(all(r[x][c] == r[y][c] for c in comps) for r in rows)
    t = ["| | G | K | C | S | All four |", "|---|--:|--:|--:|--:|--:|"]
    for label, x, y in (("The second agrees with the first", "second", "first"),
                        ("The final score agrees with the first", "final", "first"),
                        ("The final score agrees with the second", "final", "second")):
        t.append(f"| {label} | " + " | ".join(str(same(x, y, c)) for c in ("G", "K", "C", "S", "GKCS")) + " |")
    return "\n".join(t)


def agreement_figures(ix, rows):
    def mean(who):
        return sum(ix.points[r[who]["G"]] + r[who]["K"] + r[who]["C"] + r[who]["S"] for r in rows) / len(rows)
    exposed = [r for r in rows if r["exposed"]]
    others = [r for r in rows if not r["exposed"]]

    def whole(rs):
        return sum(r["first"] == r["second"] for r in rs)
    return [
        f"The mean CDS is {mean('first'):.1f} by the first scoring, {mean('second'):.1f} by the second and "
        f"{mean('final'):.1f} as settled.",
        f"Of the {len(exposed)} capabilities marked exposed, the second scoring agrees with the first on all four "
        f"components for {whole(exposed)}; of the other {len(others)}, for {whole(others)}.",
    ]


def rulings_table(rows):
    n = {k: sum(r["settled_" + c].startswith(k + ":") for r in rows for c in "GKCS") for k in RULING}
    t = ["| Ruling | What it means | Components |", "|---|---|--:|"]
    t += [f"| **{k}** | {meaning} | {n[k]} |" for k, meaning in RULING.items()]
    return "\n".join(t)


def disagreements_table(ix, rows):
    t = ["| Capability | First | Second | Final | How it was settled |", "|---|---|---|---|---|"]
    for r in rows:
        settled = [f"**{c}** {r['settled_' + c]}" for c in "GKCS" if r["settled_" + c]]
        if settled:
            t.append(f"| {r['code']} | {score_text(ix, r['first'])} | {score_text(ix, r['second'])} | "
                     f"{score_text(ix, r['final'])} | {' · '.join(settled)} |")
    return "\n".join(t)


def index_table(ix, st, heading, anchor_header="NB", mark=False):
    rows = ix.by_stratum(st)
    t = [heading, "",
         f"| Code | Capability | Rust entry (`fastwsp::{st}::`…) | Class | G·K·C·S | CDS | {anchor_header} | Credit |",
         "|---|---|---|:-:|:-:|--:|---|---|"]
    for c in rows:
        code = f"{c.code} ✓" if mark and c.status == "implemented" else c.code
        entry = ", ".join(f"`{p}`" for p in c.entry)
        t.append(f"| {code} | {c.name} | {entry} | {c.guarantee} | {c.g}·{c.k}·{c.c}·{c.s} | "
                 f"**{c.cds}** | {anchor(c.anchor)} | {c.credit} |")
    return "\n".join(t)


def methods_table(ix):
    """Every capability that computes a published method: the method, as published or extended, and the departure."""
    t = ["| Code | Published method | Relation | Departure | Credit |", "|---|---|---|---|---|"]
    for c in ix.caps:
        if c.relation != "own":
            t.append(f"| {c.code} | {c.method} | {c.relation} | {c.departure} | {c.credit} |")
    return "\n".join(t)


def js_placed(ix):
    """The names the npm package carries, by (stratum, module): each `name: m.flat` js/api.js places inside
    `module: { ... }` inside a stratum, and each type js/index.d.ts declares with no value beside it, a record the
    module gives, as Rust's struct is."""
    text = JS_API.read_text(encoding="utf-8")
    placed = {}
    for stratum, body in re.findall(r"export const (\w+) = frozen\(\{(.*?)\}\);", text, re.S):
        for module, entries in re.findall(r"(\w+): \{([^}]*)\}", body):
            assert ix.stratum_of.get(module) == stratum, f"api.js places {stratum}.{module}"
            placed[(stratum, module)] = re.findall(r"(\w+): m\.", entries)
    stratum = module = None
    types, values = set(), set()
    for line in JS_TYPES.read_text(encoding="utf-8").splitlines():
        if top := re.match(r"export declare namespace (\w+)", line):
            stratum, module = top.group(1), None
        elif inner := re.match(r"  namespace (\w+)", line):
            module = inner.group(1)
        elif stratum and module and (entry := re.match(r"    (type|const) (\w+)", line)):
            (types if entry.group(1) == "type" else values).add((stratum, module, entry.group(2)))
    for stratum, module, name in sorted(types - values):
        assert ix.stratum_of.get(module) == stratum, f"index.d.ts declares {stratum}.{module}"
        placed.setdefault((stratum, module), []).append(name)
    return placed


def js_coverage(ix):
    """Per stratum: the names JavaScript places, the Python package's names, and each module's (placed, Python)."""
    placed = js_placed(ix)
    out = []
    for s in ix.strata:
        modules = [(m, len(placed.get((s.name, m), [])),
                    len(importlib.import_module(f"fastwsp.{s.name}.{m}").__all__)) for m in s.modules]
        out.append((s.name, modules))
    return out


def js_table(ix):
    """Per stratum, the names JavaScript carries; a module in part or not yet has its column only while there is one."""
    coverage = js_coverage(ix)
    whole = all(js == py for _, modules in coverage for _, js, py in modules)
    t = (["| Stratum | Names in JavaScript | Modules |", "|---|--:|---|"] if whole else
         ["| Stratum | Names in JavaScript | Modules in full | In part | Not yet |", "|---|--:|---|---|---|"])
    for stratum, modules in coverage:
        full = [f"`{m}`" for m, js, py in modules if js == py]
        part = [f"`{m}` ({js} of {py})" for m, js, py in modules if 0 < js < py]
        none = [f"`{m}`" for m, js, py in modules if js == 0]
        names = f"{sum(js for _, js, _ in modules)} of {sum(py for _, _, py in modules)}"
        row = f"| **{stratum}** | {names} | {' '.join(full) or '—'} |"
        t.append(row if whole else row + f" {', '.join(part) or '—'} | {' '.join(none) or '—'} |")
    return "\n".join(t)


# ---------------------------------------------------------------------------------------------------------------
# A coverage document: the blocks it quotes verbatim
# ---------------------------------------------------------------------------------------------------------------
def levels_list(ix):
    """Parnas's levels, each with its capabilities in index order."""
    level = levels(ix.caps)
    return "\n".join(f"- **Level {n} ({len(codes)}):** {', '.join(codes)}"
                     for n in range(max(level.values()) + 1)
                     for codes in [[c.code for c in ix.caps if level[c.code] == n]])


def tree_table(ix):
    """Every capability: its level, what it rests on in the tree and through it, what it carries, what checks it."""
    level, tree = levels(ix.caps), reduction(ix.caps)
    t = ["| Code | Level | Rests on: the tree | and through it | Carries | Checked by |", "|---|--:|---|---|---|---|"]
    for c in ix.caps:
        implied = [b for b in c.rests_on if b not in tree[c.code]]
        t.append(f"| {c.code} | {level[c.code]} | {', '.join(tree[c.code])} | {', '.join(implied)} | "
                 f"{', '.join(c.carries)} | {', '.join(c.checked_by)} |")
    return "\n".join(t)


def edge_figure(ix):
    level, tree = levels(ix.caps), reduction(ix.caps)
    rests = sum(len(c.rests_on) for c in ix.caps)
    return (f"The {len(ix.caps)} capabilities declare {rests} edges they rest on, {sum(map(len, tree.values()))} of "
            f"them in the tree; {sum(len(c.carries) for c in ix.caps)} they carry; and "
            f"{sum(len(c.checked_by) for c in ix.caps)} to a capability that checks them. They fall into "
            f"{max(level.values()) + 1} levels.")


def blocks(ix):
    out = []
    scores = [c.cds for c in ix.caps]
    classes = {k: sum(c.guarantee == k for c in ix.caps) for k in GUARANTEE}
    ext = [c for c in ix.caps if c.extension]
    relation = {r: sum(c.relation == r for c in ix.caps) for r in ("as published", "extended", "own")}
    band_n = {b.name: sum(c.band == b.name for c in ix.caps) for b in ix.bands}
    smean = {st: ix.mean(ix.by_stratum(st)) for st in ix.order}

    low = [c for c in ix.caps if c.cds < 80]
    low_by = [f"{st} ({n})" for st in ix.order for n in [sum(c.stratum == st for c in low)] if n]
    tail = ix.order[-2:]
    others = [smean[st] for st in ix.order if st not in tail]
    stdlib = [m for m in ix.modules if m in getattr(sys, "stdlib_module_names", ())]
    figures = [
        "**" + " → ".join(ix.order) + "**",
        f"The {len(ix.modules)} modules have unique one-word names.",
        f"**{len(ix.caps)} capabilities.**",
        f"By guarantee: {classes['E']} are exact, {classes['C']} certified, {classes['B']} bounded, "
        f"{classes['S']} seeded and {classes['O']} open.",
        f"By origin: {len(ix.caps) - len(ext)} trace to a section of the notebook, and {len(ext)} are "
        f"extensions derived from one",
        f"By method: {relation['as published']} compute a published method as published, "
        f"{relation['extended']} extend one with the departure named, and {relation['own']} are fastwsp's own",
        f"The mean is **{sum(scores) / len(scores):.1f}**.",
        "**" + " · ".join(f"{b.name} {band_n[b.name]}" for b in ix.bands) + "**",
        f"the {tail[0]} stratum averages {smean[tail[0]]:.1f} and the {tail[1]} stratum {smean[tail[1]]:.1f}. "
        f"Every other stratum averages {int(min(others))} or more.",
        f"The notebook's **{ix.checks()} checks**",
        f"{green_checks(ix)} of {ix.checks()} are green",
        f"All {len(low)} capabilities scoring below 80 are in {join_and(low_by)}.",
        f"{words(len(stdlib)).capitalize()} module names, {join_and([f'`{m}`' for m in stdlib])}, coincide with "
        f"Python standard-library modules. They are reached only as "
        f"{join_and([f'`fastwsp.{ix.stratum_of[m]}.{m}`' for m in stdlib])} and are never star-exported, "
        f"so nothing is shadowed.",
    ]
    out += [("figure", f) for f in figures]
    out.append(("§3.1 strata", strata_table(ix)))
    out += component_tables(ix)
    out.append(("§4.2 bands", bands_table(ix)))
    out.append(("§4.3 examples", examples_table(ix)))
    out.append(("§4.4 readings", readings_list()))
    second = second_scoring(ix)
    out.append(("§4.5 agreement", agreement_table(ix, second)))
    out += [("§4.5 figure", f) for f in agreement_figures(ix, second)]
    out.append(("§4.5 rulings", rulings_table(second)))
    out.append(("§4.5 disagreements", disagreements_table(ix, second)))
    for i, st in enumerate(ix.order, 1):
        rows = ix.by_stratum(st)
        out.append((f"§5.{i} {st}", index_table(
            ix, st, f"### 5.{i} {st}: {len(rows)} capabilities, mean CDS {smean[st]:.1f}")))

    t = [f"These are the same {len(ix.caps)} capabilities, ordered by CDS.", ""]
    ranked = sorted(ix.caps, key=lambda c: (-c.cds, ix.order.index(c.stratum), ix.caps.index(c)))
    for b in ix.bands:
        members = [c for c in ranked if c.band == b.name]
        t.append(f"- **{b.name} ({len(members)})**")
        for score in sorted({c.cds for c in members}, reverse=True):
            t.append(f"  - **{score}:** " + ", ".join(c.code for c in members if c.cds == score))
    out.append(("§5.8 order", "\n".join(t)))
    out.append(("§5.9 figure", edge_figure(ix)))
    out.append(("§5.9 levels", levels_list(ix)))
    out.append(("§5.9 tree", tree_table(ix)))
    out.append(("§6.10 javascript", js_table(ix)))
    out.append(("§7.4 methods", methods_table(ix)))
    out.append(("§9.1 examples", examples_figure(ix)))

    sizes = ", ".join(f"{g.name} {g.checks[0]}" if len(g.checks) == 1 else
                      f"{g.name} {' + '.join(map(str, g.checks))} = {g.total}" for g in ix.groups)
    out.append(("§8 group sizes",
                f"**Group sizes.** Group nbNN ports the checks of NB chapter NN: {sizes}. That makes "
                f"{ix.checks()}, the number the notebook's last cell prints."))
    return out


def check(ix, path):
    with open(path, encoding="utf-8") as f:
        doc = f.read()
    bs = blocks(ix)
    missing = [name + ": " + text.splitlines()[0][:90] for name, text in bs if text not in doc]
    codes = {c.code for c in ix.caps}
    quoted = set(ix.code_pattern().findall(doc))
    problems = missing + [f"unknown code in the document: {c}" for c in sorted(quoted - codes)] \
        + [f"capability absent from the document: {c}" for c in sorted(codes - quoted)]
    for p in problems:
        print("MISMATCH", p)
    print(f"{path}: {len(bs) - len(missing)} of {len(bs)} blocks quoted verbatim; "
          f"{len(quoted & codes)} of {len(codes)} capability codes present; "
          f"{'consistent' if not problems else 'NOT consistent'}.")
    return not problems


# ---------------------------------------------------------------------------------------------------------------
# The README: one generated section, between two markers
# ---------------------------------------------------------------------------------------------------------------
def notebook_chapters(ix, st):
    """The notebook chapters a stratum's capabilities are anchored in, as "§1, §2, P2"."""
    seen = []
    for c in ix.by_stratum(st):
        for a in (c.anchor[4:] if c.anchor.startswith("ext ") else c.anchor).split(", "):
            key = a if a.startswith("P") else a.split(".")[0]
            if key not in seen:
                seen.append(key)
    chapters = sorted((k for k in seen if not k.startswith("P")), key=int)
    problems = sorted(k for k in seen if k.startswith("P"))
    return ", ".join([f"§{k}" for k in chapters] + problems)


def green_checks(ix):
    """The notebook checks whose every named capability is implemented: the checks that run, and must hold."""
    notebook = json.loads((Path(__file__).resolve().parents[1] / NOTEBOOK_NAME).read_text(encoding="utf-8"))
    code = "\n".join("".join(c["source"]) for c in notebook["cells"] if c["cell_type"] == "code")
    done = {c.code for c in ix.caps if c.status == "implemented"}
    return sum(set(re.findall(r'"([A-Z0-9-]+)"', m.group(1))) <= done for m in NOTEBOOK_CHECK.finditer(code))


def readme_strata_table(ix):
    t = ["| Stratum | The question it answers | Modules | Capabilities | Mean CDS | Notebook |",
         "|---|---|---|--:|--:|---|"]
    for s in ix.strata:
        caps = ix.by_stratum(s.name)
        t.append(f"| **{s.name}** | {s.question} | {' '.join(f'`{m}`' for m in s.modules)} | {len(caps)} | "
                 f"{ix.mean(caps):.1f} | {notebook_chapters(ix, s.name)} |")
    return "\n".join(t)


def readme_levels(ix):
    level = levels(ix.caps)
    top = max(level.values())
    return (f"Each capability names the capabilities whose laws its own law cites, those whose values it only holds "
            f"or passes on, and those a second party runs to check it: `rests_on`, `carries` and `checked_by` "
            f"(`restsOn` and `checkedBy` in JavaScript). Resting on has no loop, so the {len(ix.caps)} capabilities "
            f"fall into {top + 1} levels, as Parnas defines them: the {sum(v == 0 for v in level.values())} of "
            f"level 0 rest on nothing, and level {top} holds "
            f"{join_and([c.code for c in ix.caps if level[c.code] == top])}. [§5.9 of the design]"
            f"({SPEC_URL}#59-how-the-capabilities-rest-on-one-another) gives each level and draws the tree.")


def readme_section(ix):
    scores = [c.cds for c in ix.caps]
    done = sum(c.status == "implemented" for c in ix.caps)
    credited = sum(bool(c.credit) for c in ix.caps)
    published = sum(c.relation != "own" for c in ix.caps)
    coverage = [x for _, modules in js_coverage(ix) for x in modules]
    js, py = sum(x[1] for x in coverage), sum(x[2] for x in coverage)
    return "\n".join([
        README_BEGIN,
        "",
        f"**Coverage:** {done} of {len(ix.caps)} capabilities implemented · {green_checks(ix)} of {ix.checks()} "
        f"notebook checks green.",
        "",
        "### Seven strata",
        "",
        "Each stratum answers one question and may use only the strata before it: "
        + " → ".join(f"`{s}`" for s in ix.order) + ". The Notebook column names the chapters of "
        f"[the notebook]({NOTEBOOK_URL}) that each stratum implements.",
        "",
        readme_strata_table(ix),
        "",
        "### The Core Determinism Score",
        "",
        "CDS = **G** + **K** + **C** + **S**, from 0 to 100: how much of a capability's result is fixed by "
        "mathematics inside the crate (its guarantee, how a second party can check it, its cost law and its "
        f"scope), and how much is decided outside it. The mean is **{sum(scores) / len(scores):.1f}**. "
        f"[The design]({SPEC_URL}#4-the-core-determinism-score-cds) defines each component. Every capability was "
        f"scored a second time, independently, and [§4.5 of the design]({SPEC_URL}#45-the-second-scoring) gives "
        f"each disagreement and how it was settled. The band says which kind of test a capability needs:",
        "",
        bands_table(ix),
        "",
        "### How the capabilities rest on one another",
        "",
        readme_levels(ix),
        "",
        "### In JavaScript",
        "",
        f"The npm package carries every one of the Python package's {py} names, and its registry as `registry`: the "
        "core compiles unchanged to WebAssembly, and a record a module gives comes as a TypeScript type, as Rust's "
        "struct is."
        if js == py else
        f"The npm package carries {js} of the Python package's {py} names. None is left out for a technical "
        f"reason: the core compiles unchanged to WebAssembly, and [the road to 1.0]({SPEC_URL}#8-the-road-to-10) "
        "brings the rest.",
        "",
        js_table(ix),
        "",
        "### The road to 1.0",
        "",
        f"What remains before 1.0.0, and the test that says when each step is done, is set out in [§8 of the design]"
        f"({SPEC_URL}#8-the-road-to-10).",
        "",
        f"The full index lists every capability with its code, scores, notebook anchor, credit and published "
        f"method ({credited} of {len(ix.caps)} rest on work that can be named, and {published} compute a published "
        f"method): [§5 of the design]({SPEC_URL}#5-capability-index), or [as CSV]({REPO_URL}{CSV_NAME}). "
        f"[§7.4]({SPEC_URL}#74-published-methods) names each method and what departs from it.",
        "",
        README_END,
    ])


def readme_parts(path):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    begin, end = text.find(README_BEGIN), text.find(README_END)
    if begin < 0 or end < begin:
        raise ValueError(f"{path}: no generated index section (expected the markers {README_BEGIN!r} … {README_END!r})")
    return text[:begin], text[begin:end + len(README_END)], text[end + len(README_END):]


def readme(ix, paths, write):
    section, stale = readme_section(ix), []
    for path in paths:
        try:
            head, current, tail = readme_parts(path)
        except (OSError, ValueError) as e:
            print(f"cds: {e}", file=sys.stderr)
            return False
        if current != section:
            stale.append(path)
            if write:
                with open(path, "w", encoding="utf-8") as f:
                    f.write(head + section + tail)
    for path in stale:
        print(("rewrote " if write else "STALE ") + path)
    if not write:
        print(f"{len(paths) - len(stale)} of {len(paths)} README index sections are current.")
    return write or not stale


# ---------------------------------------------------------------------------------------------------------------
# The crate's page on docs.rs: two generated pages, and an example on each capability's entry item
# ---------------------------------------------------------------------------------------------------------------
RUST_SRC = ROOT / "lib" / "rust" / "src"
RUSTDOC = {"index": ROOT / "lib" / "rust" / "doc" / "index.md", "levels": ROOT / "lib" / "rust" / "doc" / "levels.md"}
RUSTDOC_NOTE = "<!-- generated by tools/cds.py --rustdoc from the crate; do not edit by hand -->"
# A capability whose first entry item carries no runnable example, with the reason. The list only shrinks: a test
# refuses a capability named here that has gained one. It is empty: every capability has its example.
NO_EXAMPLE = {}
ITEM = r"^[ \t]*pub(?:\([a-z]+\))? (?:const fn|fn|struct|enum|trait|type|const|static) {}\b"
NOT_RUN = ("text", "ignore", "no_run", "compile_fail")
FEATURE = re.compile(r'^#\[cfg\(feature = "([a-z0-9_-]+)"\)\]$')


def entry_item(c):
    """Where a capability's first entry item is declared: the file, its lines, and the index of the declaration's
    line. An entry is `module::item`, `module::Type::method` (in an `impl` of the type) or `module::Enum::Variant`.
    A LookupError names an entry that is not found."""
    parts = c.entry[0].split("::")
    path = RUST_SRC / c.stratum / f"{parts[0]}.rs"
    lines = path.read_text(encoding="utf-8").splitlines()
    item = re.compile(ITEM.format(re.escape(parts[-1])))
    if len(parts) == 2:
        found = [i for i, line in enumerate(lines) if item.match(line)]
    else:
        ty = re.escape(parts[1])
        opens = [re.compile(rf"^impl(?:<[^>]*>)? (?:[\w:<>, ]+ for )?{ty}\b"), re.compile(rf"^pub enum {ty}\b")]
        inner = [item, re.compile(rf"^    {re.escape(parts[2])}\b")]
        found, inside = [], None
        for i, line in enumerate(lines):
            if line.startswith("}"):
                inside = None
            elif inside is None:
                inside = next((k for k, rx in enumerate(opens) if rx.match(line)), None)
            elif inner[inside].match(line):
                found.append(i)
    if not found:
        raise LookupError(f"{c.code}: its entry {c.entry[0]} is not declared in {path.relative_to(ROOT).as_posix()}")
    return path, lines, found[0]


def item_header(lines, i):
    """The doc lines above line `i`, without `///`, and the features its `#[cfg(feature = ...)]` attributes name."""
    doc, features = [], []
    for line in reversed(lines[:i]):
        s = line.strip()
        if s.startswith("///"):
            doc.append(s[3:])
        elif s.startswith("#["):
            features += FEATURE.findall(s)
        else:
            break
    return doc[::-1], features


def runnable(doc):
    """The runnable code blocks in doc lines: every fenced block but those marked text, ignore, no_run or
    compile_fail."""
    n, inside = 0, False
    for line in doc:
        s = line.strip()
        if s.startswith("```"):
            if not inside:
                n += not any(word in s[3:] for word in NOT_RUN)
            inside = not inside
    return n


EXAMPLE_HEADING = re.compile(r"#{1,6}\s+Examples?$")
PUB_ITEM = re.compile(r"\s*pub(?:\(crate\))?\s+(?:const\s+)?(?:fn|struct|enum|trait|type|const|static)\s+(\w+)")


def unheaded(doc):
    """The runnable code blocks in doc lines that no "# Example" heading comes before: a reader that looks for an
    item's example by its heading, as a documentation site does, would miss them."""
    n, inside, headed = 0, False, False
    for line in doc:
        s = line.strip()
        if s.startswith("```"):
            if not inside and not headed:
                n += not any(word in s[3:] for word in NOT_RUN)
            inside = not inside
        elif not inside and EXAMPLE_HEADING.match(s):
            headed = True
    return n


def unheaded_examples(src=RUST_SRC):
    """Each public item of the crate whose documentation runs an example under no "# Example" heading, as
    `path:line name`. A module's own page (`//!`) is not an item, and keeps its own headings."""
    out = []
    for path in sorted(src.rglob("*.rs")):
        body = path.read_text(encoding="utf-8").partition("#[cfg(test)]")[0]
        lines = body.split("\n")
        for i, line in enumerate(lines):
            m = PUB_ITEM.match(line)
            if m and unheaded(item_header(lines, i)[0]):
                out.append(f"{path.relative_to(src).as_posix()}:{i + 1} {m.group(1)}")
    return out


def examples(ix):
    """Each capability's runnable examples on its first entry item, by code, counted from the source."""
    out = {}
    for c in ix.caps:
        _, lines, i = entry_item(c)
        out[c.code] = runnable(item_header(lines, i)[0])
    return out


def example_problems(ix, count=None, declared=None):
    """What is wrong with the examples: a capability with none that is not declared, a declared capability that has
    one, a declared code the crate does not have, and a declaration without its reason. `count` and `declared`
    default to the source's count and NO_EXAMPLE."""
    count = examples(ix) if count is None else count
    declared = NO_EXAMPLE if declared is None else declared
    codes = [c.code for c in ix.caps]
    return ([f"{c}: no runnable example on its first entry item, and not declared" for c in codes
             if not count[c] and c not in declared]
            + [f"{c}: declared without an example, and has {count[c]}; remove it from NO_EXAMPLE" for c in codes
               if count[c] and c in declared]
            + [f"{c}: declared, and not a capability" for c in sorted(set(declared) - set(codes))]
            + [f"{c}: declared without a reason" for c, why in declared.items() if not why.strip()])


def examples_figure(ix):
    have = sum(1 for n in examples(ix).values() if n)
    if have == len(ix.caps):
        return (f"**Each of the {have} capabilities carries a runnable example** on its first entry item, a doctest "
                f"that `cargo test` runs. None is declared without one.")
    return (f"**{have} of the {len(ix.caps)} capabilities carry a runnable example** on their first entry item, each "
            f"a doctest that `cargo test` runs. {words(len(NO_EXAMPLE)).capitalize()} "
            f"{'is' if len(NO_EXAMPLE) == 1 else 'are'} declared without one, each with its reason.")


def entry_link(c):
    """The capability's code as an intra-doc link to its first entry item. An item behind a feature is linked
    through its module, with the feature named, since a build without the feature has no item to link to."""
    _, lines, i = entry_item(c)
    features = item_header(lines, i)[1]
    if features:
        module = c.entry[0].split("::")[0]
        return f"[`{c.code}`](crate::{c.stratum}::{module}) (feature `{'`, `'.join(features)}`)"
    return f"[`{c.code}`](crate::{c.stratum}::{c.entry[0]})"


def rustdoc_index(ix):
    """The front page's capability index: each stratum's question, then its capabilities, each linked to its
    entry item."""
    t = [RUSTDOC_NOTE, "", "# The capability index", "",
         f"The crate's {len(ix.caps)} capabilities, stratum by stratum. Each code links to its entry item, whose "
         f"documentation carries a runnable example. The class is what the result promises, and CDS is the Core "
         f"Determinism Score; [`registry`] says what both mean, and holds every capability as data."]
    for s in ix.strata:
        caps = ix.by_stratum(s.name)
        t += ["", f"## [`{s.name}`]", "", s.question, "", "| Code | Capability | Class | CDS |", "|---|---|---|--:|"]
        t += [f"| {entry_link(c)} | {c.name} | {GUARANTEE[c.guarantee][0]} | {c.cds} |" for c in caps]
    return "\n".join(t) + "\n"


def rustdoc_levels(ix):
    """The registry's page: Parnas's levels and the tree, as LLD §5.9 states them."""
    return "\n".join([
        RUSTDOC_NOTE, "", "# Levels and the tree", "", edge_figure(ix), "",
        "A capability rests on the capabilities its result is built from. Level 0 rests on nothing, and level i on "
        "something of level i − 1 and nothing higher (Parnas, Proc. 3rd ICSE, 1978, p. 269). The tree keeps each "
        "edge that no longer path implies, the transitive reduction (Aho, Garey & Ullman, SIAM J. Comput. 1(2), "
        "1972); the edges it drops are listed beside it.", "",
        "## The levels", "", levels_list(ix), "", "## The tree", "", tree_table(ix), ""])


def rustdoc(ix, write):
    stale = []
    for name, text in (("index", rustdoc_index(ix)), ("levels", rustdoc_levels(ix))):
        path = RUSTDOC[name]
        current = path.read_text(encoding="utf-8") if path.exists() else None
        if current != text:
            stale.append(path)
            if write:
                path.parent.mkdir(exist_ok=True)
                path.write_text(text, encoding="utf-8")
    for path in stale:
        print(("rewrote " if write else "STALE ") + path.relative_to(ROOT).as_posix())
    if not write:
        print(f"{len(RUSTDOC) - len(stale)} of {len(RUSTDOC)} generated rustdoc pages are current.")
    return write or not stale


def index_csv(ix, text=None):
    """CAPABILITIES.csv: the index's columns rendered from the crate, then the second scoring's, carried from `text`
    (by default the file itself) once `second_scoring` has checked them."""
    second = {r["code"]: r for r in second_scoring(ix, text)}
    out = io.StringIO()
    w = csv.writer(out, lineterminator="\n")
    w.writerow(CSV_COLUMNS + SECOND_COLUMNS[1:])
    level = levels(ix.caps)
    for c in ix.caps:
        w.writerow([c.code, c.stratum, c.module, c.name, ", ".join(c.entry), c.guarantee, c.g, c.k, c.c, c.s, c.cds, c.band,
                    c.anchor, c.status, c.credit, c.method, c.relation, c.departure, ", ".join(c.rests_on),
                    ", ".join(c.carries), ", ".join(c.checked_by), level[c.code]]
                   + [second[c.code][k] for k in SECOND_COLUMNS[1:]])
    return out.getvalue()


def index_csv_file(ix, path, write):
    text = index_csv(ix)
    try:
        with open(path, encoding="utf-8", newline="") as f:
            current = f.read()
    except OSError:
        current = None
    if write:
        if current != text:
            with open(path, "w", encoding="utf-8", newline="") as f:
                f.write(text)
            print("rewrote " + path)
        return True
    print(f"{path}: {'current' if current == text else 'STALE'}")
    return current == text


def main(argv):
    ix = Index()
    if argv[:1] in (["--csv"], ["--csv-check"]) and len(argv) == 2:
        return 0 if index_csv_file(ix, argv[1], write=argv[0] == "--csv") else 1
    if argv[:1] == ["--check"] and len(argv) == 2:
        return 0 if check(ix, argv[1]) else 1
    if argv[:1] in (["--readme"], ["--readme-check"]) and len(argv) > 1:
        return 0 if readme(ix, argv[1:], write=argv[0] == "--readme") else 1
    if argv in (["--rustdoc"], ["--rustdoc-check"]):
        return 0 if rustdoc(ix, write=argv[0] == "--rustdoc") else 1
    if argv:
        print(__doc__, file=sys.stderr)
        return 2
    print(f"fastwsp {fastwsp.__version__}\n")
    for name, text in blocks(ix):
        print(f"=== {name}\n{text}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
