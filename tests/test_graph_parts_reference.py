"""Connected parts with their witness (GRAPH-COMPONENTS), and strongly connected parts with theirs (GRAPH-STRONG),
against a plain reference written apart (tests/reference/graph_parts.py, standard library only), on the built
package: every small graph with every field and the bytes, every small stream of edges at every cut, each check
accepting exactly the true witnesses, and witnesses forged one way at a time, each refused, with the reference's
words, beside the true one that passes."""

import hashlib
import importlib.util
import itertools
import unittest
from pathlib import Path

from fastwsp import OutsideDomain
from fastwsp.ground.graph import (Components, ComponentsFold, Rows, StrongComponents, components, components_check,
                                  strong_check, strong_components)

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

    def test_one_number_of_six_true_values_changed_gives_the_lines_the_javascript_test_holds(self):
        lines, passed = [], 0
        graphs = [(1, [(0, 0)]), (2, [(0, 1), (1, 0)]), PATH_AND_ONE_ALONE, TRIANGLE_PAIR_TAIL,
                  STRONG_EXAMPLES[6][:2], STRONG_EXAMPLES[8][:2]]
        for n, edges in graphs:
            true = [list(x) for x in strong_lists(strong_components(rows(n, edges)))]
            for which in range(6):
                for at in range(len(true[which]) + (which == 5)):
                    for value in sorted({0, 1, n - 1, n, n + 1, MOST}):
                        forged = [list(x) for x in true]
                        forged[which][at:at + 1] = [value]
                        said = judged_alike(self, n, edges, forged)
                        lines.append("pass" if said is None else said.replace(" is not defined here: ", ": ", 1))
                        passed += said is None
        self.assertEqual((passed, len(lines) - passed), (104, 775))
        self.assertEqual(hashlib.sha256("\n".join(lines).encode()).hexdigest(),
                         "5807a04d43166bc09736b3759eb88cf59808309126d4bdde28438e56b6de6770")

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


# Strongly connected parts (GRAPH-STRONG).

ALL_SMALL = [(n, [pair for k, pair in enumerate([(u, v) for u in range(n) for v in range(n)]) if mask >> k & 1])
             for n in range(4) for mask in range(1 << (n * n))]
STRONG_EXAMPLES = [
    # Nodes, edges; then the part numbers, the tree out (parents, depths), the tree in, the cycle, the order and
    # the first sixteen hex digits of the digest, each as worked out by hand from the definitions.
    (0, [], [], [], [], [], [], [], [], "6002bb0229edf4c9"),
    (1, [], [0], [0], [0], [0], [0], [], [0], "a3396a733908f66f"),
    (1, [(0, 0)], [0], [0], [0], [0], [0], [0], [0], "5eac3a7bbad1e302"),
    (2, [(0, 1), (1, 0)], [0, 0], [0, 0], [0, 1], [0, 0], [0, 1], [0, 1], [0, 1], "37c839947b430aff"),
    (4, [(0, 1), (1, 2)], [1, 2, 3, 0], [0, 1, 2, 3], [0, 0, 0, 0], [0, 1, 2, 3], [0, 0, 0, 0], [], [3, 0, 1, 2],
     "899643760b20d672"),
    (6, TRIANGLE_PAIR_TAIL[1], [1, 1, 1, 2, 2, 0], [0, 0, 1, 3, 3, 5], [0, 1, 2, 0, 1, 0], [0, 2, 0, 3, 3, 5],
     [0, 2, 1, 0, 1, 0], [0, 1, 2], [5, 0, 1, 2, 3, 4], "d86b6c94f07db3e7"),
    (6, [(0, 5), (5, 3), (3, 5), (3, 4), (4, 2), (2, 4), (1, 1)], [1, 0, 3, 2, 3, 2], [0, 1, 2, 3, 2, 3],
     [0, 0, 0, 0, 1, 1], [0, 1, 2, 3, 2, 3], [0, 0, 0, 0, 1, 1], [1], [1, 0, 3, 5, 2, 4], "59abe5bb1bfb44ed"),
    (5, [(3, 1), (4, 1), (2, 0)], [4, 3, 2, 1, 0], [0, 1, 2, 3, 4], [0] * 5, [0, 1, 2, 3, 4], [0] * 5, [],
     [4, 3, 2, 1, 0], "4d46a35292c5ed0a"),
    # Tarjan's Figure 3, the nodes 1 to 8 numbered from 0: three parts, rooted at 1, 3 and 6 of the figure.
    (8, [(0, 1), (1, 2), (1, 7), (2, 3), (2, 6), (3, 4), (4, 2), (4, 5), (6, 3), (6, 5), (7, 0), (7, 6)],
     [0, 0, 1, 1, 1, 2, 1, 0], [0, 0, 2, 2, 3, 5, 2, 1], [0, 1, 0, 1, 2, 0, 1, 2], [0, 7, 2, 4, 2, 5, 3, 0],
     [0, 2, 0, 2, 1, 0, 3, 1], [0, 1, 7], [0, 1, 7, 2, 3, 4, 6, 5], "fdfafebc7a088858"),
]


