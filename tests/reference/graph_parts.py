"""Connected parts with their witness, by the slow and obvious method, in standard-library Python.

A plain reference written apart from the library, to hold the built package to: the fold that keeps an edge exactly
when its ends are not yet joined, the witness read off the kept forest, its bytes, the five tests of the check, and
a judgement of a witness by its meaning that uses none of the five. Nothing here is fast, and nothing is shared
with the library: joined nodes are renamed one list at a time, and a walk to a root is taken step by step.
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
