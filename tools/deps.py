"""tools/deps.py: what each capability's code reaches, measured from the core's source.

    python tools/deps.py owners     every public item of the core and the capabilities that own it
    python tools/deps.py edges      one line per capability: the capabilities its code reaches, and how
    python tools/deps.py loops      the capabilities that reach each other (Tarjan 1972), if any
    python tools/deps.py rederived  the edges a capability declares it rests on and its code does not reach
    python tools/deps.py check      the laws below; a fault is printed and the exit status is 1

An item is owned by the capabilities that name it: in the registry's entry (the index CSV's `entry` column) or in its
module's capability line, `//! - CODE what: [`item`], ...`. A method is owned with its type unless a line names it.
An item named by two capabilities is shared, and counts for both. The `registry`, `error` and `choice` modules are
outside the capabilities: the index itself, the refusal every capability carries, and the protocol every choice keeps.

Capability A reaches B when code A owns calls a function B owns, or names a type, variant or constant B owns, directly or
through functions no capability owns (private helpers). A call is resolved by the module's imports and paths; a method
call only where its type is written in the same function. So the edges are a lower bound of what the code reaches.
Test modules, comments and literals are left out.

Each capability declares, in the index's `rests_on` and `carries` columns, the capabilities whose laws its law cites
and those whose values it holds or passes on without relying on their laws. The laws `check` holds:
- T0, every public item has an owner: each public function outside tests (trait methods aside), type and constant of
  the core is named by a capability, or is a method of a type that is;
- T1, layers: no capability reaches one of a later stratum;
- T2, no loop: no capabilities rest on one another, directly or through others (Tarjan 1972);
- T6, every reach declared: each capability A's code reaches is one A declares it rests on or carries, and each one
  A carries is one its code reaches. One A rests on and does not reach is re-derived: A's law cites it, and A computes
  what it gives again.

Standard library only, so the gate and CI run it with any Python 3.11 or later.
"""
import csv
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "lib" / "rust" / "src"
INDEX = ROOT / "CAPABILITIES.csv"
OUTSIDE = {"registry", "error", "choice"}
LINE = re.compile(r"^//! - ([A-Z0-9]+(?:-[A-Z0-9]+)+) .*?: (.*)$")


def scrub(text):
    """The text with its comments and literals blanked, every newline kept."""
    out, i, n = [], 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append("\n" * text.count("\n", i, j))
            i = j
        elif c == "r" and re.match(r'r#*"', text[i:i + 260]) and not (i and (text[i - 1].isalnum() or text[i - 1] == "_")):
            hashes = re.match(r'r(#*)"', text[i:]).group(1)
            end = '"' + hashes
            j = text.find(end, i + len(hashes) + 2)
            j = n if j < 0 else j + len(end)
            out.append('""' + "\n" * text.count("\n", i, j))
            i = j
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append('""' + "\n" * text.count("\n", i, j))
            i = j + 1
        elif c == "'":
            m = re.match(r"'(\\u\{[0-9a-fA-F]+\}|\\x[0-9a-fA-F]{2}|\\.|[^\\'])'", text[i:i + 12])
            if m:
                out.append("' '")
                i += len(m.group(0))
            else:
                out.append(c)
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def close(text, i):
    """The index after the brace block that opens at text[i]."""
    depth = 0
    for j in range(i, len(text)):
        if text[j] == "{":
            depth += 1
        elif text[j] == "}":
            depth -= 1
            if depth == 0:
                return j + 1
    return len(text)


def without_tests(text):
    """The text with every `#[cfg(test)]` item blanked, newlines kept."""
    while m := re.search(r"#\[cfg\(test\)\]", text):
        brace, semi = text.find("{", m.end()), text.find(";", m.end())
        end = semi + 1 if 0 <= semi < brace else close(text, brace)
        text = text[:m.start()] + "\n" * text.count("\n", m.start(), end) + text[end:]
    return text


