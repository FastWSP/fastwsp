"""Connected parts with their witness (GRAPH-COMPONENTS) against a plain reference written apart
(tests/reference/graph_parts.py, standard library only), on the built package: every small graph with every field
and the bytes, every small stream of edges at every cut, the check accepting exactly the true witnesses, and
witnesses forged one way at a time, each refused beside the true one that passes."""

import hashlib
import importlib.util
import itertools
import unittest
from pathlib import Path

from fastwsp import OutsideDomain
from fastwsp.ground.graph import Components, ComponentsFold, Rows, components, components_check

_spec = importlib.util.spec_from_file_location("reference_graph_parts",
                                               Path(__file__).parent / "reference" / "graph_parts.py")
reference = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(reference)

MOST = 2**32 - 1
TRIANGLE_PAIR_TAIL = (6, [(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 3), (5, 4)])
PATH_AND_ONE_ALONE = (4, [(0, 1), (1, 2)])


def rows(n, edges):
    return Rows(n, [(u, v, 1) for u, v in edges])


def lists(parts):
    return parts.labels(), parts.parents(), parts.depths()


def accepted(n, edges, labels, parents, depths):
    """Whether the package's check passes the witness; a refusal must be the typed one, of the check."""
    try:
        made = Components.from_parts(labels, parents, depths)
        components_check(rows(n, edges), made)
    except OutsideDomain as refusal:
        assert "graph components check" in str(refusal), str(refusal)
        return False
    return True


class AgainstTheReference(unittest.TestCase):
    def test_every_graph_of_up_to_four_nodes_has_the_reference_witness_and_bytes(self):
        seen = 0
        for n in range(5):
            pairs = [(u, v) for u in range(n) for v in range(n)]
            for mask in range(1 << len(pairs)):
                edges = [pair for k, pair in enumerate(pairs) if mask >> k & 1]
                parts = components(rows(n, edges))
                want = reference.components(n, edges)
                self.assertEqual(lists(parts), want, edges)
                self.assertEqual(parts.labels(), reference.joined(n, edges), edges)
                self.assertEqual((parts.nodes(), parts.count()), (n, len(set(want[0]))), edges)
                if n < 4 or mask % 64 == 0:
                    self.assertEqual(parts.bytes(), reference.record(*want), edges)
                    self.assertEqual(parts.digest(), reference.digest(*want), edges)
                    self.assertIsNone(components_check(rows(n, edges), parts))
                    self.assertTrue(reference.true_witness(n, edges, *want), edges)
                seen += 1
        self.assertEqual(seen, 1 + 2 + 16 + 512 + 65_536)

    def test_every_stream_of_up_to_four_edges_on_three_nodes_folds_as_the_reference_at_every_cut(self):
        pairs = [(u, v) for u in range(3) for v in range(3)]
        seen = 0
        for length in range(5):
            for stream in itertools.product(pairs, repeat=length):
                whole, ref = ComponentsFold(3), reference.Fold(3)
                self.assertEqual([whole.push(u, v) for u, v in stream], [ref.push(u, v) for u, v in stream], stream)
                self.assertEqual((whole.count(), lists(whole.finish())), (ref.count(), ref.finish()), stream)
                self.assertEqual(whole.count(), len(set(whole.finish().labels())))
                self.assertIsNone(components_check(rows(3, stream), whole.finish()))
                for cut in range(length + 1):
                    first, second = ComponentsFold(3), ComponentsFold(3)
                    ref_first, ref_second = reference.Fold(3), reference.Fold(3)
                    for u, v in stream[:cut]:
                        first.push(u, v)
                        ref_first.push(u, v)
                    for u, v in stream[cut:]:
                        second.push(u, v)
                        ref_second.push(u, v)
                    first.merge(second)
                    ref_first.merge(ref_second)
                    # The whole value, not the labels alone: the merge keeps the edges the reference's keeps.
                    self.assertEqual((first.count(), lists(first.finish())), (ref_first.count(), ref_first.finish()),
                                     (stream, cut))
                    self.assertEqual(first.finish().labels(), whole.finish().labels(), (stream, cut))
                    self.assertIsNone(components_check(rows(3, stream), first.finish()))
                # Neither the order of the pushes nor the direction of an edge moves a label.
                turned = ComponentsFold(3)
                for u, v in reversed(stream):
                    turned.push(v, u)
                self.assertEqual(turned.finish().labels(), whole.finish().labels(), stream)
                seen += 1
        self.assertEqual(seen, 1 + 9 + 81 + 729 + 6_561)

    def test_a_push_or_a_merge_the_reference_refuses_is_refused_and_changes_nothing(self):
        for n in range(4):
            for u, v in itertools.product(list(range(n + 2)) + [MOST, MOST + 1, 2**64 - 1], repeat=2):
                made, ref = ComponentsFold(n), reference.Fold(n)
                if n > 1:
                    made.push(0, 1)
                    ref.push(0, 1)
                before = (made.count(), lists(made.finish()))
                try:
                    want = ref.push(u, v)
                except reference.Refused:
                    with self.assertRaises(OutsideDomain) as caught:
                        made.push(u, v)
                    self.assertIn("graph components", str(caught.exception))
                    self.assertEqual((made.count(), lists(made.finish())), before, (n, u, v))
                else:
                    self.assertIs(made.push(u, v), want, (n, u, v))
                self.assertEqual((made.count(), lists(made.finish())), (ref.count(), ref.finish()), (n, u, v))
        for n, other in itertools.permutations(range(4), 2):
            made = ComponentsFold(n)
            with self.assertRaises(OutsideDomain):
                made.merge(ComponentsFold(other))
            self.assertEqual((made.nodes(), made.count()), (n, n))