def strong_lists(parts):
    return (parts.part(), parts.out_parent(), parts.out_depth(), parts.in_parent(), parts.in_depth(), parts.cycle())


def refusal(n, edges, value):
    """The package's refusal of the lists as a value of the graph, word for word, or None where it passes them. A
    refusal must be the typed one."""
    try:
        made = StrongComponents.from_parts(*value)
    except OutsideDomain as refused:
        return str(refused)
    try:
        strong_check(rows(n, edges), made)
    except OutsideDomain as refused:
        return str(refused)
    return None


def by_the_tests(n, edges, value):
    """The first of the seven tests that fails, in the order first set out; "value" where the lists have no one
    length."""
    if not reference.strong_made(*value):
        return "value"
    return reference.strong_tests(n, edges, *value)


def judged_alike(case, n, edges, value):
    """The package refuses the lists with the words the reference gives, and the seven tests, the words and the
    meaning agree on whether they are a true value."""
    want = reference.strong_refusal(n, edges, *value)
    case.assertEqual(refusal(n, edges, value), want, (n, edges, value))
    case.assertEqual(by_the_tests(n, edges, value) is None, want is None, (n, edges, value))
    case.assertEqual(reference.true_strong(n, edges, *value), want is None, (n, edges, value))
    return want


class StrongAgainstTheReference(unittest.TestCase):
    def test_every_graph_of_up_to_four_nodes_has_the_reference_value_and_bytes(self):
        seen = 0
        for n in range(5):
            pairs = [(u, v) for u in range(n) for v in range(n)]
            for mask in range(1 << len(pairs)):
                edges = [pair for k, pair in enumerate(pairs) if mask >> k & 1]
                graph = rows(n, edges)
                parts = strong_components(graph)
                want = reference.strong(n, edges)
                self.assertEqual(strong_lists(parts), want, edges)
                self.assertEqual((parts.nodes(), parts.count()), (n, reference.strong_count(want[0])), edges)
                self.assertEqual(parts.count(), len(set(reference.strong_sets(n, edges))), edges)
                self.assertEqual(parts.order(), reference.strong_order(want[0]), edges)
                self.assertEqual(parts.bytes(), reference.strong_record(*want), edges)
                self.assertEqual(parts.digest(), reference.strong_digest(*want), edges)
                self.assertEqual(len(parts.bytes()) % 4, 0)
                self.assertIsNone(strong_check(graph, parts))
                self.assertIsNone(reference.strong_tests(n, edges, *want), edges)
                self.assertTrue(reference.true_strong(n, edges, *want), edges)
                # Every edge goes forward, strictly between two parts; the cycle is empty exactly when the graph
                # has none, and starts at its least node; strong parts lie inside connected ones.
                part, cycle = want[0], want[5]
                self.assertTrue(all(part[u] <= part[v] for u, v in edges))
                acyclic = all(part[u] < part[v] for u, v in edges)
                self.assertEqual(cycle == [], acyclic, edges)
                self.assertTrue(cycle == [] or cycle[0] == min(cycle))
                labels = components(graph).labels()
                self.assertTrue(all(labels[u] == labels[v] for u in range(n) for v in range(n)
                                    if part[u] == part[v]))
                seen += 1
        self.assertEqual(seen, 1 + 2 + 16 + 512 + 65_536)

    def test_the_examples_have_the_values_and_digests_worked_by_hand(self):
        for n, edges, part, op, od, ip, idp, cycle, order, digest in STRONG_EXAMPLES:
            parts = strong_components(rows(n, edges))
            self.assertEqual(strong_lists(parts), (part, op, od, ip, idp, cycle), edges)
            self.assertEqual(reference.strong(n, edges), (part, op, od, ip, idp, cycle), edges)
            self.assertEqual(parts.order(), order)
            self.assertEqual(parts.digest()[:16], digest, edges)
            self.assertEqual(parts.digest(), hashlib.sha256(parts.bytes()).hexdigest())
            self.assertEqual(len(parts.bytes()), len(reference.strong_record(part, op, od, ip, idp, cycle)))
            self.assertEqual(StrongComponents.from_parts(part, op, od, ip, idp, cycle), parts)
        # The header's widths: 24 bytes for no nodes, 48 with one node and its loop.
        self.assertEqual(len(strong_components(rows(0, [])).bytes()), 24)
        self.assertEqual(len(strong_components(rows(1, [(0, 0)])).bytes()), 48)

    def test_tarjans_figure_three_has_the_lowlink_values_and_roots_of_its_part_b(self):
        # Tarjan 1972, Fig. 3, p. 158: the twelve edges of part (a), vertices 1 to 8 as 0 to 7. The procedure as
        # printed reaches them in the order of their names, gives the LOWLINK values part (b) prints in brackets,
        # 1[1] 2[1] 3[3] 4[3] 5[3] 6[6] 7[4] 8[1], roots 1, 3 and 6 (LOWLINK equal to NUMBER, Lemma 12, p. 156), and
        # takes the components of part (c) in the order {6}, {3, 4, 5, 7}, {1, 2, 8}.
        n, edges = STRONG_EXAMPLES[-1][:2]
        number, lowlink, taken = reference.strongconnect(n, edges)
        self.assertEqual(number, [1, 2, 3, 4, 5, 6, 7, 8])
        self.assertEqual(lowlink, [1, 1, 3, 3, 3, 6, 4, 1])
        self.assertEqual([v + 1 for v in range(n) if lowlink[v] == number[v]], [1, 3, 6])
        self.assertEqual([sorted(v + 1 for v in c) for c in taken], [[6], [3, 4, 5, 7], [1, 2, 8]])
        self.assertEqual(reference.completed(n, edges), taken)
        part = strong_components(rows(n, edges)).part()
        self.assertEqual([sorted(v + 1 for v in range(n) if part[v] == p) for p in range(3)],
                         [[1, 2, 8], [3, 4, 5, 7], [6]])

    def test_the_procedure_as_printed_takes_the_parts_in_the_order_numbered_on_every_small_graph(self):
        for n, edges in ALL_SMALL:
            taken = reference.strongconnect(n, edges)[2]
            self.assertEqual(reference.completed(n, edges), taken, edges)
            part = strong_components(rows(n, edges)).part()
            self.assertEqual([frozenset(v for v in range(n) if part[v] == len(taken) - 1 - i)
                              for i in range(len(taken))], taken, edges)

    def test_graphs_of_five_to_twelve_nodes_drawn_by_a_fixed_rule_have_the_reference_value(self):
        state, seen = 12345, 0
        for draw in range(3000):
            state = (state * 6364136223846793005 + 1442695040888963407) % 2**64
            n = 5 + (state >> 33) % 8
            per = 1 + (state >> 20) % 4  # about this many edges a node
            edges = set()
            for _ in range(n * per):
                state = (state * 6364136223846793005 + 1442695040888963407) % 2**64
                edges.add(((state >> 33) % n, (state >> 45) % n))
            edges = sorted(edges)
            graph = rows(n, edges)
            parts = strong_components(graph)
            want = reference.strong(n, edges)
            self.assertEqual(strong_lists(parts), want, (n, edges))
            self.assertEqual(parts.digest(), reference.strong_digest(*want))
            self.assertEqual(reference.strongconnect(n, edges)[2], reference.completed(n, edges))
            self.assertIsNone(strong_check(graph, parts))
            seen += bool(want[5])
        self.assertGreater(seen, 1000)

    def test_under_every_renaming_the_parts_the_count_and_whether_there_is_a_cycle_move_with_the_nodes(self):
        for n, edges in ALL_SMALL + [(4, e) for k, (_, e) in enumerate(
                (4, [pair for j, pair in enumerate([(u, v) for u in range(4) for v in range(4)]) if mask >> j & 1])
                for mask in range(1 << 16)) if k % 97 == 0]:
            parts = strong_components(rows(n, edges))
            for turn in itertools.permutations(range(n)):
                moved = [(turn[u], turn[v]) for u, v in edges]
                other = strong_components(rows(n, moved))
                self.assertEqual(other.count(), parts.count(), (edges, turn))
                self.assertEqual(other.cycle() == [], parts.cycle() == [], (edges, turn))
                for u in range(n):
                    for v in range(n):
                        self.assertEqual(other.part()[turn[u]] == other.part()[turn[v]],
                                         parts.part()[u] == parts.part()[v], (edges, turn))
                self.assertEqual(strong_lists(other), reference.strong(n, moved), (edges, turn))

    def test_no_weight_is_read(self):
        for n, edges in ALL_SMALL:
            if n < 3 or len(edges) % 5 == 0:
                plain = strong_components(rows(n, edges))
                for weights in ((2,), (7, 1, 3), (2**32 - 1, 5)):
                    heavy = Rows(n, [(u, v, weights[k % len(weights)]) for k, (u, v) in enumerate(edges)])
                    self.assertEqual(strong_components(heavy), plain, edges)
                    self.assertIsNone(strong_check(heavy, plain))
                # An edge of weight 0 is no edge.
                if n and (n - 1, 0) not in edges:
                    with_none = Rows(n, [(u, v, 1) for u, v in edges] + [(n - 1, 0, 0)])
                    self.assertEqual(strong_components(with_none), plain, edges)