def expand(tree, prefix=""):
    """A use tree as paths: `a::{b, c::{d, e}}` gives `a::b`, `a::c::d` and `a::c::e`."""
    tree = tree.strip()
    m = re.match(r"^(.*?)\{(.*)\}$", tree, re.S)
    if not m:
        return [prefix + tree]
    head, body = m.groups()
    parts, depth, cur = [], 0, ""
    for ch in body:
        depth += (ch == "{") - (ch == "}")
        if ch == "," and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    parts.append(cur)
    return [path for p in parts if p.strip() for path in expand(p, prefix + head)]


class Source:
    """The core's items: functions (with their type, for a method), public types and public constants, each module's
    imports, and each module's capability lines."""

    def __init__(self, src=SRC):
        self.modules = {}  # "net" -> "ground/net"
        self.fns = []  # dicts: mod, impl, name, text, public
        self.types = defaultdict(set)  # type name -> {mod}
        self.public_types = []  # (mod, name)
        self.consts = defaultdict(set)  # const name -> {mod}, top level only
        self.public_consts = []  # (mod, name)
        self.uses = defaultdict(list)
        self.lines = defaultdict(list)  # mod -> [(code, [item])]
        for f in sorted(src.rglob("*.rs")):
            rel = f.relative_to(src).with_suffix("")
            if rel.name in ("mod", "lib"):
                continue
            mod = rel.as_posix()
            self.modules[rel.name] = mod
            raw = f.read_text()
            for line in raw.split("\n"):
                if m := LINE.match(line):
                    items = [i.removesuffix("()") for i in re.findall(r"\[`([^`]+)`\]", m.group(2))]
                    self.lines[mod].append((m.group(1), items))
            text = without_tests(scrub(raw))
            for m in re.finditer(r"\buse\s+([^;]+);", text):
                self.uses[mod] += [re.sub(r"\s+", "", u) for u in expand(m.group(1))]
            for m in re.finditer(r"\b(pub\s+)?(?:struct|enum|trait|type)\s+([A-Z]\w*)", text):
                self.types[m.group(2)].add(mod)
                if m.group(1):
                    self.public_types.append((mod, m.group(2)))
            self._scan(text, mod, None)
        self.imports = defaultdict(dict)  # mod -> {local name: ("mod", mod) | ("item", mod, name)}
        for mod, uses in self.uses.items():
            for u in uses:
                parts = u.split("::")
                if parts[0] != "crate" or parts[-1] == "*" or "as" in parts[-1]:
                    continue
                if parts[-1] in self.modules and len(parts) == 3:
                    self.imports[mod][parts[-1]] = ("mod", self.modules[parts[-1]])
                elif len(parts) >= 4 and parts[2] in self.modules:
                    self.imports[mod][parts[-1]] = ("item", self.modules[parts[2]], parts[-1])
        self.index = defaultdict(list)  # (mod, impl, name) -> [fn id]
        self.methods = defaultdict(list)  # method name -> [fn id]
        for i, f in enumerate(self.fns):
            self.index[(f["mod"], f["impl"], f["name"])].append(i)
            if f["impl"]:
                self.methods[f["name"]].append(i)

    def _scan(self, seg, mod, impl):
        """Every fn of `seg`, and the fns of its impl and trait blocks with their type; top-level constants."""
        if impl is None:
            for m in re.finditer(r"^(pub\s+)?(?:const|static)\s+([A-Z][A-Z0-9_]*)\s*:", seg, re.M):
                self.consts[m.group(2)].add(mod)
                if m.group(1):
                    self.public_consts.append((mod, m.group(2)))
        i = 0
        while m := re.compile(r"\b(impl|trait|fn)\b").search(seg, i):
            depth, j = 0, m.end()
            while j < len(seg):
                if seg[j] in "([":
                    depth += 1
                elif seg[j] in ")]":
                    depth -= 1
                elif seg[j] in "{;" and depth == 0:
                    break
                j += 1
            if j >= len(seg):
                return
            if seg[j] == ";":
                i = j + 1
                continue
            end = close(seg, j)
            header = seg[m.end():j]
            if m.group(1) == "fn":
                name = re.match(r"\s*(\w+)", header).group(1)
                public = bool(re.search(r"\bpub\s+(?:const\s+)?$", seg[max(0, m.start() - 16):m.start()]))
                self.fns.append(dict(mod=mod, impl=impl, name=name, text=seg[m.start():end], public=public))
            else:
                h = re.sub(r"<[^<>]*(<[^<>]*>[^<>]*)*>", "", header).split(" where ")[0]
                trait_impl = m.group(1) == "impl" and " for " in h
                if trait_impl:
                    h = h.split(" for ")[1]
                names = re.findall(r"[A-Za-z_]\w*", h)
                owner = names[0] if m.group(1) == "trait" else names[-1] if names else "?"
                self._scan(seg[j + 1:end - 1], mod, owner)
            i = end

    def type_of(self, mod, name):
        """The (mod, name) a type or constant name means in `mod`, or None."""
        for table in (self.types, self.consts):
            if mod in table.get(name, ()):
                return (mod, name)
        imp = self.imports[mod].get(name)
        if imp and imp[0] == "item":
            return (imp[1], name)
        return None

    def fns_named(self, mod, name):
        if (mod, None, name) in self.index:
            return self.index[(mod, None, name)]
        imp = self.imports[mod].get(name)
        return self.index.get((imp[1], None, name), []) if imp and imp[0] == "item" else []

    def label(self, i):
        f = self.fns[i]
        return f"{f['mod']}::{f['impl'] + '::' if f['impl'] else ''}{f['name']}"


