"""Connected parts and strongly connected parts with their witnesses, by the slow and obvious method, in
standard-library Python.

A plain reference written apart from the library, to hold the built package to: the fold that keeps an edge exactly
when its ends are not yet joined, the witness read off the kept forest, its bytes, the five tests of the check, and
a judgement of a witness by its meaning that uses none of the five. Nothing here is fast, and nothing is shared
with the library: joined nodes are renamed one list at a time, and a walk to a root is taken step by step.

Then the strongly connected parts: each node's part as the nodes it reaches and that reach it, by closure; the parts
numbered by a plain depth-first search, the part completed first taking the highest number; the trees out of and
into each part's least node level by level; the cycle by its rule; the bytes; the seven tests of the check and its
refusals word for word; a judgement of a value by its meaning; and Tarjan's procedure as printed, to hold the order
of the parts and the LOWLINK values of his Figure 3 to.
"""

import hashlib


class Refused(Exception):
    """The reference's one refusal: a node not below the fold's nodes, or folds of unequal nodes."""


class Fold:
    """Edges read without direction, one at a time. `kept` is every edge that joined two parts, in order."""

    def __init__(self, n):
        self.n = n
        self.name = list(range(n))  # the least node each node is joined to so far
        self.kept = []

    def push(self, u, v):
        if not (0 <= u < self.n and 0 <= v < self.n):
            raise Refused(f"({u}, {v}) of {self.n} nodes")
        a, b = self.name[u], self.name[v]
        if a == b:  # a loop, or two nodes already joined
            return False
        low, high = min(a, b), max(a, b)
        self.name = [low if x == high else x for x in self.name]
        self.kept.append((u, v))
        return True

    def merge(self, other):
        if other.n != self.n:
            raise Refused(f"{other.n} nodes into {self.n}")
        for u, v in list(other.kept):
            self.push(u, v)

    def count(self):
        return self.n - len(self.kept)

    def finish(self):
        """(labels, parents, depths): each part a tree of the kept edges out of its least node."""
        near = [[] for _ in range(self.n)]
        for u, v in self.kept:
            near[u].append(v)
            near[v].append(u)
        labels, parents, depths = [None] * self.n, [None] * self.n, [None] * self.n
        for root in range(self.n):
            if labels[root] is not None:
                continue
            labels[root], parents[root], depths[root] = root, root, 0
            walk = [root]
            while walk:
                u = walk.pop()
                for v in near[u]:
                    if labels[v] is None:
                        labels[v], parents[v], depths[v] = root, u, depths[u] + 1
                        walk.append(v)
        return labels, parents, depths


def components(n, edges):
    """The witness of a graph given as pairs: the fold of its distinct pairs, the first node rising, then the
    second."""
    fold = Fold(n)
    for u, v in sorted(set(edges)):
        fold.push(u, v)
    return fold.finish()


def joined(n, edges):
    """Each node's least joined node, by closure: no fold, no forest."""
    reach = [{v} for v in range(n)]
    moved = True
    while moved:
        moved = False
        for u, v in edges:
            both = reach[u] | reach[v]
            if both != reach[u] or both != reach[v]:
                moved = True
                for x in both:
                    reach[x] = both
    return [min(s) for s in reach]


def record(labels, parents, depths):
    """The bytes: a header line padded with spaces to a multiple of eight, then three lists of four-byte numbers."""
    n = len(labels)
    count = sum(1 for v in range(n) if labels[v] == v)
    line = f"graph-components {n} {count}".encode("ascii")
    line += b" " * (-(len(line) + 1) % 8) + b"\n"
    return line + b"".join(x.to_bytes(4, "little") for x in list(labels) + list(parents) + list(depths))


def digest(labels, parents, depths):
    return hashlib.sha256(record(labels, parents, depths)).hexdigest()


def check(n, edges, labels, parents, depths):
    """The five tests in their order. None when all pass, else the name of the first that fails."""
    edge = set(edges)
    if not len(labels) == len(parents) == len(depths) == n:
        return "sizes"
    if any(labels[v] >= n or parents[v] >= n for v in range(n)):
        return "sizes"
    for v in range(n):
        p = parents[v]
        if p != v and (v, p) not in edge and (p, v) not in edge:
            return "membership"
    for v in range(n):
        p = parents[v]
        if p == v:
            if depths[v] != 0 or labels[v] != v:
                return "tree"
        elif depths[v] != depths[p] + 1 or labels[v] != labels[p]:
            return "tree"
    for u, v in sorted(edge):
        if labels[u] != labels[v]:
            return "closed"
    if any(labels[v] > v for v in range(n)):
        return "least"
    return None


