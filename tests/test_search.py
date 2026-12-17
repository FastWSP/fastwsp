"""Choosing among k candidates, the arms and the repairs, from Python.

The candidates are the dispatch reference and two of its faults. The host ranks them on its select part, which costs
no call, and a candidate that does not read or fails a free gate is never kept. The trained arm fits the reference's
architecture on labels of the aim part: it spends no call, the same seed gives the same network, and its rate is exact
in either mode.

The arms run their whole loop on the host: the reference and the placebo spend no call, random search spends the
budget, and each run is the one the npm package's tests pin. The repairs find the output bias by structure, and the
structure reader's reading of the reference is already the specification.

The perceptron and Winnow learn from labelled points, one mistake at a time: each run is replayed by a plain
re-implementation with Fraction, which must make the same mistakes and end on the same weights, and the edit carries
the start to the end. The perceptron repairs the network naive Bayes compiles. The averaged perceptron is held to
Collins's mean over every point of every pass, taken here by summing the weights after each point.
"""
import random
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.text import render
from fastwsp.make.data import from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.oracle import Budget, Host
from fastwsp.know.read import RuleList
from fastwsp.search.arm import placebo, random_search, reference, trained
from fastwsp.ground.edit import apply
from fastwsp.ground.net import decide
from fastwsp.make.data import NaiveBayesFold
from fastwsp.search.repair import (Learned, averaged_perceptron, from_reading, invisible, invisible_candidates,
                                   perceptron, visible, winnow)
from fastwsp.search.choose import pick


class Search(unittest.TestCase):
    def setUp(self):
        table = from_rule("D5")
        self.host = Host(table, split(table, seed=20261204), budget=Budget(0))
        self.table = table
        self.d5 = render(table.reference)
        self.hot = render(plant(table.reference, "hot_unit", unit=3))

    def test_the_best_on_select_is_kept(self):
        self.assertEqual(pick(self.host, [self.hot, self.d5]), 1)
        self.assertEqual(pick(self.host, [self.d5, self.d5]), 0)
        self.assertEqual(pick(self.host, ["not a network", self.hot]), 1)
        self.assertIsNone(pick(self.host, ["not a network", "arch 3-2 linear"]))
        self.assertEqual(self.host.calls, 0)

    def test_no_candidates_is_refused(self):
        with self.assertRaises(fastwsp.OutsideDomain):
            pick(self.host, [])

    def test_the_trained_arm_pays_in_labels_not_calls(self):
        run = trained(self.host, self.table.reference, 64, 300, F(1, 10), 0)
        self.assertEqual((run.reported, run.calls), (F(107, 130), 0))
        self.assertEqual(render(run.final).splitlines()[0], self.d5.splitlines()[0])
        for mode in ("exact", "float"):
            host = Host(self.table, split(self.table, seed=20261204), budget=Budget(0), mode=mode)
            with self.assertRaises(fastwsp.InexactRefused) as refusal:
                trained(host, self.table.reference, 8, 10, 0.1, 0)
            self.assertNotIn("exact mode", str(refusal.exception))
            self.assertIn("give an int or a Fraction", str(refusal.exception))
            self.assertEqual(trained(host, self.table.reference, 8, 10, F(1, 10), 0).calls, 0)
        with self.assertRaises(fastwsp.OutsideDomain):
            trained(self.host, self.table.reference, 0, 300, F(1, 10), 0)