class Graph:
    """Who owns what, and what each capability's code reaches."""

    def __init__(self, source=None, index=INDEX):
        self.src = source or Source()
        with open(index, newline="") as f:
            self.caps = list(csv.DictReader(f))
        self.order = [c["code"] for c in self.caps]
        self.stratum = {c["code"]: c["stratum"] for c in self.caps}
        self.rank = {}
        for c in self.caps:
            self.rank.setdefault(c["stratum"], len(self.rank))
        # (rests_on, carries), each {code: [code]}, or None for an index without the columns.
        self.declared = None
        if self.caps and "rests_on" in self.caps[0]:
            self.declared = tuple({c["code"]: [b for b in c[key].split(", ") if b] for c in self.caps}
                                  for key in ("rests_on", "carries"))
        self.named = defaultdict(set)  # ("fn", id) | ("type", mod, name) | ("variant", Type, V) -> {code}
        for c in self.caps:
            for path in c["entry"].split(", "):
                parts = path.split("::")
                self._name(c["code"], self.src.modules[parts[0]], parts[1:])
        for mod, lines in self.src.lines.items():
            for code, items in lines:
                for item in items:
                    self._name(code, mod, item.split("::"))
        self.owner = {}  # fn id -> {code}
        for i, f in enumerate(self.src.fns):
            if ("fn", i) in self.named:
                self.owner[i] = self.named[("fn", i)]
            elif f["impl"] and ("type", f["mod"], f["impl"]) in self.named:
                self.owner[i] = self.named[("type", f["mod"], f["impl"])]
        self._edges()

    def _name(self, code, mod, parts):
        if len(parts) == 1:
            (name,) = parts
            if name[0].isupper():
                self.named[("type", mod, name)].add(code)
            for i in self.src.index.get((mod, None, name), []):
                self.named[("fn", i)].add(code)
        elif len(parts) == 2:
            t, name = parts
            if name[0].isupper():
                self.named[("variant", t, name)].add(code)
            for i in self.src.index.get((mod, t, name), []):
                self.named[("fn", i)].add(code)

    def _edges(self):
        src = self.src
        calls, mentions = defaultdict(set), defaultdict(set)  # fn id -> {fn id} / {key of self.named}
        for i, f in enumerate(src.fns):
            mod, text = f["mod"], f["text"]
            body = text[text.find("{"):] if "{" in text else text
            seen = set()
            for m in re.finditer(r"\b([A-Z]\w*)\b", text):
                if t := src.type_of(mod, m.group(1)):
                    seen.add(t)
            if f["impl"] and (t := src.type_of(mod, f["impl"])):
                seen.add(t)
            for m in re.finditer(r"\b(\w+)::([A-Za-z_]\w*)", text):
                a, b = m.groups()
                imp = src.imports[mod].get(a)
                if (imp and imp[0] == "mod") or (a in src.modules and a not in src.imports[mod]):
                    target = imp[1] if imp else src.modules[a]
                    if b[0].isupper():
                        if target in src.types.get(b, ()) or target in src.consts.get(b, ()):
                            seen.add((target, b))
                    else:
                        calls[i].update(src.index.get((target, None, b), []))
                elif a[0].isupper():
                    if ("variant", a, b) in self.named:
                        mentions[i].add(("variant", a, b))
                    t = (mod, f["impl"]) if a == "Self" and f["impl"] else src.type_of(mod, a)
                    if t and not b[0].isupper():
                        calls[i].update(src.index.get((t[0], t[1], b), []))
            for m in re.finditer(r"(?<![\w:.])([a-z_]\w*)\s*(?:::<[^()]*>)?\s*\(", body):
                calls[i].update(src.fns_named(mod, m.group(1)))
            for m in re.finditer(r"\.([a-z_]\w*)\s*(?:::<[^()]*>)?\s*\(", body):
                calls[i].update(j for j in src.methods.get(m.group(1), [])
                                if src.type_of(src.fns[j]["mod"], src.fns[j]["impl"]) in seen)
            mentions[i].update(("type",) + t for t in seen)
            calls[i].discard(i)
        self.calls, self.mentions = calls, mentions
        self.edges = {code: {} for code in self.order}  # code -> {code: "calls" | "type"}
        self.via = {code: {} for code in self.order}  # code -> {code: (path of fn ids, what)}
        for code in self.order:
            start = [i for i, o in self.owner.items() if code in o]
            parent = {i: None for i in start}
            queue = list(start)
            while queue:
                i = queue.pop(0)
                for key in sorted(mentions[i]):
                    owners = self.named.get(key, set())
                    for b in owners if code not in owners else ():
                        if b not in self.edges[code]:
                            self.edges[code][b] = "type"
                            self.via[code][b] = (self._path(parent, i), "::".join(key[1:]))
                for j in sorted(calls[i]):
                    owners = self.owner.get(j, set())
                    for b in owners if code not in owners else ():
                        if self.edges[code].get(b) != "calls":
                            self.edges[code][b] = "calls"
                            self.via[code][b] = (self._path(parent, i) + [j], "")
                    if not owners and j not in parent:
                        parent[j] = i
                        queue.append(j)

    @staticmethod
    def _path(parent, i):
        path = []
        while i is not None:
            path.append(i)
            i = parent[i]
        return path[::-1]

    def public_items(self):
        """Every public item outside the OUTSIDE modules: ("fn" | "type" | "const", label, {owner})."""
        src, out = self.src, []
        for i, f in enumerate(src.fns):
            if f["public"] and f["mod"].split("/")[-1] not in OUTSIDE:
                out.append(("fn", src.label(i), self.owner.get(i, set())))
        for mod, name in src.public_types:
            if mod.split("/")[-1] not in OUTSIDE:
                out.append(("type", f"{mod}::{name}", self.named.get(("type", mod, name), set())))
        for mod, name in src.public_consts:
            if mod.split("/")[-1] not in OUTSIDE:
                out.append(("const", f"{mod}::{name}", self.named.get(("type", mod, name), set())))
        return out

    def dangling(self):
        """The names in capability lines that are no item of their module: each would own nothing."""
        src, out = self.src, []
        for mod, lines in sorted(src.lines.items()):
            for code, items in lines:
                for item in items:
                    parts = item.split("::")
                    if len(parts) == 1:
                        found = (mod, None, item) in src.index or src.type_of(mod, item) == (mod, item)
                    else:
                        t, name = parts[0], parts[-1]
                        found = (mod, t, name) in src.index or (name[0].isupper() and mod in src.types.get(t, ()))
                    if not found:
                        out.append(f"T0: {code}'s line in {mod} names {item}, which is no item of {mod}")
        return out

    def rederived(self):
        """The (A, B) where A declares it rests on B and A's code does not reach B, in index order."""
        if self.declared is None:
            return []
        rests = self.declared[0]
        return [(a, b) for a in self.order for b in rests[a] if b not in self.edges[a]]

    def faults(self):
        """What breaks T0, T1, T2 and T6, one line each."""
        out = [f"T0: the public {kind} {label} has no owner" for kind, label, o in self.public_items() if not o]
        out += self.dangling()
        for a in self.order:
            for b in self.edges[a]:
                if self.rank[self.stratum[b]] > self.rank[self.stratum[a]]:
                    out.append(f"T1: {a} ({self.stratum[a]}) reaches {b} ({self.stratum[b]}), a later stratum")
        if self.declared is not None:
            rests, carries = self.declared
            for c in components({a: rests[a] for a in self.order}):
                if len(c) > 1 or c[0] in rests.get(c[0], []):
                    out.append(f"T2: {', '.join(sorted(c, key=self.order.index))} rest on one another")
            for a in self.order:
                for b in self.edges[a]:
                    if b not in rests[a] and b not in carries[a]:
                        out.append(f"T6: {a} reaches {b} ({self.edges[a][b]}), and declares it neither rested on "
                                   f"nor carried")
                for b in carries[a]:
                    if b not in self.edges[a]:
                        out.append(f"T6: {a} declares it carries {b}, which its code does not reach")
        return out