def true_witness(n, edges, labels, parents, depths):
    """A witness judged by what it means, with none of the five tests: from every node the parents lead, along
    edges of the graph and in exactly the node's depth of steps, to a node that is its own parent, and that node
    is the least node the first is joined to and is its label."""
    if not len(labels) == len(parents) == len(depths) == n:
        return False
    edge = set(edges)
    least = joined(n, edges)
    for v in range(n):
        at, steps = v, 0
        while True:
            if not 0 <= at < n or not 0 <= parents[at]:
                return False
            p = parents[at]
            if p == at:
                break
            if p >= n or ((at, p) not in edge and (p, at) not in edge) or steps >= n:
                return False
            at, steps = p, steps + 1
        if steps != depths[v] or at != least[v] or labels[v] != at:
            return False
    return True


# Strongly connected parts (GRAPH-STRONG): the parts by closure, numbered by a plain search, the two trees by
# levels, the cycle by its rule, the bytes, the seven tests of the check, and a judgement by meaning.


def reaching(n, edges):
    """Every node each node reaches along edges, itself included, by closure: no search."""
    reach = [{v} for v in range(n)]
    moved = True
    while moved:
        moved = False
        for u, v in edges:
            if not reach[v] <= reach[u]:
                reach[u] |= reach[v]
                moved = True
    return reach


def strong_sets(n, edges):
    """Each node's strong part as a set: the nodes it reaches and that reach it."""
    reach = reaching(n, edges)
    return [frozenset(w for w in reach[v] if v in reach[w]) for v in range(n)]


def completed(n, edges):
    """The parts in the order the search completes them. The search is the plain depth-first one, nodes in rising
    order, each node's targets in rising order. Tarjan's search completes a part when the call of its root ends,
    the root being the part's node the search reaches first; so the parts come in the order their first-reached
    nodes are finished."""
    out = [sorted({b for a, b in edges if a == u}) for u in range(n)]
    reached, finished = [], []

    def visit(u):
        reached.append(u)
        for v in out[u]:
            if v not in reached:
                visit(v)
        finished.append(u)

    for u in range(n):
        if u not in reached:
            visit(u)
    sets = strong_sets(n, edges)
    parts = list(dict.fromkeys(sets))
    first = {s: min(s, key=reached.index) for s in parts}
    return sorted(parts, key=lambda s: finished.index(first[s]))


def levels(nodes, root, step):
    """Each node's least number of steps from the root, a step from `a` to every `b` of `step(a)`, inside `nodes`."""
    depth, level, steps = {root: 0}, [root], 0
    while level:
        steps += 1
        level = sorted({b for a in level for b in step(a) if b in nodes and b not in depth})
        for b in level:
            depth[b] = steps
    return depth


def strong(n, edges):
    """(part, out_parent, out_depth, in_parent, in_depth, cycle), as the value defines them."""
    edge = set(edges)
    order = completed(n, edges)
    k = len(order)
    part = [None] * n
    for i, s in enumerate(order):
        for v in s:
            part[v] = k - 1 - i
    out_parent, out_depth, in_parent, in_depth = [None] * n, [None] * n, [None] * n, [None] * n
    for s in order:
        root = min(s)
        down = levels(s, root, lambda a: [b for b in range(n) if (a, b) in edge])
        up = levels(s, root, lambda a: [b for b in range(n) if (b, a) in edge])
        for v in s:
            out_depth[v], in_depth[v] = down[v], up[v]
            if v == root:
                out_parent[v] = in_parent[v] = v
            else:
                out_parent[v] = min(p for p in s if (p, v) in edge and down[p] + 1 == down[v])
                in_parent[v] = min(p for p in s if (v, p) in edge and up[p] + 1 == up[v])
    cycle = []
    for s in reversed(order):  # by rising part number
        root = min(s)
        if len(s) == 1 and (root, root) not in edge:
            continue
        if (root, root) in edge:
            cycle = [root]
        else:
            v = min(w for w in s if in_depth[w] == 1)
            while v != root:
                cycle.append(v)
                v = out_parent[v]
            cycle = [root] + cycle[::-1]
        break
    return part, out_parent, out_depth, in_parent, in_depth, cycle


def strong_count(part):
    return 0 if not part else max(part) + 1


def strong_order(part):
    return sorted(range(len(part)), key=lambda v: (part[v], v))