class TheCheckAgainstTheMeaning(unittest.TestCase):
    def test_on_two_nodes_the_check_passes_exactly_the_true_witnesses_at_every_extreme(self):
        values = (0, 1, 2, MOST)
        pairs = [(u, v) for u in range(2) for v in range(2)]
        passed = 0
        for mask in range(1 << len(pairs)):
            edges = [pair for k, pair in enumerate(pairs) if mask >> k & 1]
            for six in itertools.product(values, repeat=6):
                labels, parents, depths = list(six[:2]), list(six[2:4]), list(six[4:])
                by_tests = reference.check(2, edges, labels, parents, depths) is None
                by_meaning = reference.true_witness(2, edges, labels, parents, depths)
                self.assertEqual(by_tests, by_meaning, (edges, six))
                self.assertEqual(accepted(2, edges, labels, parents, depths), by_meaning, (edges, six))
                passed += by_meaning
        # Unjoined: one witness. Joined (12 of the 16 graphs): the one tree out of node 0.
        self.assertEqual(passed, 16)

    def test_on_three_nodes_the_check_passes_exactly_the_true_witnesses(self):
        three = [list(t) for t in itertools.product(range(3), repeat=3)]
        passed = 0
        for mask in range(8):
            # Each of the three pairs in one direction or the other, as the mask's parity has it.
            edges = [((u, v) if (mask + k) % 2 else (v, u))
                     for k, (u, v) in enumerate([(0, 1), (0, 2), (1, 2)]) if mask >> k & 1]
            graph = rows(3, edges)
            for labels, parents, depths in itertools.product(three, three, three):
                by_meaning = reference.true_witness(3, edges, labels, parents, depths)
                self.assertEqual(reference.check(3, edges, labels, parents, depths) is None, by_meaning,
                                 (edges, labels, parents, depths))
                try:
                    components_check(graph, Components.from_parts(labels, parents, depths))
                    got = True
                except OutsideDomain:
                    got = False
                self.assertEqual(got, by_meaning, (edges, labels, parents, depths))
                passed += by_meaning
        # No edge 1; one edge 1 each (3); two edges 1 each (3); the triangle has three trees out of node 0.
        self.assertEqual(passed, 1 + 3 + 3 + 3)

    def test_a_true_witness_that_is_not_the_one_the_library_makes_passes(self):
        # The triangle: the library's tree is the path 0, 1, 2; the star out of 0 and the path 0, 2, 1 are as true.
        edges = [(0, 1), (1, 2), (2, 0)]
        self.assertEqual(lists(components(rows(3, edges))), ([0, 0, 0], [0, 0, 1], [0, 1, 2]))
        for parents, depths in (([0, 0, 0], [0, 1, 1]), ([0, 2, 0], [0, 2, 1]), ([0, 0, 1], [0, 1, 2])):
            self.assertTrue(reference.true_witness(3, edges, [0, 0, 0], parents, depths))
            self.assertTrue(accepted(3, edges, [0, 0, 0], parents, depths))