def components(adj):
    """The strongly connected components of a directed graph {v: [w]}, by Tarjan's STRONGCONNECT (SIAM J. Comput.
    1(2), 1972, §4): v is the root of a component exactly when LOWLINK(v) = NUMBER(v) (Lemma 12). Iterative, so a
    long chain needs no deep recursion. Each component in the order its root is found."""
    number, low, stack, on, out = {}, {}, [], set(), []
    vertices = list(adj) + sorted({w for ws in adj.values() for w in ws} - set(adj))
    for root in vertices:
        if root in number:
            continue
        work = [(root, 0)]
        while work:
            v, k = work.pop()
            if k == 0:
                number[v] = low[v] = len(number)
                stack.append(v)
                on.add(v)
            ws = adj.get(v, [])
            if k > 0:
                low[v] = min(low[v], low[ws[k - 1]])
            while k < len(ws):
                w = ws[k]
                if w not in number:
                    work.append((v, k + 1))
                    work.append((w, 0))
                    break
                if w in on:
                    low[v] = min(low[v], number[w])
                k += 1
            else:
                if low[v] == number[v]:
                    comp = []
                    while True:
                        w = stack.pop()
                        on.discard(w)
                        comp.append(w)
                        if w == v:
                            break
                    out.append(comp)
    return out