def strong_record(part, out_parent, out_depth, in_parent, in_depth, cycle):
    """The bytes: a header line padded with spaces to a multiple of eight, then six lists of four-byte numbers."""
    line = f"graph-strong {len(part)} {strong_count(part)} {len(cycle)}".encode("ascii")
    line += b" " * (-(len(line) + 1) % 8) + b"\n"
    numbers = list(part) + list(out_parent) + list(out_depth) + list(in_parent) + list(in_depth) + list(cycle)
    return line + b"".join(x.to_bytes(4, "little") for x in numbers)


def strong_digest(*value):
    return hashlib.sha256(strong_record(*value)).hexdigest()


def strong_made(part, out_parent, out_depth, in_parent, in_depth, cycle):
    """Whether the lists can be a value at all: the five lists of nodes have one length."""
    return len(part) == len(out_parent) == len(out_depth) == len(in_parent) == len(in_depth)


def strong_tests(n, edges, part, out_parent, out_depth, in_parent, in_depth, cycle):
    """The seven tests in their order. None when all pass, else the name of the first that fails."""
    edge = set(edges)
    count = strong_count(part)
    if len(part) != n:
        return "sizes"
    if any(p >= n for p in out_parent + in_parent) or any(c >= n for c in cycle) or any(x >= count for x in part):
        return "sizes"
    for v in range(n):
        if out_depth[v] > 0 and (out_parent[v], v) not in edge:
            return "membership"
        if in_depth[v] > 0 and (v, in_parent[v]) not in edge:
            return "membership"
    for i, c in enumerate(cycle):
        if (c, cycle[(i + 1) % len(cycle)]) not in edge:
            return "membership"
    for parent, depth in ((out_parent, out_depth), (in_parent, in_depth)):
        for v in range(n):
            p = parent[v]
            if depth[v] == 0:
                if p != v:
                    return "trees"
            elif part[p] != part[v] or depth[v] != depth[p] + 1:
                return "trees"
    if len(set(part)) != count:  # a number below the count that no node has: a part with no root
        return "one root"
    for i in set(part):
        outs = [v for v in range(n) if part[v] == i and out_depth[v] == 0]
        ins = [v for v in range(n) if part[v] == i and in_depth[v] == 0]
        if len(outs) != 1 or len(ins) != 1 or outs != ins:
            return "one root"
    for u, v in sorted(edge):
        if part[u] > part[v]:
            return "forward"
    if not cycle:
        if any(part[u] == part[v] for u, v in edge):
            return "cycle"
    elif len(set(cycle)) != len(cycle):
        return "cycle"
    root = {part[v]: v for v in range(n) if out_depth[v] == 0}
    if any(v < root[part[v]] for v in range(n)):
        return "least root"
    return None


def true_strong(n, edges, part, out_parent, out_depth, in_parent, in_depth, cycle):
    """A value judged by what it means, with none of the seven tests: its classes are the strong parts, numbered
    from 0 with none missing and every edge going to the same number or a higher; from every node the out-parents
    lead back, along edges inside its part and in exactly its out-depth of steps, to the least node of the part, and
    the in-parents lead forward to it in the same way; and the cycle is a cycle of the graph, empty only when the
    graph has none."""
    if not strong_made(part, out_parent, out_depth, in_parent, in_depth, cycle) or len(part) != n:
        return False
    edge = set(edges)
    sets = strong_sets(n, edges)
    if sorted(set(part)) != list(range(len(set(sets)))):
        return False
    if any((part[u] == part[v]) != (sets[u] == sets[v]) for u in range(n) for v in range(n)):
        return False
    if any(part[u] > part[v] for u, v in edge):
        return False
    trees = ((out_parent, out_depth, lambda a, b: (b, a)), (in_parent, in_depth, lambda a, b: (a, b)))
    for parent, depth, step in trees:
        for v in range(n):
            at, steps = v, 0
            while at != min(sets[v]):
                p = parent[at]
                if p >= n or p not in sets[v] or step(at, p) not in edge or steps >= n:
                    return False
                at, steps = p, steps + 1
            if steps != depth[v] or parent[at] != at:
                return False
    has_cycle = any(len(s) > 1 for s in sets) or any(u == v for u, v in edge)
    if not cycle:
        return not has_cycle
    if any(c >= n for c in cycle) or len(set(cycle)) != len(cycle):
        return False
    return all((c, cycle[(i + 1) % len(cycle)]) in edge for i, c in enumerate(cycle))