class Forged(unittest.TestCase):
    def forged(self, graph, change, test):
        """The true witness passes; with the one change it is refused, by the test the reference names."""
        n, edges = graph
        true = [list(x) for x in reference.components(n, edges)]
        self.assertEqual(lists(components(rows(n, edges))), tuple(true))
        self.assertTrue(accepted(n, edges, *true))
        false = [list(x) for x in true]
        change(*false)
        self.assertNotEqual(false, true)
        self.assertEqual(reference.check(n, edges, *false), test, false)
        self.assertFalse(reference.true_witness(n, edges, *false))
        self.assertFalse(accepted(n, edges, *false), false)

    def test_a_parent_that_is_no_edge_of_the_graph(self):
        def change(labels, parents, depths):
            parents[3], depths[3] = 0, 1
        self.forged(TRIANGLE_PAIR_TAIL, change, "membership")

    def test_a_depth_lowered(self):
        def change(labels, parents, depths):
            depths[2] = 1
        self.forged(TRIANGLE_PAIR_TAIL, change, "tree")

    def test_two_nodes_each_the_parent_of_the_other(self):
        def change(labels, parents, depths):
            parents[3], parents[4] = 4, 3
            depths[3], depths[4] = depths[4], depths[3]
        self.forged(TRIANGLE_PAIR_TAIL, change, "tree")

    def test_a_ring_of_parents_with_no_root_whatever_the_depths(self):
        n, edges = 3, [(0, 1), (1, 2), (2, 0)]
        for depths in itertools.product((0, 1, 2, 3, MOST - 1, MOST), repeat=3):
            for parents in ([1, 2, 0], [2, 0, 1]):
                self.assertFalse(accepted(n, edges, [0, 0, 0], parents, list(depths)), (parents, depths))

    def test_a_part_split_in_two_with_a_tree_of_its_own(self):
        def change(labels, parents, depths):
            labels[3:6] = [3, 3, 3]
            parents[3:6] = [3, 3, 4]
            depths[3:6] = [0, 1, 2]
        self.forged(TRIANGLE_PAIR_TAIL, change, "closed")

    def test_two_parts_joined_by_a_label(self):
        def change(labels, parents, depths):
            labels[3] = 0
        self.forged(PATH_AND_ONE_ALONE, change, "tree")

    def test_two_parts_joined_by_a_parent_that_is_no_edge(self):
        def change(labels, parents, depths):
            labels[3], parents[3], depths[3] = 0, 2, 3
        self.forged(PATH_AND_ONE_ALONE, change, "membership")

    def test_a_label_above_its_node(self):
        # The pair 3, 4 of a graph of two parts, named by 4 and rooted there: every test but the last passes.
        n, edges = 5, [(0, 1), (3, 4)]
        true = [list(x) for x in reference.components(n, edges)]
        self.assertTrue(accepted(n, edges, *true))
        false = ([0, 0, 2, 4, 4], [0, 0, 2, 4, 4], [0, 1, 0, 1, 0])
        self.assertEqual(reference.check(n, edges, *false), "least")
        self.assertFalse(accepted(n, edges, *false))

    def test_a_label_or_a_parent_not_below_the_nodes(self):
        for value in (6, MOST):
            for which in (0, 1):
                def change(labels, parents, depths, which=which, value=value):
                    (labels, parents)[which][5] = value
                self.forged(TRIANGLE_PAIR_TAIL, change, "sizes")

    def test_a_witness_of_another_number_of_nodes(self):
        n, edges = TRIANGLE_PAIR_TAIL
        true = reference.components(n, edges)
        for size in (0, 5, 7):
            other = reference.components(size, [(u, v) for u, v in edges if u < size and v < size])
            self.assertEqual(reference.check(n, edges, *other), "sizes")
            self.assertFalse(accepted(n, edges, *other))
        self.assertTrue(accepted(n, edges, *true))

    def test_a_depth_at_the_greatest_number_is_refused_and_never_wraps(self):
        # Node 1 hangs under node 0; a depth of 2^32 - 1 at the parent would wrap to the child's 0.
        for depths in ([MOST, 0], [MOST, MOST], [0, MOST], [MOST - 1, MOST]):
            self.assertFalse(accepted(2, [(0, 1)], [0, 0], [0, 0], depths), depths)
            self.assertFalse(accepted(2, [(0, 1)], [0, 0], [1, 0], depths), depths)
        self.assertTrue(accepted(2, [(0, 1)], [0, 0], [0, 0], [0, 1]))

    def test_lists_of_unequal_lengths_are_no_value(self):
        for labels, parents, depths in (([0], [], [0]), ([], [0], []), ([0, 0], [0, 0], [0])):
            with self.assertRaises(OutsideDomain):
                Components.from_parts(labels, parents, depths)
        made = Components.from_parts([MOST], [MOST], [MOST])
        self.assertEqual(lists(made), ([MOST], [MOST], [MOST]))
        self.assertEqual(made.bytes(), reference.record([MOST], [MOST], [MOST]))
        self.assertEqual(made.digest(), hashlib.sha256(made.bytes()).hexdigest())


class Deep(unittest.TestCase):
    def test_a_path_and_a_ring_of_two_hundred_thousand_nodes_in_every_direction(self):
        n = 200_000
        up = [(v, v + 1) for v in range(n - 1)]
        down = [(v + 1, v) for v in range(n - 1)]
        for edges in (up, down, up + [(n - 1, 0)], down + [(0, n - 1)]):
            graph = rows(n, edges)
            parts = components(graph)
            self.assertEqual(parts.count(), 1)
            self.assertEqual(parts.labels(), [0] * n)
            self.assertIsNone(components_check(graph, parts))
            ring = len(edges) == n
            if not ring:
                self.assertEqual((parts.parents(), parts.depths()), ([0] + list(range(n - 1)), list(range(n))))
            self.assertEqual(parts.depths()[0], 0)
        # The same path through a fold, from its far end and from its middle outwards.
        for order in (reversed(up), sorted(up, key=lambda e: abs(e[0] - n // 2))):
            made = ComponentsFold(n)
            for u, v in order:
                self.assertIs(made.push(u, v), True)
            self.assertEqual(lists(made.finish()), ([0] * n, [0] + list(range(n - 1)), list(range(n))))


if __name__ == "__main__":
    unittest.main()
