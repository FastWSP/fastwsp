"""Connected parts with their witness (GRAPH-COMPONENTS), and strongly connected parts with theirs (GRAPH-STRONG),
against the built package: the examples with the bytes and digests Rust gives, the fold at every cut, the laws on every
small graph, the checks on true and on forged witnesses, and what is refused."""

import hashlib
import itertools
import unittest

from fastwsp import OutsideDomain
from fastwsp.ground.graph import (Components, ComponentsFold, Rows, StrongComponents, components, components_check,
                                  strong_check, strong_components)

TRIANGLE_PAIR_TAIL = [(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 3), (5, 4)]
# Nodes, edges, then the labels, the parents, the depths and the first sixteen hex digits of the digest.
EXAMPLES = [
    (0, [], [], [], [], "d6f865101e067110"),
    (1, [], [0], [0], [0], "6b5cd16e753159f0"),
    (1, [(0, 0)], [0], [0], [0], "6b5cd16e753159f0"),
    (2, [(0, 1), (1, 0)], [0, 0], [0, 0], [0, 1], "80d79032e9f7073f"),
    (4, [(0, 1), (1, 2)], [0, 0, 0, 3], [0, 0, 1, 3], [0, 1, 2, 0], "f03e5b8818514ddd"),
    (6, TRIANGLE_PAIR_TAIL, [0] * 6, [0, 0, 1, 2, 3, 4], [0, 1, 2, 3, 4, 5], "c51acd91801c0861"),
    (6, [(0, 5), (5, 3), (3, 5), (3, 4), (4, 2), (2, 4), (1, 1)], [0, 1, 0, 0, 0, 0], [0, 1, 4, 5, 3, 0],
     [0, 0, 4, 2, 3, 1], "3bee04df14d06080"),
    (5, [(3, 1), (4, 1), (2, 0)], [0, 1, 0, 1, 1], [0, 1, 0, 1, 1], [0, 0, 1, 1, 1], "568bd32cca5ecc05"),
    (8, [(0, 1), (1, 2), (1, 7), (2, 3), (2, 6), (3, 4), (4, 2), (4, 5), (6, 3), (6, 5), (7, 0), (7, 6)], [0] * 8,
     [0, 0, 1, 2, 3, 4, 2, 1], [0, 1, 2, 3, 4, 5, 3, 2], "a53d70c0d7edff52"),
]
# Not a count on any surface, or past what one holds.
NOT_COUNTS = (-1, 1 << 64, (1 << 127) - 1, -(1 << 127), 1.0, "1", None)


def rows(n, edges):
    return Rows(n, [(u, v, 1) for u, v in edges])


def fold(n, edges):
    made = ComponentsFold(n)
    for u, v in edges:
        made.push(u, v)
    return made


def merged(n, *pieces):
    whole = ComponentsFold(n)
    for piece in pieces:
        whole.merge(fold(n, piece))
    return whole


def closure(n, edges):
    """The labels by closure, apart from the package: each node's label is the least node it is joined to."""
    joined = [{v} for v in range(n)]
    changed = True
    while changed:
        changed = False
        for u, v in edges:
            both = joined[u] | joined[v]
            if both != joined[u] or both != joined[v]:
                joined[u], joined[v], changed = both, both, True
    return [min(s) for s in joined]


def lists(parts):
    return parts.labels(), parts.parents(), parts.depths()


def kind(call):
    try:
        call()
    except Exception as e:  # noqa: BLE001
        return type(e)
    return None


