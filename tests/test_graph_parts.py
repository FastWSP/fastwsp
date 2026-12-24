"""Connected parts with their witness (GRAPH-COMPONENTS), against the built package: the examples with the bytes and
digests Rust gives, the fold at every cut, the check on true and on forged witnesses, and what is refused."""

import hashlib
import itertools
import unittest

from fastwsp import OutsideDomain
from fastwsp.ground.graph import Components, ComponentsFold, Rows, components, components_check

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


if __name__ == "__main__":
    unittest.main()