def strong_refusal(n, edges, part, out_parent, out_depth, in_parent, in_depth, cycle):
    """The refusal of the lists, word for word, or None where they are a value that passes: the lists' own refusal
    first, then the check's in the order the design states it, where the empty cycle's test of each edge is taken in
    the same pass as the test that it goes forward, edge by edge. Written apart from the seven tests above, which
    keep the order of the tests as first set out; the two refuse exactly the same lists."""
    made, no = "graph strong is not defined here: ", "graph strong check is not defined here: "
    lengths = [len(out_parent), len(out_depth), len(in_parent), len(in_depth)]
    if any(length != len(part) for length in lengths):
        return made + (f"lists of lengths {len(part)}, {lengths[0]}, {lengths[1]}, {lengths[2]} and {lengths[3]} for"
                       " the part numbers, the parents and depths out and the parents and depths in: each node has"
                       " one of each")
    # Not in the first statement of the lists, which judged their lengths alone: the check refused these at its
    # third test, no node rooting the part numbers below the count that no node holds.
    for v, p in enumerate(part):
        if p >= len(part):
            return made + f"node {v}: its part number {p} is not below {len(part)}, the number of nodes"
    count = strong_count(part)
    if len(part) != n:
        return no + f"nodes: {len(part)} in the value, {n} in the rows"
    for v in range(n):
        if out_parent[v] >= n or in_parent[v] >= n or part[v] >= count:
            return no + f"node {v}: a parent or its part number is out of range"
    for i, c in enumerate(cycle):
        if c >= n:
            return no + f"the cycle's node {c}, at {i}, is not below {n}"
    edge = set(edges)
    for v in range(n):
        if out_depth[v] > 0 and (out_parent[v], v) not in edge:
            return no + f"node {v}: no edge from its parent {out_parent[v]} in the tree out"
        if in_depth[v] > 0 and (v, in_parent[v]) not in edge:
            return no + f"node {v}: no edge to its parent {in_parent[v]} in the tree in"
    for i, u in enumerate(cycle):
        v = cycle[(i + 1) % len(cycle)]
        if (u, v) not in edge:
            return no + f"the cycle's step ({u}, {v}) is no edge"
    for parent, depth, tree in ((out_parent, out_depth, "out"), (in_parent, in_depth, "in")):
        for v in range(n):
            p = parent[v]
            if (p != v) if depth[v] == 0 else (part[p] != part[v] or depth[v] != depth[p] + 1):
                return no + f"node {v}: its place in the tree {tree} does not follow"
    root = {}
    for v in range(n):
        if out_depth[v] == 0:
            if part[v] in root:
                return no + f"part {part[v]}: two roots, {root[part[v]]} and {v}"
            root[part[v]] = v
    for p in range(count):
        if p not in root:
            return no + f"part {p}: no root"
    for v in range(n):
        if (in_depth[v] == 0) != (root[part[v]] == v):
            return no + f"node {v}: its trees in and out have other roots"
    for u, v in sorted(edge):
        if part[u] > part[v]:
            return no + f"the edge ({u}, {v}) goes back from part {part[u]} to {part[v]}"
        if part[u] == part[v] and not cycle:
            return no + f"the edge ({u}, {v}) lies in part {part[u]}, and no cycle is named"
    for i, c in enumerate(cycle):
        if c in cycle[:i]:
            return no + f"the cycle holds {c} twice"
    for v in range(n):
        if root[part[v]] > v:
            return no + f"node {v}: below its part's root {root[part[v]]}"
    return None


def strongconnect(n, edges):
    """Tarjan's procedure STRONGCONNECT as printed (1972, p. 157), recursion and all, the vertices taken in rising
    order and each adjacency list by rising target: (NUMBER, LOWLINK, the components in the order it takes them),
    NUMBER counted from 1 as the paper's `i := i + 1` counts it."""
    out = [sorted({b for a, b in edges if a == u}) for u in range(n)]
    number, lowlink, points, components = [0] * n, [0] * n, [], []
    count = [0]

    def visit(v):
        count[0] += 1
        lowlink[v] = number[v] = count[0]
        points.append(v)
        for w in out[v]:
            if not number[w]:
                visit(w)
                lowlink[v] = min(lowlink[v], lowlink[w])
            elif number[w] < number[v] and w in points:
                lowlink[v] = min(lowlink[v], number[w])
        if lowlink[v] == number[v]:
            component = set()
            while points and number[points[-1]] >= number[v]:
                component.add(points.pop())
            components.append(frozenset(component))

    for w in range(n):
        if not number[w]:
            visit(w)
    return number, lowlink, components