class Parts(unittest.TestCase):
    def test_the_examples_give_their_parts_their_bytes_and_their_digests(self):
        for n, edges, labels, parents, depths, digest in EXAMPLES:
            with self.subTest(edges=edges):
                parts = components(rows(n, edges))
                self.assertEqual(lists(parts), (labels, parents, depths))
                self.assertEqual((parts.nodes(), parts.count()), (n, len(set(labels))))
                line = f"graph-components {n} {len(set(labels))}".encode()
                data = parts.bytes()
                self.assertIsInstance(data, bytes)
                self.assertEqual(len(data), -(-(len(line) + 1) // 8) * 8 + 12 * n)
                self.assertTrue(data.startswith(line))
                self.assertEqual(data[len(line):len(data) - 12 * n].strip(b" "), b"\n")
                numbers = [int.from_bytes(data[k:k + 4], "little") for k in range(len(data) - 12 * n, len(data), 4)]
                self.assertEqual(numbers, labels + parents + depths)
                self.assertEqual(parts.digest()[:16], digest)
                self.assertEqual(parts.digest(), hashlib.sha256(data).hexdigest())
                self.assertIsNone(components_check(rows(n, edges), parts))
                made = Components.from_parts(labels, parents, depths)
                self.assertEqual(made, parts)
                self.assertEqual((made.bytes(), made.count()), (data, parts.count()))
        self.assertEqual(repr(components(rows(4, [(0, 1), (1, 2)]))), "Components(nodes=4, count=2)")
        self.assertNotEqual(components(rows(2, [])), components(rows(2, [(0, 1)])))

    def test_the_bytes_of_two_joined_nodes_are_the_forty_eight_written_out(self):
        parts = components(rows(2, [(0, 1), (1, 0)]))
        self.assertEqual(parts.bytes().hex(), "67726170682d636f6d706f6e656e7473203220312020200a"
                         "000000000000000000000000000000000000000001000000")
        self.assertEqual(components(rows(0, [])).bytes(), b"graph-components 0 0   \n")

    def test_the_example_of_galler_and_fisher_has_their_two_classes(self):
        # Galler & Fisher (1964): the statement (2) of p. 301 and its groups of p. 302, the names X, Y, Q, J, K, Z,
        # U, V, M, N numbered 0 to 9 in the order they enter their table, each group a run of pairs.
        pairs = [(0, 1), (2, 3), (3, 4), (1, 5), (6, 7), (1, 2), (6, 8), (8, 9)]
        made = ComponentsFold(10)
        self.assertEqual([made.push(u, v) for u, v in pairs], [True] * 8)
        self.assertIs(made.push(7, 8), False)
        parts = made.finish()
        self.assertEqual(parts.labels(), [0] * 6 + [6] * 4)
        self.assertEqual((parts.count(), made.count()), (2, 2))
        self.assertEqual(components(rows(10, pairs)).labels(), parts.labels())
        self.assertIsNone(components_check(rows(10, pairs), parts))
        # Their tree links the root Q under X, along no pair: as a witness it is refused.
        theirs = Components.from_parts([0] * 6 + [6] * 4, [0, 0, 0, 2, 2, 0, 6, 6, 6, 6], [0, 1, 1, 2, 2, 1, 0, 1, 1, 1])
        with self.assertRaises(OutsideDomain) as caught:
            components_check(rows(10, pairs), theirs)
        self.assertIn("node 2: no edge joins it to its parent 0", str(caught.exception))

    def test_a_stream_of_edges_is_folded_cut_and_merged(self):
        stream = [(5, 4), (0, 1), (4, 3), (1, 2), (2, 0), (2, 3)]
        whole = ComponentsFold(6)
        self.assertEqual([whole.push(u, v) for u, v in stream], [True, True, True, True, False, True])
        self.assertEqual((whole.nodes(), whole.count()), (6, 1))
        self.assertEqual(repr(whole), "ComponentsFold(nodes=6, count=1)")
        parts = whole.finish()
        self.assertEqual(lists(parts), ([0] * 6, [0, 0, 1, 2, 3, 4], [0, 1, 2, 3, 4, 5]))
        cut = merged(6, stream[:3], stream[3:])
        self.assertEqual(cut.finish(), parts)
        self.assertIsNone(components_check(rows(6, stream), cut.finish()))
        # A new fold changes nothing on either side, and a fold merged with itself is unchanged.
        whole.merge(ComponentsFold(6))
        self.assertIsNone(whole.merge(whole))
        self.assertEqual((whole.count(), whole.finish()), (1, parts))
        onto_new = ComponentsFold(6)
        onto_new.merge(whole)
        self.assertEqual((onto_new.count(), onto_new.finish()), (1, parts))
        half = fold(6, stream[:2])
        half.merge(half)
        self.assertEqual((half.count(), half.finish()), (4, fold(6, stream[:2]).finish()))
        # A loop joins nothing.
        alone = ComponentsFold(3)
        self.assertIs(alone.push(1, 1), False)
        self.assertEqual((alone.count(), lists(alone.finish())), (3, ([0, 1, 2], [0, 1, 2], [0, 0, 0])))

    def test_every_graph_of_up_to_three_nodes_has_its_parts_and_passes_the_check(self):
        for n in range(4):
            pairs = [(u, v) for u in range(n) for v in range(n)]
            for mask in range(1 << len(pairs)):
                edges = [pair for k, pair in enumerate(pairs) if mask >> k & 1]
                parts = components(rows(n, edges))
                self.assertEqual(parts.labels(), closure(n, edges), edges)
                self.assertEqual(parts.count(), len(set(parts.labels())))
                self.assertIsNone(components_check(rows(n, edges), parts))
                # The edges above are in row order: the fold pushed with them gives the same value.
                self.assertEqual(fold(n, edges).finish(), parts, edges)

    def test_every_sequence_of_up_to_three_edges_on_three_nodes_folds_the_same_at_every_cut(self):
        pairs = [(u, v) for u in range(3) for v in range(3)]
        for length in range(4):
            for sequence in itertools.product(pairs, repeat=length):
                sequence = list(sequence)
                whole = fold(3, sequence)
                labels = whole.finish().labels()
                self.assertEqual(labels, closure(3, sequence), sequence)
                counted = ComponentsFold(3)
                kept = sum(counted.push(u, v) for u, v in sequence)
                self.assertEqual((whole.count(), whole.finish().count()), (3 - kept, 3 - kept))
                turned = [(v, u) for u, v in reversed(sequence)]
                self.assertEqual(fold(3, turned).finish().labels(), labels)
                for cut in range(length + 1):
                    for pieces in ((sequence[:cut], sequence[cut:]), (sequence[cut:], sequence[:cut])):
                        both = merged(3, *pieces)
                        self.assertEqual((both.finish().labels(), both.count()), (labels, whole.count()))
                        self.assertIsNone(components_check(rows(3, sequence), both.finish()))

    def test_what_is_refused_is_refused_and_leaves_the_fold_as_it_was(self):
        for n in ((1 << 24) + 1, 1 << 32):
            with self.assertRaises(OutsideDomain) as caught:
                ComponentsFold(n)
            self.assertIn("graph components", str(caught.exception))
        two = ComponentsFold(2)
        for u, v in ((0, 2), (2, 0), (2, 2), (1 << 40, 0)):
            with self.assertRaises(OutsideDomain) as caught:
                two.push(u, v)
            self.assertIn("names a node not below the 2 nodes", str(caught.exception))
        # What is no count is refused as the rows refuse it, before anything is read.
        for bad in NOT_COUNTS:
            with self.subTest(bad=bad):
                refusal = kind(lambda bad=bad: Rows(bad, []))
                self.assertIsNotNone(refusal)
                self.assertIs(kind(lambda bad=bad: ComponentsFold(bad)), refusal)
                self.assertIs(kind(lambda bad=bad: two.push(bad, 0)), refusal)
                self.assertIs(kind(lambda bad=bad: two.push(0, bad)), refusal)
                self.assertIs(kind(lambda bad=bad: Components.from_parts([bad], [0], [0])), refusal)
        self.assertEqual((two.count(), two.finish()), (2, ComponentsFold(2).finish()))
        none = ComponentsFold(0)
        with self.assertRaises(OutsideDomain):
            none.push(0, 0)
        self.assertEqual((none.nodes(), none.count(), none.finish().nodes()), (0, 0, 0))
        self.assertIs(two.push(1, 0), True)
        with self.assertRaises(OutsideDomain) as caught:
            two.merge(fold(3, [(1, 2)]))
        self.assertIn("a fold over 3 nodes merged into one over 2", str(caught.exception))
        self.assertEqual((two.count(), two.finish().labels()), (1, [0, 0]))
        for labels, parents, depths in (([0], [], [0]), ([0], [0], []), ([], [0], [0]), ([0, 0], [0], [0])):
            with self.assertRaises(OutsideDomain):
                Components.from_parts(labels, parents, depths)
        # A list holds whole numbers below 2^32: the largest is taken, and judged by the check alone.
        most = (1 << 32) - 1
        largest = Components.from_parts([most], [most], [most])
        self.assertEqual(lists(largest), ([most], [most], [most]))
        self.assertIsNotNone(kind(lambda: Components.from_parts([1 << 32], [0], [0])))
        with self.assertRaises(OutsideDomain):
            components_check(rows(1, []), largest)
        for wrong in (lambda: components([]), lambda: components_check(rows(1, []), [0]),
                      lambda: ComponentsFold(2).merge(rows(2, []))):
            self.assertIs(kind(wrong), TypeError)

    def test_the_check_refuses_a_witness_that_is_not_true_and_passes_the_true_one(self):
        rows6 = rows(6, TRIANGLE_PAIR_TAIL)
        truth = components(rows6)
        self.assertIsNone(components_check(rows6, truth))

        def forged(change, against=rows6, parts=truth):
            labels, parents, depths = lists(parts)
            change(labels, parents, depths)
            with self.assertRaises(OutsideDomain) as caught:
                components_check(against, Components.from_parts(labels, parents, depths))
            self.assertIn("graph components check", str(caught.exception))
            return str(caught.exception)

        def shorter(labels, parents, depths):
            labels.pop(), parents.pop(), depths.pop()

        def no_edge(labels, parents, depths):
            parents[3], depths[3] = 0, 1

        def lowered(labels, parents, depths):
            depths[2] = 1

        def mutual(labels, parents, depths):
            parents[3], parents[4], depths[3], depths[4] = 4, 3, depths[4], depths[3]

        def past(labels, parents, depths):
            parents[0], parents[1], depths[0], depths[1] = 1, 1, 0, (1 << 32) - 1

        def split(labels, parents, depths):
            labels[3:], parents[3], depths[3:] = [3, 3, 3], 3, [0, 1, 2]

        self.assertIn("parts of 5 nodes, rows of 6", forged(shorter))
        self.assertIn("node 3: no edge joins it to its parent 0", forged(no_edge))
        self.assertIn("node 2: its depth or label does not follow", forged(lowered))
        self.assertIn("node 4: its depth or label does not follow", forged(mutual))
        self.assertIn("node 0: its depth or label does not follow", forged(past))
        self.assertIn("the edge (2, 3) joins two parts", forged(split))
        rows4 = rows(4, [(0, 1), (1, 2)])
        self.assertIsNone(components_check(rows4, components(rows4)))
        with self.assertRaises(OutsideDomain) as caught:
            components_check(rows4, Components.from_parts([0] * 4, [0, 0, 1, 3], [0, 1, 2, 0]))
        self.assertIn("node 3: its depth or label does not follow", str(caught.exception))
        with self.assertRaises(OutsideDomain) as caught:
            components_check(rows4, Components.from_parts([1, 1, 1, 3], [1, 1, 1, 3], [1, 0, 1, 0]))
        self.assertIn("node 0: its label 1 is above it", str(caught.exception))
        # Another true witness of the same parts passes: the check does not ask for the one components gives.
        self.assertIsNone(components_check(rows(3, [(0, 1), (2, 1)]), Components.from_parts([0] * 3, [0, 0, 1], [0, 1, 2])))
        with self.assertRaises(OutsideDomain) as caught:
            components_check(rows(6, [(0, 1)]), truth)
        self.assertIn("node 2: no edge joins it to its parent 1", str(caught.exception))

    def test_a_long_ring_a_fold_of_a_million_nodes_and_weights_that_are_not_read(self):
        n = 200_000
        path = Rows(n, [(v - 1, v, 1) for v in range(1, n)])
        parts = components(path)
        self.assertEqual((parts.count(), parts.depths(), parts.parents()), (1, list(range(n)), [0] + list(range(n - 1))))
        ring = Rows(n, [(v - 1, v, 1) for v in range(1, n)] + [(n - 1, 0, 1)])
        self.assertEqual(components(ring), parts)
        self.assertIsNone(components_check(ring, parts))
        million = ComponentsFold(1 << 20)
        self.assertEqual([million.push((1 << 20) - 1, 0), million.push(0, (1 << 20) - 1), million.push(5, 5)],
                         [True, False, False])
        self.assertEqual((million.nodes(), million.count(), million.finish().count()), (1 << 20, (1 << 20) - 1,
                                                                                         (1 << 20) - 1))
        self.assertEqual(million.finish().labels()[-1], 0)
        heavy = Rows(5, [(0, 1, 7), (1, 2, (1 << 64) - 1), (3, 3, 5), (2, 3, 0), (4, 3, 0)])
        self.assertEqual(components(heavy), components(rows(5, [(0, 1), (1, 2), (3, 3)])))
        self.assertEqual(components(heavy).labels(), [0, 0, 0, 3, 4])


TARJAN_FIGURE_3 = [(0, 1), (1, 2), (1, 7), (2, 3), (2, 6), (3, 4), (4, 2), (4, 5), (6, 3), (6, 5), (7, 0), (7, 6)]
# Nodes, edges, then the count, the part numbers, the parents and depths out, the parents and depths in, the cycle, the
# order and the first sixteen hex digits of the digest.
STRONG_EXAMPLES = [
    (0, [], 0, [], [[], [], [], []], [], [], "6002bb0229edf4c9"),
    (1, [], 1, [0], [[0], [0], [0], [0]], [], [0], "a3396a733908f66f"),
    (1, [(0, 0)], 1, [0], [[0], [0], [0], [0]], [0], [0], "5eac3a7bbad1e302"),
    (2, [(0, 1), (1, 0)], 1, [0, 0], [[0, 0], [0, 1], [0, 0], [0, 1]], [0, 1], [0, 1], "37c839947b430aff"),
    (4, [(0, 1), (1, 2)], 4, [1, 2, 3, 0], [[0, 1, 2, 3], [0] * 4, [0, 1, 2, 3], [0] * 4], [], [3, 0, 1, 2],
     "899643760b20d672"),
    (6, TRIANGLE_PAIR_TAIL, 3, [1, 1, 1, 2, 2, 0],
     [[0, 0, 1, 3, 3, 5], [0, 1, 2, 0, 1, 0], [0, 2, 0, 3, 3, 5], [0, 2, 1, 0, 1, 0]], [0, 1, 2], [5, 0, 1, 2, 3, 4],
     "d86b6c94f07db3e7"),
    (6, [(0, 5), (5, 3), (3, 5), (3, 4), (4, 2), (2, 4), (1, 1)], 4, [1, 0, 3, 2, 3, 2],
     [[0, 1, 2, 3, 2, 3], [0, 0, 0, 0, 1, 1], [0, 1, 2, 3, 2, 3], [0, 0, 0, 0, 1, 1]], [1], [1, 0, 3, 5, 2, 4],
     "59abe5bb1bfb44ed"),
    (5, [(3, 1), (4, 1), (2, 0)], 5, [4, 3, 2, 1, 0], [[0, 1, 2, 3, 4], [0] * 5, [0, 1, 2, 3, 4], [0] * 5], [],
     [4, 3, 2, 1, 0], "4d46a35292c5ed0a"),
    (8, TARJAN_FIGURE_3, 3, [0, 0, 1, 1, 1, 2, 1, 0],
     [[0, 0, 2, 2, 3, 5, 2, 1], [0, 1, 0, 1, 2, 0, 1, 2], [0, 7, 2, 4, 2, 5, 3, 0], [0, 2, 0, 2, 1, 0, 3, 1]],
     [0, 1, 7], [0, 1, 7, 2, 3, 4, 6, 5], "fdfafebc7a088858"),
]


def strong_lists(parts):
    return [parts.part(), parts.out_parent(), parts.out_depth(), parts.in_parent(), parts.in_depth()]


def reach(n, edges):
    """Each node's set of the nodes it reaches along one edge or more, by closure, apart from the package."""
    out = [set() for _ in range(n)]
    for u, v in edges:
        out[u].add(v)
    changed = True
    while changed:
        changed = False
        for v in range(n):
            more = set().union(*(out[w] for w in out[v])) - out[v] if out[v] else set()
            if more:
                out[v] |= more
                changed = True
    return out


def far(edges, part, root, forward):
    """The shortest path inside the part of root from it to each node (forward) or from each node to it."""
    dist = {root: 0}
    layer = [root]
    while layer:
        nxt = []
        for x in layer:
            for u, v in edges:
                near, there = (u, v) if forward else (v, u)
                if near == x and part[u] == part[v] and there not in dist:
                    dist[there] = dist[x] + 1
                    nxt.append(there)
        layer = nxt
    return dist


class StrongParts(unittest.TestCase):
    def test_the_examples_give_their_parts_their_trees_their_cycles_and_their_digests(self):
        for n, edges, count, part, trees, cycle, order, digest in STRONG_EXAMPLES:
            with self.subTest(edges=edges):
                graph = rows(n, edges)
                parts = strong_components(graph)
                self.assertEqual((parts.nodes(), parts.count()), (n, count))
                self.assertEqual(strong_lists(parts), [part, *trees])
                self.assertEqual((parts.cycle(), parts.order()), (cycle, order))
                line = f"graph-strong {n} {count} {len(cycle)}".encode()
                head = (len(line) + 1 + 7) // 8 * 8
                raw = parts.bytes()
                self.assertIsInstance(raw, bytes)
                self.assertEqual(raw[:head], line + b" " * (head - len(line) - 1) + b"\n")
                self.assertEqual(len(raw), head + 20 * n + 4 * len(cycle))
                self.assertEqual(parts.digest(), hashlib.sha256(raw).hexdigest())
                self.assertEqual(parts.digest()[:16], digest)
                self.assertIsNone(strong_check(graph, parts))
                made = StrongComponents.from_parts(part, *trees, cycle)
                self.assertEqual(made, parts)
                self.assertEqual(made.bytes(), raw)
        self.assertIn("StrongComponents(nodes=8, count=3)", repr(strong_components(rows(8, TARJAN_FIGURE_3))))

    def test_the_graph_of_tarjans_figure_three_has_its_three_components(self):
        # Tarjan 1972, Fig. 3, p. 158, vertices 1 to 8 as 0 to 7: the components of (c), {1, 2, 8}, {3, 4, 5, 7} and
        # {6}, rooted at the vertices (b) marks, 1, 3 and 6.
        parts = strong_components(rows(8, TARJAN_FIGURE_3))
        named = [sorted(v + 1 for v in range(8) if parts.part()[v] == p) for p in range(parts.count())]
        self.assertEqual(named, [[1, 2, 8], [3, 4, 5, 7], [6]])
        self.assertEqual([v + 1 for v in range(8) if parts.out_depth()[v] == 0], [1, 3, 6])

    def test_the_bytes_of_a_loop_are_the_forty_eight_written_out(self):
        self.assertEqual(strong_components(rows(1, [(0, 0)])).bytes().hex(),
                         "67726170682d7374726f6e6720312031203120202020200a" + "00" * 24)
        self.assertEqual(strong_components(rows(0, [])).bytes(), b"graph-strong 0 0 0     \n")

    def test_every_graph_of_up_to_three_nodes_keeps_the_laws_and_passes_the_check(self):
        for n in range(4):
            pairs = [(u, v) for u in range(n) for v in range(n)]
            for chosen in itertools.product((False, True), repeat=len(pairs)):
                edges = [pair for pair, on in zip(pairs, chosen) if on]
                with self.subTest(edges=edges):
                    graph = rows(n, edges)
                    parts = strong_components(graph)
                    part = parts.part()
                    reached = reach(n, edges)
                    for u in range(n):
                        for v in range(n):
                            self.assertEqual(part[u] == part[v], u == v or (v in reached[u] and u in reached[v]))
                    self.assertTrue(all(part[u] <= part[v] for u, v in edges))
                    self.assertEqual(sorted(parts.order()), list(range(n)))
                    self.assertEqual(sorted(set(part)), list(range(parts.count())))
                    for v in range(n):
                        root = min(w for w in range(n) if part[w] == part[v])
                        self.assertEqual(parts.out_depth()[v], far(edges, part, root, True)[v])
                        self.assertEqual(parts.in_depth()[v], far(edges, part, root, False)[v])
                    cyclic = any(v in reached[v] for v in range(n))
                    self.assertEqual(parts.cycle() == [], not cyclic)
                    cycle = parts.cycle()
                    self.assertEqual(len(set(cycle)), len(cycle))
                    self.assertTrue(all((cycle[i], cycle[(i + 1) % len(cycle)]) in edges for i in range(len(cycle))))
                    self.assertIsNone(strong_check(graph, parts))
                    labels = components(graph).labels()
                    self.assertTrue(all(labels[u] == labels[v] for u in range(n) for v in range(n) if part[u] == part[v]))

    def test_what_is_refused_is_refused(self):
        for short in range(5):
            given = [[0, 0] for _ in range(5)]
            given[short].pop()
            with self.assertRaises(OutsideDomain) as caught:
                StrongComponents.from_parts(*given, [])
            self.assertIn("graph strong", str(caught.exception))
            self.assertIn("each node has one of each", str(caught.exception))
        with self.assertRaises(OutsideDomain) as caught:
            StrongComponents.from_parts([0], [], [0], [0], [0], [])
        self.assertIn("lists of lengths 1, 0, 1, 1 and 1 for the part numbers, the parents and depths out and the "
                      "parents and depths in: each node has one of each", str(caught.exception))
        most = (1 << 32) - 1
        for part in ([1], [0, 0, 3], [most]):
            n = len(part)
            with self.assertRaises(OutsideDomain) as caught:
                StrongComponents.from_parts(part, [0] * n, [0] * n, [0] * n, [0] * n, [])
            self.assertIn(f"its part number {part[-1]} is not below {n}, the number of nodes", str(caught.exception))
        # A list holds whole numbers below 2^32: the largest is taken, and judged by the check alone.
        wide = StrongComponents.from_parts([0], [most], [most], [most], [most], [most] * 3)
        self.assertEqual((wide.nodes(), wide.count(), wide.cycle()), (1, 1, [most] * 3))
        with self.assertRaises(OutsideDomain) as caught:
            strong_check(rows(1, []), wide)
        self.assertIn("graph strong check", str(caught.exception))
        # What is no whole number below 2^32 is refused in every list, as the lists of Components refuse it.
        for bad in NOT_COUNTS + (1 << 32,):
            with self.subTest(bad=bad):
                refusal = kind(lambda bad=bad: Components.from_parts([bad], [0], [0]))
                self.assertIsNotNone(refusal)
                for at in range(6):
                    given = [[0], [0], [0], [0], [0], [0]]
                    given[at] = [bad]
                    self.assertIs(kind(lambda given=given: StrongComponents.from_parts(*given)), refusal)
        self.assertEqual(StrongComponents.from_parts([], [], [], [], [], []), strong_components(rows(0, [])))
        for wrong in (lambda: strong_components([]), lambda: strong_check(rows(1, []), [0]),
                      lambda: strong_check(rows(1, []), components(rows(1, [])))):
            self.assertIs(kind(wrong), TypeError)

    def test_the_check_refuses_a_witness_that_is_not_true_and_passes_the_true_one(self):
        rows6 = rows(6, TRIANGLE_PAIR_TAIL)
        truth = strong_components(rows6)
        self.assertIsNone(strong_check(rows6, truth))

        def forged(change, against=rows6):
            given, cycle = strong_lists(truth), truth.cycle()
            change(given, cycle)
            with self.assertRaises(OutsideDomain) as caught:
                strong_check(against, StrongComponents.from_parts(*given, cycle))
            self.assertIn("graph strong check", str(caught.exception))
            return str(caught.exception)

        def shorter(given, cycle):
            for one in given:
                one.pop()

        def reversed_edge(given, cycle):
            given[1][1], given[1][2], given[2][1], given[2][2] = 2, 0, 2, 1

        def merged_parts(given, cycle):
            given[0][3:5] = [1, 1]

        def swapped(given, cycle):
            given[0][:] = [2, 2, 2, 1, 1, 0]

        def twice(given, cycle):
            cycle[:] = [3, 4, 3, 4]

        self.assertIn("nodes: 5 in the value, 6 in the rows", forged(shorter))
        self.assertIn("node 1: no edge from its parent 2 in the tree out", forged(reversed_edge))
        self.assertIn("the cycle's step (0, 2) is no edge", forged(lambda g, c: c.__setitem__(slice(None), [0, 2, 1])))
        self.assertIn("node 2: its place in the tree out does not follow", forged(lambda g, c: g[2].__setitem__(2, 1)))
        self.assertIn("part 1: two roots, 0 and 3", forged(merged_parts))
        self.assertIn("the edge (2, 3) goes back from part 2 to 1", forged(swapped))
        self.assertIn("the edge (0, 1) lies in part 1, and no cycle is named", forged(lambda g, c: c.clear()))
        self.assertIn("the cycle holds 3 twice", forged(twice))
        self.assertIn("the cycle's node 6, at 1, is not below 6", forged(lambda g, c: c.__setitem__(1, 6)))
        with self.assertRaises(OutsideDomain) as caught:
            strong_check(rows(2, [(0, 1), (1, 0)]), StrongComponents.from_parts([0, 0], [1, 1], [1, 0], [1, 1], [1, 0],
                                                                                  [0, 1]))
        self.assertIn("node 0: below its part's root 1", str(caught.exception))
        with self.assertRaises(OutsideDomain) as caught:
            strong_check(rows(1, [(0, 0)]), StrongComponents.from_parts([0], [0], [(1 << 32) - 1], [0], [0], [0]))
        self.assertIn("node 0: its place in the tree out does not follow", str(caught.exception))
        # Another true witness passes: the cycle named from another of its nodes.
        cycle3 = rows(3, [(0, 1), (1, 2), (2, 0)])
        self.assertIsNone(strong_check(cycle3, StrongComponents.from_parts([0] * 3, [0, 0, 1], [0, 1, 2], [0, 2, 0],
                                                                           [0, 2, 1], [1, 2, 0])))
        with self.assertRaises(OutsideDomain) as caught:
            strong_check(rows(6, [(0, 1)]), truth)
        self.assertIn("node 1: no edge to its parent 2 in the tree in", str(caught.exception))

    def test_a_long_path_and_ring_need_no_recursion_and_weights_are_not_read(self):
        n = 200_000
        path = Rows(n, [(v - 1, v, 1) for v in range(1, n)])
        parts = strong_components(path)
        self.assertEqual((parts.count(), parts.part(), parts.cycle()), (n, list(range(n)), []))
        self.assertIsNone(strong_check(path, parts))
        ring = Rows(n, [(v - 1, v, 1) for v in range(1, n)] + [(n - 1, 0, 1)])
        parts = strong_components(ring)
        self.assertEqual((parts.count(), parts.out_depth(), parts.cycle()), (1, list(range(n)), list(range(n))))
        self.assertEqual(parts.in_depth(), [(n - v) % n for v in range(n)])
        self.assertIsNone(strong_check(ring, parts))
        heavy = Rows(5, [(0, 1, 7), (1, 0, (1 << 64) - 1), (3, 3, 5), (2, 3, 0), (4, 3, 0)])
        self.assertEqual(strong_components(heavy), strong_components(rows(5, [(0, 1), (1, 0), (3, 3)])))
        self.assertEqual(strong_components(heavy).part(), [3, 3, 2, 1, 0])


if __name__ == "__main__":
    unittest.main()