class StrongCheckAgainstTheMeaning(unittest.TestCase):
    def test_on_two_nodes_the_check_passes_exactly_the_true_values(self):
        passed = 0
        pairs = [(u, v) for u in range(2) for v in range(2)]
        for mask in range(1 << len(pairs)):
            edges = [pair for k, pair in enumerate(pairs) if mask >> k & 1]
            for part in itertools.product(range(3), repeat=2):
                for op, ip in itertools.product(itertools.product(range(2), repeat=2), repeat=2):
                    for od, idp in itertools.product(((0, 0), (0, 1), (1, 0), (1, 1), (0, 2)), repeat=2):
                        for cycle in ([], [0], [1], [0, 1], [1, 0]):
                            value = [list(part), list(op), list(od), list(ip), list(idp), cycle]
                            passed += judged_alike(self, 2, edges, value) is None
        self.assertGreater(passed, 16)

    def test_on_three_nodes_the_check_passes_exactly_the_true_values_near_the_true_one(self):
        for n, edges in ALL_SMALL:
            if n != 3 or bin(len(edges)).count("1") > 1:
                continue
            true = [list(x) for x in reference.strong(n, edges)]
            for which in range(5):
                for at in range(n):
                    for value in range(4):
                        forged = [list(x) for x in true]
                        forged[which][at] = value
                        judged_alike(self, n, edges, forged)

    def test_a_true_value_that_is_not_the_one_the_library_makes_passes(self):
        # Every pair of three nodes joined both ways: the library's trees are stars; paths are as true.
        edges = [(u, v) for u in range(3) for v in range(3) if u != v]
        self.assertEqual(strong_lists(strong_components(rows(3, edges))),
                         ([0, 0, 0], [0, 0, 0], [0, 1, 1], [0, 0, 0], [0, 1, 1], [0, 1]))
        for value in (([0, 0, 0], [0, 0, 1], [0, 1, 2], [0, 2, 0], [0, 2, 1], [0, 1]),
                      ([0, 0, 0], [0, 2, 0], [0, 2, 1], [0, 0, 1], [0, 1, 2], [0, 2, 1]),
                      ([0, 0, 0], [0, 0, 0], [0, 1, 1], [0, 0, 0], [0, 1, 1], [1, 2])):
            self.assertTrue(reference.true_strong(3, edges, *value), value)
            self.assertIsNone(refusal(3, edges, value), value)
        # A path's four nodes alone: any numbering in which the edges go forward, and the cycle of E6 not in its
        # first part.
        n, edges = PATH_AND_ONE_ALONE
        for part in ([0, 1, 2, 3], [1, 2, 3, 0], [0, 2, 3, 1], [0, 1, 3, 2]):
            value = [part, [0, 1, 2, 3], [0] * 4, [0, 1, 2, 3], [0] * 4, []]
            self.assertTrue(reference.true_strong(n, edges, *value))
            self.assertIsNone(refusal(n, edges, value), part)
        n, edges = TRIANGLE_PAIR_TAIL
        value = [list(x) for x in reference.strong(n, edges)]
        value[5] = [3, 4]
        self.assertIsNone(refusal(n, edges, value))