def main(argv):
    mode = argv[1] if len(argv) > 1 else "check"
    g = Graph()
    if mode == "owners":
        for kind, label, owners in sorted(g.public_items(), key=lambda x: x[1]):
            print(f"{label} {kind} {' '.join(sorted(owners, key=g.order.index)) or '-'}")
    elif mode == "edges":
        for a in g.order:
            out = sorted(g.edges[a], key=g.order.index)
            print(f"{a} -> {' '.join(b if g.edges[a][b] == 'calls' else b + '(type)' for b in out)}".rstrip())
    elif mode == "loops":
        loops = [c for c in components({a: sorted(g.edges[a], key=g.order.index) for a in g.order}) if len(c) > 1]
        for c in loops:
            print(" ".join(sorted(c, key=g.order.index)))
        print(f"deps.py: {len(loops)} loops among {len(g.order)} capabilities")
    elif mode == "rederived":
        for a, b in g.rederived():
            print(f"{a} -> {b}")
        print(f"deps.py: {len(g.rederived())} edges rested on and not reached")
    elif mode == "check":
        faults = g.faults()
        for f in faults:
            print(f)
        items = g.public_items()
        shared = sum(len(o) > 1 for _, _, o in items)
        edges = sum(len(e) for e in g.edges.values())
        rests = sum(map(len, g.declared[0].values())) if g.declared else 0
        print(f"deps.py: {len(items)} public items, every one owned ({shared} shared); {edges} edges, none to a later "
              f"stratum, each declared; {rests} rested on, without a loop, {len(g.rederived())} of them not reached"
              if not faults else f"deps.py: {len(faults)} faults")
        return 1 if faults else 0
    else:
        print(__doc__)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