class Arms(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", 20261204)
        cls.parts = split(cls.table, 20261204, 16)
        cls.ref = cls.table.reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def host(self, calls):
        return Host(self.table, self.parts, Budget(calls))

    @staticmethod
    def shown(run):
        return run.calls, run.seen, run.aim, run.held_out, run.reported, run.ceiling

    def test_the_reference_arm_puts_the_reference_in_place_for_no_call(self):
        run = reference(self.host(8), self.hot, self.ref)
        self.assertEqual(run.final, self.ref)
        self.assertEqual(self.shown(run), (0, None, (F(109, 255), F(1)), (F(61, 130), F(1)), F(1), F(1)))

    def test_the_placebo_edits_at_random_and_scores_nothing(self):
        run = placebo(self.host(8), self.hot, 2, 7)
        self.assertEqual(self.shown(run), (0, None, (F(109, 255), F(31, 51)), (F(61, 130), F(42, 65)), F(42, 65), F(1)))
        self.assertEqual(placebo(self.host(8), self.hot, 2, 7).final, run.final)

    def test_random_search_spends_the_budget_and_keeps_its_best(self):
        run = random_search(self.host(8), self.hot, 2, 7)
        self.assertEqual(self.shown(run), (8, (F(109, 255), F(137, 255)), (F(109, 255), F(137, 255)),
                                           (F(61, 130), F(7, 13)), F(7, 13), F(1)))
        self.assertEqual(random_search(self.host(8), self.hot, 2, 7).final, run.final)
        self.assertEqual(random_search(self.host(0), self.hot, 2, 7).final, self.hot)


class Repairs(unittest.TestCase):
    SPEC = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"

    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", 20261204)
        cls.ref = cls.table.reference
        cls.bias = plant(cls.ref, "output_bias", row=0)
        cls.spec = RuleList(cls.SPEC, 3, 3)

    def test_a_visible_fault_is_repaired_by_structure(self):
        self.assertEqual(visible(self.bias, self.spec, self.table.domain), (self.ref, ("program", "L3.b[0] = 1")))

    def test_an_invisible_repair_tries_each_transposition_in_order(self):
        self.assertEqual(invisible(self.bias, self.spec, self.table.domain), (None, None))
        candidates = invisible_candidates(self.ref)
        self.assertEqual((len(candidates), candidates[0][1]), (6, ("outputs", [1, 0, 2])))
        swapped = plant(self.ref, "swapped_outputs", rows=(0, 1))
        fixed, move = invisible(swapped, self.spec, self.table.domain)
        self.assertEqual((fixed, move), (self.ref, ("outputs", [1, 0, 2])))

    def test_the_reading_of_a_network_that_meets_its_specification_needs_no_renaming(self):
        self.assertEqual(from_reading(self.ref, self.spec, self.table.domain), (self.ref, None))



def replay_perceptron(w, b, points, passes):
    """Collins (2002), Figure 2, with Fraction: the mistakes as (pass, point, chosen), and the weights."""
    w, b = [row[:] for row in w], b[:]
    mistakes = []
    for t in range(passes):
        before = len(mistakes)
        for i, (x, y) in enumerate(points):
            scores = [sum(F(a) * F(v) for a, v in zip(row, x)) + bias for row, bias in zip(w, b)]
            z = scores.index(max(scores))  # the first of the largest
            if z != y:
                w[y] = [a + F(v) for a, v in zip(w[y], x)]
                w[z] = [a - F(v) for a, v in zip(w[z], x)]
                b[y] += 1
                b[z] -= 1
                mistakes.append((t, i, z))
        if len(mistakes) == before:
            return w, b, mistakes, t + 1, True
    return w, b, mistakes, passes, False


def replay_averaged(w, b, points, passes):
    """Collins (2002), section 2.5, with Fraction: every pass run, the weights summed after each point, over nT."""
    w, b = [row[:] for row in w], b[:]
    sw, sb = [[F(0)] * len(row) for row in w], [F(0)] * len(b)
    for _ in range(passes):
        for x, y in points:
            scores = [sum(F(a) * F(v) for a, v in zip(row, x)) + bias for row, bias in zip(w, b)]
            z = scores.index(max(scores))
            if z != y:
                w[y] = [a + F(v) for a, v in zip(w[y], x)]
                w[z] = [a - F(v) for a, v in zip(w[z], x)]
                b[y] += 1
                b[z] -= 1
            sw = [[s + a for s, a in zip(srow, row)] for srow, row in zip(sw, w)]
            sb = [s + a for s, a in zip(sb, b)]
    steps = len(points) * passes
    return [[s / steps for s in row] for row in sw], [s / steps for s in sb]


def replay_winnow(points, alpha, theta, demote, passes):
    """Littlestone (1988), Algorithms 3 and 4, with Fraction."""
    w = [F(1)] * len(points[0][0])
    mistakes = []
    for t in range(passes):
        before = len(mistakes)
        for i, (x, y) in enumerate(points):
            z = int(sum(wi for wi, xi in zip(w, x) if xi) > theta)
            if z != y:
                w = [(wi * alpha if y else (wi / alpha if demote else F(0))) if xi else wi for wi, xi in zip(w, x)]
                mistakes.append((t, i, z))
        if len(mistakes) == before:
            return w, mistakes, t + 1, True
    return w, mistakes, passes, False


def rows(net):
    """A one-layer network's weights as rows of Fraction, and its biases."""
    out = []
    for line in render(net).splitlines():
        if line.startswith("L1.W"):
            values = [F(v) for v in line.split("= [")[1].rstrip("]").split(", ")]
        elif line.startswith("L1.b"):
            b = [F(v) for v in line.split("= [")[1].rstrip("]").split(", ")]
    width = len(values) // len(b)
    return [values[r * width:(r + 1) * width] for r in range(len(b))], b


class Learning(unittest.TestCase):
    """REPAIR-PERCEPTRON (Collins 2002, Figure 2) and REPAIR-WINNOW (Littlestone 1988, WINNOW1 and WINNOW2)."""

    def test_the_perceptron_is_figure_2_from_any_start_and_its_edit_replays(self):
        rng = random.Random(20261223)
        for _ in range(60):
            d, c = rng.randint(1, 4), rng.randint(2, 4)
            points = [([rng.randint(-3, 3) for _ in range(d)], rng.randrange(c)) for _ in range(rng.randint(1, 12))]
            w0 = [[F(rng.randint(-2, 2), rng.randint(1, 3)) for _ in range(d)] for _ in range(c)]
            b0 = [F(rng.randint(-2, 2)) for _ in range(c)]
            text = f"arch {d}-{c} linear\nL1.W[:, :] = [{', '.join(str(v) for row in w0 for v in row)}]\n" \
                   f"L1.b[:] = [{', '.join(str(v) for v in b0)}]"
            start = fastwsp.ground.text.parse(text)
            passes = rng.randint(1, 6)
            got = perceptron(start, points, passes)
            w, b, mistakes, run, converged = replay_perceptron(w0, b0, points, passes)
            self.assertIsInstance(got, Learned)
            self.assertEqual((got.mistakes, got.passes, got.converged), (mistakes, run, converged))
            self.assertEqual(rows(got.network), (w, b))
            self.assertEqual(apply(start, got.edit), got.network)

    def test_the_averaged_perceptron_is_the_mean_after_every_point_of_every_pass(self):
        rng = random.Random(20261217)
        moved = 0
        for _ in range(60):
            d, c = rng.randint(1, 4), rng.randint(2, 4)
            points = [([rng.randint(-3, 3) for _ in range(d)], rng.randrange(c)) for _ in range(rng.randint(1, 12))]
            w0 = [[F(rng.randint(-2, 2), rng.randint(1, 3)) for _ in range(d)] for _ in range(c)]
            b0 = [F(rng.randint(-2, 2)) for _ in range(c)]
            text = f"arch {d}-{c} linear\nL1.W[:, :] = [{', '.join(str(v) for row in w0 for v in row)}]\n" \
                   f"L1.b[:] = [{', '.join(str(v) for v in b0)}]"
            start = fastwsp.ground.text.parse(text)
            passes = rng.randint(1, 6)
            got = averaged_perceptron(start, points, passes)
            run = perceptron(start, points, passes)
            self.assertIsInstance(got, Learned)
            self.assertEqual((got.mistakes, got.passes, got.converged), (run.mistakes, run.passes, run.converged))
            self.assertEqual(rows(got.network), replay_averaged(w0, b0, points, passes))
            self.assertEqual(apply(start, got.edit), got.network)
            moved += got.network != run.network
        self.assertGreater(moved, 20)

    def test_the_perceptron_repairs_naive_bayes(self):
        docs = [([3, 5, 4], 0), ([3, 0, 5, 2], 0), ([1, 0, 5, 0, 1], 1), ([1, 4, 3, 0], 2), ([4, 2], 2),
                ([2, 2, 2, 5, 1], 2), ([3, 1, 5, 0], 2), ([1, 0, 4], 1)]
        fold = NaiveBayesFold(6, 3)
        for doc, cls in docs:
            fold.add(doc, cls)
        start = fold.network(8)
        points = [([doc.count(t) for t in range(6)], cls) for doc, cls in docs]
        self.assertEqual([i for i, (x, y) in enumerate(points) if decide(start, x) != y], [1])
        learned = perceptron(start, points, 50)
        self.assertEqual((learned.mistakes, learned.passes, learned.converged),
                         ([(0, 1, 2), (1, 1, 2), (2, 1, 2), (3, 1, 2)], 5, True))
        self.assertEqual([decide(learned.network, x) for x, _ in points], [y for _, y in points])
        self.assertEqual(apply(start, learned.edit), learned.network)
        w0, b0 = rows(start)
        self.assertEqual(rows(learned.network), replay_perceptron(w0, b0, points, 50)[:2])
        averaged = averaged_perceptron(start, points, 50)
        self.assertEqual((averaged.mistakes, averaged.passes), (learned.mistakes, learned.passes))
        self.assertEqual(str(averaged.edit), "L1.W[0, 0] = -68813/100\nL1.W[0, 2] = -68813/100\nL1.W[0, 3] = -53813/100\n"
                         "L1.W[0, 5] = -53813/100\nL1.W[2, 0] = -72287/100\nL1.W[2, 2] = -53487/100\n"
                         "L1.W[2, 3] = -72287/100\nL1.W[2, 5] = -72287/100\nL1.b[0] = -50813/100\nL1.b[2] = -25987/100")
        self.assertEqual([decide(averaged.network, x) for x, _ in points], [y for _, y in points])

    def test_winnow_is_littlestones_and_its_network_decides_as_it_does(self):
        rng = random.Random(20261224)
        for _ in range(60):
            n = rng.randint(1, 6)
            points = [([rng.randint(0, 1) for _ in range(n)], rng.randint(0, 1)) for _ in range(rng.randint(1, 16))]
            alpha = rng.choice([F(2), F(3, 2), F(5, 4), F(3)])
            theta = rng.choice([F(n), F(n, 2), F(1), F(1, 3)])
            for variant in ("eliminate", "demote"):
                passes = rng.randint(1, 5)
                got = winnow(points, alpha, theta, variant, passes)
                w, mistakes, run, converged = replay_winnow(points, alpha, theta, variant == "demote", passes)
                self.assertEqual((got.mistakes, got.passes, got.converged), (mistakes, run, converged))
                self.assertEqual(rows(got.network), ([[F(0)] * n, w], [F(0), -theta]))
                for x, _ in points:
                    self.assertEqual(decide(got.network, x), int(sum(wi for wi, xi in zip(w, x) if xi) > theta))

    def test_pins(self):
        learned = perceptron(fastwsp.ground.text.parse("arch 1-2 linear"), [([1], 1), ([-1], 0)], 10)
        self.assertEqual((learned.mistakes, learned.passes, learned.converged), ([(0, 0, 0)], 2, True))
        self.assertEqual(str(learned.edit), "L1.W[0, 0] = -1\nL1.W[1, 0] = 1\nL1.b[0] = -1\nL1.b[1] = 1")
        points = [([1, 1, 1], 1), ([1, 0, 0], 1), ([0, 0, 1], 0), ([0, 1, 0], 1), ([1, 0, 1], 1), ([0, 1, 1], 1)]
        w1 = winnow(points, 2, 2, "eliminate", 5)
        self.assertEqual(w1.mistakes, [(0, 1, 0), (0, 3, 0), (1, 1, 0), (1, 3, 0)])
        self.assertEqual(str(w1.edit), "L1.W[1, 0] = 4\nL1.W[1, 1] = 4")
        self.assertEqual(str(winnow([([1, 1, 0], 0)], 2, 1, "demote", 1).edit), "L1.W[1, 0] = 1/2\nL1.W[1, 1] = 1/2")
        # One mistake at the second point of the first pass, then none: the mean of 0 and three times the last.
        averaged = averaged_perceptron(fastwsp.ground.text.parse("arch 1-2 linear"), [([-1], 0), ([1], 1)], 2)
        self.assertEqual((averaged.mistakes, averaged.passes, averaged.converged), ([(0, 1, 0)], 2, True))
        self.assertEqual(str(averaged.edit), "L1.W[0, 0] = -3/4\nL1.W[1, 0] = 3/4\nL1.b[0] = -3/4\nL1.b[1] = 3/4")
        ten = averaged_perceptron(fastwsp.ground.text.parse("arch 1-2 linear"), [([-1], 0), ([1], 1)], 10)
        self.assertEqual((ten.passes, rows(ten.network)), (2, ([[F(-19, 20)], [F(19, 20)]], [F(-19, 20), F(19, 20)])))

    def test_refusals(self):
        start = fastwsp.ground.text.parse("arch 1-2 linear")
        for args in [([], 1), ([([1], 1)], 0), ([([1, 2], 1)], 1), ([([1], 2)], 1)]:
            with self.assertRaises(fastwsp.OutsideDomain):
                perceptron(start, *args)
        with self.assertRaises(fastwsp.OutsideDomain):
            perceptron(fastwsp.ground.text.parse("arch 1-2-2 relu linear"), [([1], 1)], 1)
        for args in [([], 1), ([([1], 1)], 0), ([([1, 2], 1)], 1), ([([1], 2)], 1)]:
            with self.assertRaises(fastwsp.OutsideDomain):
                averaged_perceptron(start, *args)
        with self.assertRaises(fastwsp.OutsideDomain):
            averaged_perceptron(fastwsp.ground.text.parse("arch 1-2-2 relu linear"), [([1], 1)], 1)
        # The points times the passes past 2^64 cannot be counted, while the perceptron stops after two passes.
        self.assertEqual(perceptron(start, [([-1], 0), ([1], 1)], 2 ** 63).passes, 2)
        with self.assertRaises(fastwsp.Overflow):
            averaged_perceptron(start, [([-1], 0), ([1], 1)], 2 ** 63)
        for points, alpha, variant in [([([1], 1)], 1, "demote"), ([([2], 1)], 2, "demote"), ([([1], 2)], 2, "demote"),
                                       ([([1], 1)], 2, "halve"), ([], 2, "demote")]:
            with self.assertRaises(fastwsp.OutsideDomain):
                winnow(points, alpha, 1, variant, 1)
        with self.assertRaises(fastwsp.Overflow):
            winnow([([1], 0)], F(7, 5), -1, "demote", 1000)


if __name__ == "__main__":
    unittest.main()