class StrongForged(unittest.TestCase):
    def forged(self, graph, change, test):
        """The true value passes; with the one change it fails the test named, and the package refuses it with the
        reference's words."""
        n, edges = graph
        true = [list(x) for x in reference.strong(n, edges)]
        self.assertEqual(strong_lists(strong_components(rows(n, edges))), tuple(true))
        self.assertIsNone(judged_alike(self, n, edges, true))
        false = [list(x) for x in true]
        change(*false)
        self.assertNotEqual(false, true)
        self.assertEqual(by_the_tests(n, edges, false), test, false)
        got = judged_alike(self, n, edges, false)
        self.assertIsNotNone(got, false)
        return got

    def alone(self, n, edges, value, test):
        """A value made whole, not changed from the true one: it fails the test named, with the reference's words."""
        self.assertEqual(by_the_tests(n, edges, value), test, value)
        self.assertIsNotNone(judged_alike(self, n, edges, value), value)

    def test_a_part_split(self):
        def change(part, op, od, ip, idp, cycle):
            part[:] = [1, 1, 2, 3, 3, 0]
            op[2], od[2], ip[2], idp[2] = 2, 0, 2, 0
            ip[0], idp[0] = 0, 0
            ip[1], idp[1] = 0, 1
        self.forged(TRIANGLE_PAIR_TAIL, change, "membership")

    def test_a_part_split_with_trees_of_its_own(self):
        def change(part, op, od, ip, idp, cycle):
            part[:] = [1, 1, 1, 3, 2, 0]
            op[4], od[4], ip[4], idp[4] = 4, 0, 4, 0
        self.forged(TRIANGLE_PAIR_TAIL, change, "forward")

    def test_two_parts_merged_into_one_number(self):
        def change(part, op, od, ip, idp, cycle):
            part[:] = [1, 1, 1, 1, 1, 0]
        self.forged(TRIANGLE_PAIR_TAIL, change, "one root")

    def test_two_numbers_swapped(self):
        def change(part, op, od, ip, idp, cycle):
            part[:] = [2, 2, 2, 1, 1, 0]
        self.forged(TRIANGLE_PAIR_TAIL, change, "forward")

    def test_a_part_number_moved_past_the_others(self):
        def change(part, op, od, ip, idp, cycle):
            part[5] = 3  # no node is left in part 0
        self.forged(TRIANGLE_PAIR_TAIL, change, "one root")

    def test_a_part_number_moved_so_that_an_edge_goes_back(self):
        n, edges = PATH_AND_ONE_ALONE
        value = [[1, 3, 2, 0], [0, 1, 2, 3], [0] * 4, [0, 1, 2, 3], [0] * 4, []]
        self.alone(n, edges, value, "forward")
        self.assertIn("the edge (1, 2) goes back from part 3 to 2", refusal(n, edges, value))

    def test_a_part_number_missing(self):
        def change(part, op, od, ip, idp, cycle):
            part[:] = [2, 2, 2, 3, 3, 0]
        self.forged(TRIANGLE_PAIR_TAIL, change, "one root")

    def test_a_parent_that_is_no_edge(self):
        def change(part, op, od, ip, idp, cycle):
            op[2] = 0  # 0 -> 2 is no edge, and depths would agree
            od[2] = 1
        self.forged(TRIANGLE_PAIR_TAIL, change, "membership")

    def test_an_in_parent_that_is_no_edge(self):
        def change(part, op, od, ip, idp, cycle):
            ip[1] = 0  # 1 -> 0 is no edge
        self.forged(TRIANGLE_PAIR_TAIL, change, "membership")

    def test_a_tree_edge_turned_round(self):
        def change(part, op, od, ip, idp, cycle):
            op[4], ip[3] = 3, 4
            op[3], ip[4] = 4, 3
        self.forged(TRIANGLE_PAIR_TAIL, change, "trees")

    def test_a_depth_changed(self):
        for which in (2, 4):
            for at, by in ((1, 1), (2, -1), (4, 1), (0, 1)):
                def change(part, op, od, ip, idp, cycle, which=which, at=at, by=by):
                    (part, op, od, ip, idp)[which][at] += by
                named = by_the_tests(*TRIANGLE_PAIR_TAIL, self.changed(change))
                self.assertIn(named, ("membership", "trees"))
                self.forged(TRIANGLE_PAIR_TAIL, change, named)

    def changed(self, change):
        value = [list(x) for x in reference.strong(*TRIANGLE_PAIR_TAIL)]
        change(*value)
        return value

    def test_a_parent_outside_its_part(self):
        def change(part, op, od, ip, idp, cycle):
            op[3], od[3] = 2, 1  # 2 -> 3 is an edge, but 2 lies in another part
        self.forged(TRIANGLE_PAIR_TAIL, change, "trees")

    def test_two_roots_in_one_part(self):
        def change(part, op, od, ip, idp, cycle):
            op[1], od[1] = 1, 0
            op[2], od[2] = 1, 1
        self.forged(TRIANGLE_PAIR_TAIL, change, "one root")

    def test_the_out_root_and_the_in_root_not_one_node(self):
        n, edges = 2, [(0, 1), (1, 0)]
        value = [[0, 0], [0, 0], [0, 1], [1, 1], [1, 0], [0, 1]]
        self.alone(n, edges, value, "one root")

    def test_a_root_that_is_not_the_least_node_of_its_part(self):
        n, edges = 2, [(0, 1), (1, 0)]
        value = [[0, 0], [1, 1], [1, 0], [1, 1], [1, 0], [0, 1]]
        self.alone(n, edges, value, "least root")
        self.assertIsNone(judged_alike(self, n, edges, [[0, 0], [0, 0], [0, 1], [0, 0], [0, 1], [0, 1]]))

    def test_an_empty_cycle_where_there_is_one(self):
        def change(part, op, od, ip, idp, cycle):
            cycle.clear()
        self.forged(TRIANGLE_PAIR_TAIL, change, "cycle")

    def test_a_cycle_with_a_step_that_is_no_edge(self):
        def change(part, op, od, ip, idp, cycle):
            cycle[:] = [0, 2, 1]
        self.forged(TRIANGLE_PAIR_TAIL, change, "membership")

    def test_a_cycle_not_closed(self):
        def change(part, op, od, ip, idp, cycle):
            cycle[:] = [0, 1]
        self.forged(TRIANGLE_PAIR_TAIL, change, "membership")

    def test_a_cycle_that_repeats_a_node(self):
        def change(part, op, od, ip, idp, cycle):
            cycle[:] = [0, 1, 2, 0, 1, 2]
        self.forged(TRIANGLE_PAIR_TAIL, change, "cycle")

    def test_a_cycle_on_a_graph_with_none(self):
        def change(part, op, od, ip, idp, cycle):
            cycle[:] = [0, 1]
        self.forged(PATH_AND_ONE_ALONE, change, "membership")

    def test_a_loop_named_where_there_is_none(self):
        def change(part, op, od, ip, idp, cycle):
            cycle[:] = [3]
        self.forged(PATH_AND_ONE_ALONE, change, "membership")

    def test_an_edge_that_goes_back_against_the_order(self):
        def change(part, op, od, ip, idp, cycle):
            part[:] = [3, 2, 1, 0]
        self.forged(PATH_AND_ONE_ALONE, change, "forward")

    def test_a_loop_left_out_of_the_cycle_and_its_node_alone(self):
        n, edges = 1, [(0, 0)]
        value = [[0], [0], [0], [0], [0], []]
        self.alone(n, edges, value, "cycle")

    def test_a_value_of_another_number_of_nodes(self):
        n, edges = TRIANGLE_PAIR_TAIL
        for size in (0, 5, 7):
            other = reference.strong(size, [(u, v) for u, v in edges if u < size and v < size])
            self.alone(n, edges, [list(x) for x in other], "sizes")

    def test_a_parent_or_a_cycle_node_not_below_the_nodes(self):
        for value in (6, 7, MOST):
            for which, at in ((1, 5), (3, 5), (5, 0), (5, 2)):
                def change(part, op, od, ip, idp, cycle, which=which, at=at, value=value):
                    (part, op, od, ip, idp, cycle)[which][at] = value
                self.forged(TRIANGLE_PAIR_TAIL, change, "sizes")

    def test_a_part_number_not_below_the_nodes(self):
        # Some number below the count has then no node, so no root: the third test fails. The lists are refused
        # before the check, as no value, so that the check never holds a root for each of 2^32 parts.
        for value in (6, 7, MOST):
            def change(part, op, od, ip, idp, cycle, value=value):
                part[5] = value
            said = self.forged(TRIANGLE_PAIR_TAIL, change, "one root")
            self.assertTrue(said.startswith("graph strong is not defined here: node 5: its part number"), said)
        # At the number of nodes less one it is a value, and the check judges it.
        value = [list(x) for x in reference.strong(*TRIANGLE_PAIR_TAIL)]
        value[0][5] = 5
        self.assertEqual(StrongComponents.from_parts(*value).count(), 6)
        self.alone(*TRIANGLE_PAIR_TAIL, value, "one root")

    def test_a_depth_at_the_greatest_number_is_refused_and_never_wraps(self):
        n, edges = 2, [(0, 1), (1, 0)]
        for od in ([MOST, 0], [MOST, MOST], [0, MOST], [MOST - 1, MOST]):
            for op in ([0, 0], [1, 0], [0, 1], [1, 1]):
                value = [[0, 0], op, od, [0, 0], [0, 1], [0, 1]]
                self.assertIsNotNone(judged_alike(self, n, edges, value), value)

    def test_every_change_of_one_number_of_a_small_value_is_judged_where_the_reference_judges_it(self):
        tried = 0
        for n, edges in ALL_SMALL + [(e[0], e[1]) for e in STRONG_EXAMPLES]:
            true = [list(x) for x in reference.strong(n, edges)]
            for which in range(6):
                spots = range(len(true[which]) + (which == 5))
                for at in spots:
                    for value in sorted({0, 1, n - 1, n, n + 1, MOST} - {-1}):
                        forged = [list(x) for x in true]
                        if at == len(forged[which]):
                            forged[which].append(value)
                        else:
                            forged[which][at] = value
                        judged_alike(self, n, edges, forged)
                        tried += 1
            if true[5]:
                for drop in range(len(true[5])):
                    forged = [list(x) for x in true]
                    del forged[5][drop]
                    judged_alike(self, n, edges, forged)
        self.assertGreater(tried, 10_000)

    def test_one_number_of_six_true_values_changed_gives_the_lines_the_javascript_test_holds(self):
        lines, passed = [], 0
        graphs = [(1, [(0, 0)]), (2, [(0, 1), (1, 0)]), PATH_AND_ONE_ALONE, TRIANGLE_PAIR_TAIL,
                  STRONG_EXAMPLES[6][:2], STRONG_EXAMPLES[8][:2]]
        for n, edges in graphs:
            true = [list(x) for x in strong_lists(strong_components(rows(n, edges)))]
            for which in range(6):
                for at in range(len(true[which]) + (which == 5)):
                    for value in sorted({0, 1, n - 1, n, n + 1, MOST}):
                        forged = [list(x) for x in true]
                        forged[which][at:at + 1] = [value]
                        said = judged_alike(self, n, edges, forged)
                        lines.append("pass" if said is None else said.replace(" is not defined here: ", ": ", 1))
                        passed += said is None
        self.assertEqual((passed, len(lines) - passed), (104, 775))
        self.assertEqual(hashlib.sha256("\n".join(lines).encode()).hexdigest(),
                         "5807a04d43166bc09736b3759eb88cf59808309126d4bdde28438e56b6de6770")

    def test_lists_of_unequal_lengths_are_no_value(self):
        good = [[0], [0], [0], [0], [0], [0]]
        for which in range(5):
            for length in (0, 2):
                value = [list(x) for x in good]
                value[which] = [0] * length
                self.assertEqual(by_the_tests(1, [(0, 0)], value), "value")
                with self.assertRaises(OutsideDomain) as caught:
                    StrongComponents.from_parts(*value)
                self.assertEqual(str(caught.exception), reference.strong_refusal(1, [(0, 0)], *value))
        for cycle in ([], [0, 0, 0], [MOST] * 3):
            self.assertEqual(StrongComponents.from_parts(*good[:5], cycle).cycle(), cycle)
        made = StrongComponents.from_parts([0], [MOST], [MOST], [MOST], [MOST], [MOST])
        self.assertEqual(strong_lists(made), ([0], [MOST], [MOST], [MOST], [MOST], [MOST]))
        self.assertEqual(made.bytes(), reference.strong_record([0], [MOST], [MOST], [MOST], [MOST], [MOST]))
        self.assertEqual(made.digest(), hashlib.sha256(made.bytes()).hexdigest())
        empty = StrongComponents.from_parts([], [], [], [], [], [])
        self.assertEqual((empty.nodes(), empty.count(), empty.order()), (0, 0, []))


class StrongDeep(unittest.TestCase):
    def test_a_path_a_ring_and_a_turned_ring_of_two_hundred_thousand_nodes(self):
        n = 200_000
        up = [(v, v + 1) for v in range(n - 1)]
        down = [(v + 1, v) for v in range(n - 1)]
        for edges, count in ((up, n), (down, n), (up + [(n - 1, 0)], 1), (down + [(0, n - 1)], 1)):
            graph = rows(n, edges)
            parts = strong_components(graph)
            self.assertEqual(parts.count(), count)
            self.assertIsNone(strong_check(graph, parts))
            part = parts.part()
            if count == n:
                self.assertEqual(parts.cycle(), [])
                self.assertTrue(all(part[u] < part[v] for u, v in edges))
            else:
                self.assertEqual(part, [0] * n)
                self.assertEqual(len(parts.cycle()), n)
                self.assertEqual(sorted(parts.out_depth()), list(range(n)))
                self.assertEqual(sorted(parts.in_depth()), list(range(n)))


if __name__ == "__main__":
    unittest.main()
