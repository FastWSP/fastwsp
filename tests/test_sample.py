"""fastwsp.measure.sample on the built package: a sample quantile by a rule named by its number, and exact limits
for a share of an endless pool.

The worked values of the nine rules and of the limits, the laws on small cases against plain Python fractions, the
extremes of the whole numbers, the bytes and digests the crate pins, the checkers on true and forged claims, and each
refusal by its class and its operation.
"""
import hashlib
import importlib.util
import unittest
from fractions import Fraction as F
from itertools import combinations_with_replacement
from math import comb, floor
from pathlib import Path

import fastwsp
from fastwsp.measure.sample import (Proportion, Quantile, check_proportion, check_quantile, proportion,
                                    proportion_at_least, quantile)

I128_MIN, I128_MAX = -(1 << 127), (1 << 127) - 1
ALPHA = F(1, 20)


def table(n, p, rule):
    """The nine rules in plain fractions: (lower index, upper index, weight)."""
    m = {3: F(-1, 2), 5: F(1, 2), 6: p, 7: 1 - p, 8: (p + 1) / 3, 9: p / 4 + F(3, 8)}.get(rule, F(0))
    h = n * p + m
    j = floor(h)
    g = h - j
    if rule == 1:
        gamma = F(0) if g == 0 else F(1)
    elif rule == 2:
        gamma = F(1, 2) if g == 0 else F(1)
    elif rule == 3:
        gamma = F(0) if g == 0 and j % 2 == 0 else F(1)
    else:
        gamma = g
    return min(max(j, 1), n), min(max(j + 1, 1), n), gamma


def up(n, x, t):
    return sum(comb(n, i) * t**i * (1 - t) ** (n - i) for i in range(x, n + 1))


def down(n, x, t):
    return sum(comb(n, i) * t**i * (1 - t) ** (n - i) for i in range(0, x + 1))


def head(line):
    data = line.encode()
    while (len(data) + 1) % 8:
        data += b" "
    return data + b"\n"


def frac(value):
    value = F(value)
    return value.numerator.to_bytes(16, "little", signed=True) + value.denominator.to_bytes(16, "little", signed=True)


class Quantiles(unittest.TestCase):
    def test_the_worked_values_of_each_rule(self):
        five = [1, 2, 4, 8, 16]
        expected = [(1, 2, 1, 2), (1, 2, 1, 2), (1, 1, 1, 1), (1, 2, F(1, 4), F(5, 4)), (1, 2, F(3, 4), F(7, 4)),
                    (1, 2, F(1, 2), F(3, 2)), (2, 3, 0, 2), (1, 2, F(2, 3), F(5, 3)), (1, 2, F(11, 16), F(27, 16))]
        for rule, want in zip(range(1, 10), expected):
            q = quantile(five, F(1, 4), rule)
            self.assertEqual((q.lower_index, q.upper_index, q.weight, q.value), want, rule)
            self.assertEqual((q.rule, q.count, q.p), (rule, 5, F(1, 4)))
            self.assertIsInstance(q.value, F)
        values = lambda sample, p: [quantile(sample, p, rule).value for rule in range(1, 10)]
        self.assertEqual(values(five, 0), [1] * 9)
        self.assertEqual(values(five, 1), [16] * 9)
        self.assertEqual(values(five, F(1, 2)), [4, 4, 2, 3, 4, 4, 4, 4, 4])
        self.assertEqual(values(five, F(3, 4)), [8, 8, 8, 7, 10, 12, 8, F(32, 3), F(21, 2)])
        self.assertEqual(values(five, F(2, 5)), [2, 3, 2, 2, 3, F(14, 5), F(16, 5), F(44, 15), F(59, 20)])
        self.assertEqual(values(five, F(1, 10)), [1, 1, 1, 1, 1, 1, F(7, 5), 1, 1])
        self.assertEqual(values([1, 2, 3, 4], F(1, 2)), [2, F(5, 2), 2, 2, F(5, 2), F(5, 2), F(5, 2), F(5, 2), F(5, 2)])
        self.assertEqual(values([7], F(1, 3)), [7] * 9)
        self.assertEqual(values([1, 2, 2], F(1, 2)), [2, 2, 2, F(3, 2), 2, 2, 2, 2, 2])

    def test_small_samples_keep_the_table_and_the_laws(self):
        samples = [[0], [-2, 2], [-1, -1, 2], [-2, 0, 0, 1], [-2, -1, 0, 1, 2], [1, 1, 1, 1, 1]]
        for sample in samples:
            n = len(sample)
            for rule in range(1, 10):
                before = sample[0]
                for k in range(13):
                    p = F(k, 12)
                    q = quantile(sample, p, rule)
                    lower, upper, gamma = table(n, p, rule)
                    self.assertEqual((q.lower_index, q.upper_index, q.weight), (lower, upper, gamma))
                    self.assertEqual(q.value, (1 - gamma) * sample[lower - 1] + gamma * sample[upper - 1])
                    self.assertTrue(check_quantile(sample, q))
                    self.assertTrue(check_quantile(sample[::-1], q))
                    self.assertTrue(sample[0] <= q.value <= sample[-1] and before <= q.value)
                    before = q.value
                    moved = quantile([F(3, 2) * v + 5 for v in sample], p, rule)
                    self.assertEqual(moved.value, F(3, 2) * q.value + 5)
                self.assertEqual(quantile(sample, 0, rule).value, sample[0])
                self.assertEqual(quantile(sample, 1, rule).value, sample[-1])

    def test_the_ends_of_the_whole_numbers(self):
        ends = [I128_MIN, I128_MAX]
        for rule in range(1, 10):
            q = quantile(ends, F(1, 2), rule)
            want = {1: (1, 2, 0, I128_MIN), 4: (1, 2, 0, I128_MIN), 3: (1, 1, 1, I128_MIN)}.get(rule, (1, 2, F(1, 2), F(-1, 2)))
            self.assertEqual((q.lower_index, q.upper_index, q.weight, q.value), want, rule)
            self.assertTrue(check_quantile(ends, q))
            self.assertEqual(Quantile.read(q.bytes()), q)
        with self.assertRaises(fastwsp.Overflow) as caught:
            quantile(ends, F(1, I128_MAX), 9)
        self.assertEqual(caught.exception.operation, "sample quantile")
        with self.assertRaises(fastwsp.Overflow):
            quantile([F(1, I128_MAX), F(1, I128_MAX - 2)], F(1, 2), 2)
        self.assertEqual([quantile([0, 0, 0], F(1, 2), rule).value for rule in range(1, 10)], [0] * 9)

    def test_a_forged_claim_is_refused(self):
        sample = [-2, -1, -1, 1, 2]
        q = quantile(sample, F(5, 12), 8)
        fields = [q.rule, q.p, q.count, q.lower_index, q.upper_index, q.weight, q.lower, q.upper, q.value]
        self.assertTrue(check_quantile(sample, Quantile(*fields)))
        self.assertEqual(Quantile(*fields), q)
        for place in range(2, 9):
            forged = list(fields)
            forged[place] += 1
            self.assertFalse(check_quantile(sample, Quantile(*forged)), place)
        self.assertFalse(check_quantile([], q))
        self.assertFalse(check_quantile(sample, Quantile(12, *fields[1:])))
        self.assertFalse(check_quantile(sample, Quantile(q.rule, F(3, 2), *fields[2:])))
        self.assertFalse(check_quantile(sample[:4], q))

    def test_bytes_and_digest(self):
        q = quantile([1, 2, 4, 8, 16], F(3, 4), 8)
        data = (head("sample quantile 8") + (5).to_bytes(8, "little") + (4).to_bytes(8, "little")
                + (5).to_bytes(8, "little") + frac(F(3, 4)) + frac(F(1, 3)) + frac(8) + frac(16) + frac(F(32, 3)))
        self.assertEqual(q.bytes(), data)
        self.assertEqual(len(data), 208)
        self.assertEqual(q.digest(), hashlib.sha256(data).hexdigest())
        self.assertEqual(q.digest(), "f15fb5190e3a43b1d5f1d7f627d66a9b2d192682f053bf150029d9fa60d919a5")
        self.assertEqual(Quantile.read(data), q)
        self.assertIn("Quantile(rule=8", repr(q))
        for bad in (data[:207], data + b"\0", b"", data[:16] + b"0" + data[17:], data[:48] + frac(1)[:16] + (0).to_bytes(16, "little") + data[80:],
                    data[:48] + (2).to_bytes(16, "little") + (4).to_bytes(16, "little") + data[80:]):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                Quantile.read(bad)
            self.assertEqual(caught.exception.operation, "reading a sample quantile")

    def test_refusals(self):
        for args in (([1, 2], F(1, 2), 0), ([1, 2], F(1, 2), 10), ([1, 2], F(-1, 2), 7), ([1, 2], F(3, 2), 7),
                     ([], F(1, 2), 7), ([2, 1], F(1, 2), 7)):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                quantile(*args)
            self.assertEqual(caught.exception.operation, "sample quantile")
        with self.assertRaises(fastwsp.InexactRefused):
            quantile([1.5], F(1, 2), 7)
        with self.assertRaises(fastwsp.InexactRefused):
            quantile([1], 0.5, 7)
        with self.assertRaises(fastwsp.Refused):
            quantile([1], F(1, 2), True)


class Proportions(unittest.TestCase):
    def test_the_worked_limits(self):
        expected = [(0, 0, 8, 0, 1), (0, 1, 8, 0, F(125, 128)), (1, 1, 8, F(3, 128), 1), (0, 30, 16, 0, F(7583, 65536)),
                    (30, 30, 16, F(57953, 65536), 1), (15, 30, 16, F(10255, 32768), F(22513, 32768)),
                    (29, 30, 16, F(13563, 16384), F(65481, 65536)), (3, 10, 16, F(4373, 65536), F(5345, 8192)),
                    (3, 10, 8, F(17, 256), F(21, 32)), (3, 10, 1, 0, 1), (1, 2, 4, 0, 1)]
        for x, n, bits, lower, upper in expected:
            limits = proportion(x, n, ALPHA, bits)
            self.assertEqual((limits.successes, limits.trials, limits.alpha, limits.bits), (x, n, ALPHA, bits))
            self.assertEqual((limits.lower, limits.upper), (lower, upper), (x, n, bits))
            self.assertTrue(check_proportion(limits))
        self.assertEqual(proportion(15, 30, ALPHA), proportion(15, 30, ALPHA, 16, 64))
        self.assertEqual(up(10, 3, F(17, 256)), F(7456569716538728008535, 302231454903657293676544))
        for share, want in ((0, True), (F(1, 2), True), (F(7, 8), True), (F(8, 9), False), (F(9, 10), False), (1, False)):
            self.assertIs(proportion_at_least(30, 30, ALPHA, share), want, share)

    def test_small_counts_keep_the_laws(self):
        for alpha in (F(1, 20), F(1, 10), F(1, 100)):
            for n in range(0, 7):
                for x in range(0, n + 1):
                    for bits in (1, 4, 9):
                        step = F(1, 1 << bits)
                        limits = proportion(x, n, alpha, bits, 8)
                        lower, upper = limits.lower, limits.upper
                        self.assertEqual((lower / step).denominator, 1)
                        self.assertEqual((upper / step).denominator, 1)
                        if x == 0:
                            self.assertEqual(lower, 0)
                        else:
                            self.assertTrue(up(n, x, lower) <= alpha / 2 < up(n, x, lower + step))
                        if x == n:
                            self.assertEqual(upper, 1)
                        else:
                            self.assertTrue(down(n, x, upper) <= alpha / 2 < down(n, x, upper - step))
                        mirror = proportion(n - x, n, alpha, bits, 8)
                        self.assertEqual((mirror.lower, mirror.upper), (1 - upper, 1 - lower))
                        self.assertTrue(proportion_at_least(x, n, alpha, lower, 8))
                        if lower < 1:
                            self.assertFalse(proportion_at_least(x, n, alpha, lower + step, 8))
                        self.assertTrue(check_proportion(limits, 8))
                        for moved in ((lower + step, upper), (lower - step, upper), (lower, upper + step),
                                      (lower, upper - step), (lower + step / 2, upper)):
                            self.assertFalse(check_proportion(Proportion(x, n, alpha, bits, *moved), 8))

    def test_the_budget_and_the_largest_counts(self):
        coarse = proportion(15, 30, ALPHA, 16, 6)
        self.assertEqual((coarse.bits, coarse.lower, coarse.upper), (6, F(5, 16), F(11, 16)))
        self.assertTrue(check_proportion(coarse, 6))
        top = (1 << 64) - 1
        for args in ((15, 30, ALPHA, 16, 3), (100, 200, ALPHA, 16, 1), (0, top, ALPHA, 64, 4096),
                     (top, top, ALPHA, 64, 4096), (0, 261_953, ALPHA, 1, 4096)):
            with self.assertRaises(fastwsp.BudgetSpent) as caught:
                proportion(*args)
            self.assertEqual(caught.exception.budget, args[4])
        most = proportion(0, 261_952, ALPHA, 1, 4096)
        self.assertEqual((most.bits, most.lower, most.upper), (1, 0, F(1, 2)))
        none = proportion(0, 0, ALPHA, 64, 1)
        self.assertEqual((none.bits, none.lower, none.upper), (64, 0, 1))
        self.assertTrue(check_proportion(none, 1))
        with self.assertRaises(fastwsp.BudgetSpent):
            proportion_at_least(15, 30, ALPHA, F(1, I128_MAX), 1)
        self.assertTrue(proportion_at_least(15, 30, ALPHA, F(1, I128_MAX), 63))
        fine = proportion(15, 30, ALPHA)
        with self.assertRaises(fastwsp.BudgetSpent):
            check_proportion(fine, 10)
        self.assertTrue(check_proportion(fine, 11))
        finest = proportion(2, 3, ALPHA, 64)
        self.assertEqual(finest.bits, 64)
        self.assertTrue(check_proportion(finest))
        for lower, upper in ((0, 1), (0, 0), (1, 1), (1, 0)):
            self.assertIs(check_proportion(Proportion(1, 2, ALPHA, 0, lower, upper), 1), (lower, upper) == (0, 1))

    def test_bytes_and_digest(self):
        limits = proportion(3, 10, ALPHA, 8)
        data = (head("sample proportion 8") + (3).to_bytes(8, "little") + (10).to_bytes(8, "little")
                + frac(F(1, 20)) + frac(F(17, 256)) + frac(F(21, 32)))
        self.assertEqual(limits.bytes(), data)
        self.assertEqual(len(data), 136)
        self.assertEqual(limits.digest(), hashlib.sha256(data).hexdigest())
        self.assertEqual(limits.digest(), "e202f61648aeaecfa1feaa2db3fe0cb393e24897a6e50ac7cb148476cb501f2f")
        self.assertEqual(Proportion.read(data), limits)
        self.assertIn("Proportion(successes=3, trials=10", repr(limits))
        for bad in (data[:135], data + b"\0", b"", head("sample proportion 65") + data[24:],
                    head("sample proportion 08") + data[24:], data[:40] + frac(1)[:16] + (0).to_bytes(16, "little") + data[72:]):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                Proportion.read(bad)
            self.assertEqual(caught.exception.operation, "reading a sample proportion")

    def test_refusals(self):
        for args in ((2, 1, ALPHA, 16, 64), (1, 2, 0, 16, 64), (1, 2, 1, 16, 64), (1, 2, F(-1, 20), 16, 64),
                     (1, 2, F(3, 2), 16, 64), (1, 2, ALPHA, 0, 64), (1, 2, ALPHA, 65, 64)):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                proportion(*args)
            self.assertEqual(caught.exception.operation, "sample proportion")
        for budget in (0, 4097):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                proportion(1, 2, ALPHA, 16, budget)
            self.assertEqual(caught.exception.operation, "wide budget")
            with self.assertRaises(fastwsp.OutsideDomain):
                proportion_at_least(1, 2, ALPHA, F(1, 2), budget)
            with self.assertRaises(fastwsp.OutsideDomain):
                check_proportion(Proportion(1, 2, ALPHA, 1, 0, 1), budget)
        for share in (F(3, 2), F(-1, 2)):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                proportion_at_least(1, 2, ALPHA, share)
            self.assertEqual(caught.exception.operation, "sample proportion")
        self.assertFalse(check_proportion(Proportion(2, 1, ALPHA, 1, 0, 1)))
        self.assertFalse(check_proportion(Proportion(1, 2, F(3, 2), 1, 0, 1)))
        self.assertFalse(check_proportion(Proportion(1, 2, ALPHA, 65, 0, 1)))
        with self.assertRaises(fastwsp.InexactRefused):
            proportion(1, 2, 0.05)
        with self.assertRaises(fastwsp.Refused):
            proportion(-1, 2, ALPHA)


# ---- against tests/reference/sample.py, a plain reference written apart that shares no code with the library ----

def _reference():
    spec = importlib.util.spec_from_file_location("reference_sample", Path(__file__).resolve().parent / "reference" / "sample.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref = _reference()


def built(call):
    """What the package answers: a value, or the class of its refusal and the field that class carries."""
    try:
        return "value", call()
    except fastwsp.BudgetSpent as e:
        return "BudgetSpent", e.budget
    except fastwsp.OutsideDomain as e:
        return "OutsideDomain", e.operation
    except fastwsp.Overflow as e:
        return "Overflow", e.operation


def said(call):
    """What the reference answers, in the same form."""
    try:
        return "value", call()
    except ref.Refused as e:
        return e.kind, e.detail


def qfields(q):
    return (q.rule, q.p, q.count, q.lower_index, q.upper_index, q.weight, q.lower, q.upper, q.value)


def pfields(v):
    return (v.successes, v.trials, v.alpha, v.bits, v.lower, v.upper)


SAMPLES = [list(map(F, c)) for size in range(1, 6) for c in combinations_with_replacement(range(-2, 3), size)]
PS = [F(k, 12) for k in range(13)]


class ReferenceQuantile(unittest.TestCase):
    def test_every_small_sample_every_p_and_rule_is_the_references(self):
        self.assertEqual(len(SAMPLES), 251)
        cases = 0
        for sample in SAMPLES:
            for p in PS:
                for rule in range(1, 10):
                    got = qfields(quantile(sample, p, rule))
                    self.assertEqual(got, ref.quantile(sample, p, rule), (sample, p, rule))
                    claim = Quantile(*got)
                    self.assertTrue(check_quantile(sample, claim))
                    self.assertTrue(check_quantile(sample[::-1], claim))
                    self.assertTrue(ref.check_quantile(sample[::-1], got))
                    cases += 1
        self.assertEqual(cases, 29_367)

    def test_each_field_of_a_true_claim_changed_by_one_is_judged_as_the_reference_judges_it(self):
        claims = 0
        for sample in SAMPLES[::5]:
            for p in PS[::3]:
                for rule in (1, 3, 4, 7, 9):
                    true = qfields(quantile(sample, p, rule))
                    self.assertTrue(check_quantile(sample, Quantile(*true)), "the control")
                    for field in range(9):
                        for delta in (-1, 1):
                            forged = list(true)
                            forged[field] = forged[field] + delta
                            if field in (2, 3, 4) and forged[field] < 0:
                                continue
                            if field == 1 and not 0 <= forged[1] <= 1:
                                forged[1] = true[1] + F(delta, 7)
                            verdict = check_quantile(sample[::-1], Quantile(*forged))
                            self.assertEqual(verdict, ref.check_quantile(sample, tuple(forged)), (sample, p, rule, field))
                            if field >= 2:
                                self.assertFalse(verdict, (sample, p, rule, field))
                    claims += 1
        self.assertGreaterEqual(claims, 200)

    def test_refusals_come_in_the_stated_order(self):
        cases = [([], F(1, 2), 0), ([F(2), F(1)], F(3, 2), 7), ([], F(3, 2), 7), ([F(2), F(1)], F(1, 2), 10),
                 ([F(2), F(1)], F(1, 2), 7), ([], F(1, 2), 7),
                 ([F(I128_MIN), F(I128_MAX)], F(1, I128_MAX), 9), ([F(1, I128_MAX), F(1, I128_MAX - 2)], F(1, 2), 2),
                 ([F(I128_MIN), F(I128_MAX)], F(1, 2), 5), ([F(I128_MAX), F(I128_MAX)], F(1, 3), 7)]
        for sample, p, rule in cases:
            want = said(lambda: ref.quantile(sample, p, rule))
            got = built(lambda: qfields(quantile(sample, p, rule)))
            self.assertEqual(got, want, (sample, p, rule))

    def test_the_largest_counts_in_a_claim_are_judged_without_a_fault(self):
        sample = [F(1), F(2)]
        true = qfields(quantile(sample, F(1, 2), 7))
        for field in (2, 3, 4):
            for big in ((1 << 64) - 1, (1 << 64) - 2, 1 << 63):
                forged = list(true)
                forged[field] = big
                self.assertFalse(check_quantile(sample, Quantile(*forged)))
        extreme = [F(I128_MIN), F(I128_MIN), F(I128_MAX), F(I128_MAX)]
        for rule in range(1, 10):
            for p in (F(0), F(1, I128_MAX), F(1, 2), F(I128_MAX - 1, I128_MAX), F(1)):
                answer = built(lambda: qfields(quantile(extreme, p, rule)))
                self.assertEqual(answer, said(lambda: ref.quantile(extreme, p, rule)), (rule, p))
                if answer[0] == "value":
                    self.assertTrue(check_quantile(extreme[::-1], Quantile(*answer[1])))

    def test_bytes_and_their_reading_are_the_references(self):
        true = qfields(quantile([F(1), F(2), F(4), F(8), F(16)], F(1, 4), 9))
        data = Quantile(*true).bytes()
        self.assertEqual(data, ref.quantile_bytes(true))
        self.assertEqual(Quantile(*true).digest(), ref.digest(data))
        for i in range(len(data)):
            for byte in (0x00, 0x30, 0x31, 0x39, 0xff):
                mutated = data[:i] + bytes([byte]) + data[i + 1:]
                got = built(lambda: qfields(Quantile.read(mutated)))
                self.assertEqual(got, said(lambda: ref.read_quantile(mutated)), (i, byte))
        for cut in (data[:-1], data + b"\x00", b""):
            self.assertEqual(built(lambda: Quantile.read(cut))[0], "OutsideDomain")

    def test_the_median_property_as_hyndman_and_fan_mark_it(self):
        # Property P6 (Table 1, p. 361): the value at p = 1/2 is the sample median. Tables 2 and 3 (pp. 363-364) mark it
        # for definitions 2 and 5 to 9, for definition 1 where n is odd, and not for definitions 3 and 4.
        half = F(1, 2)
        for sample in SAMPLES:
            n = len(sample)
            median = sample[n // 2] if n % 2 else (sample[n // 2 - 1] + sample[n // 2]) / 2
            for rule in (2, 5, 6, 7, 8, 9) + ((1,) if n % 2 else ()):
                self.assertEqual(quantile(sample, half, rule).value, median, (sample, rule))
        four = [F(1), F(2), F(3), F(4)]
        for rule in (1, 3, 4):
            self.assertNotEqual(quantile(four, half, rule).value, F(5, 2), rule)


ALPHAS = (F(1, 20), F(1, 10), F(1, 100))


class ReferenceProportion(unittest.TestCase):
    def test_every_small_count_is_the_references_and_passes_the_check(self):
        cases = 0
        for n in range(9):
            for x in range(n + 1):
                for alpha in ALPHAS:
                    for bits in range(1, 11):
                        got = pfields(proportion(x, n, alpha, bits, 64))
                        self.assertEqual(got, ref.proportion(x, n, alpha, bits, 64), (x, n, alpha, bits))
                        self.assertTrue(check_proportion(Proportion(*got)))
                        self.assertTrue(ref.check_proportion(got))
                        cases += 1
        self.assertEqual(cases, 1_350)

    def test_each_end_moved_and_each_count_changed_is_judged_as_the_reference_judges_it(self):
        for n in range(9):
            for x in range(n + 1):
                for alpha in ALPHAS:
                    for bits in (1, 2, 5, 10):
                        true = pfields(proportion(x, n, alpha, bits))
                        step = F(1, 1 << bits)
                        forgeries = []
                        for field, delta in ((4, -step), (4, step), (5, -step), (5, step)):
                            forged = list(true)
                            forged[field] += delta
                            forgeries.append(forged)
                        for field, delta in ((0, -1), (0, 1), (1, -1), (1, 1), (3, -1), (3, 1)):
                            forged = list(true)
                            forged[field] += delta
                            if forged[field] >= 0:
                                forgeries.append(forged)
                        for forged in forgeries:
                            verdict = check_proportion(Proportion(*forged))
                            self.assertEqual(verdict, ref.check_proportion(tuple(forged)), (true, forged))
                        for share in (true[4], true[4] + step, true[4] + step / 2, F(0), F(1)):
                            if share <= 1:
                                self.assertEqual(proportion_at_least(x, n, alpha, share),
                                                 ref.proportion_at_least(x, n, alpha, share), (x, n, alpha, share))

    def test_a_claim_off_the_grid_or_outside_the_unit_is_false(self):
        for forged in ((3, 10, F(1, 20), 8, F(17, 256) + F(1, 1 << 20), F(21, 32)), (3, 10, F(1, 20), 8, F(17, 256), F(5, 4)),
                       (3, 10, F(1, 20), 8, F(-1, 256), F(21, 32)), (0, 1, F(1, 20), 0, F(0), F(1)),
                       (1, 1, F(1, 20), 0, F(0), F(1)), (1, 2, F(1, 20), 0, F(0), F(1)), (1, 2, F(1, 20), 0, F(1), F(1))):
            self.assertEqual(check_proportion(Proportion(*forged)), ref.check_proportion(forged), forged)

    def test_the_budget_formula_and_the_refusals_in_their_order(self):
        alpha = F(1, 20)
        for x, n, a, bits, budget in ((0, 0, alpha, 64, 1), (15, 30, alpha, 16, 6), (15, 30, alpha, 16, 3),
                                      (100, 200, alpha, 16, 1), (2, 1, F(0), 0, 0), (1, 2, F(0), 0, 0), (1, 2, alpha, 0, 0),
                                      (1, 2, alpha, 65, 4097), (1, 2, alpha, 16, 0), (1, 2, alpha, 16, 4097),
                                      (0, 261_952, alpha, 1, 4096), (0, 261_953, alpha, 1, 4096),
                                      (0, (1 << 64) - 1, alpha, 64, 4096), ((1 << 64) - 1, (1 << 64) - 1, alpha, 64, 4096),
                                      (5, 7, F(1, 3), 64, 13), (1, 64, alpha, 5, 8), (1, 64, alpha, 5, 7)):
            got = built(lambda: pfields(proportion(x, n, a, bits, budget)))
            want = said(lambda: ref.proportion(x, n, a, bits, budget))
            self.assertEqual(got[0], want[0], (x, n, a, bits, budget))
            if got[0] != "value" or n <= 64:
                self.assertEqual(got, want, (x, n, a, bits, budget))
            else:
                self.assertEqual(got[1][3], want[1][3], (x, n, a, bits, budget))
        self.assertEqual(built(lambda: proportion_at_least(2, 1, F(0), F(3, 2), 0)), ("OutsideDomain", "sample proportion"))
        self.assertEqual(built(lambda: proportion_at_least(1, 2, F(0), F(3, 2), 0)), ("OutsideDomain", "sample proportion"))
        self.assertEqual(built(lambda: proportion_at_least(1, 2, alpha, F(3, 2), 0)), ("OutsideDomain", "sample proportion"))
        self.assertEqual(built(lambda: proportion_at_least(1, 2, alpha, F(1, 2), 0)), ("OutsideDomain", "wide budget"))
        self.assertEqual(built(lambda: check_proportion(Proportion(2, 1, F(0), 99, F(5), F(-1)), 0)), ("OutsideDomain", "wide budget"))

    def test_bytes_and_their_reading_are_the_references(self):
        true = pfields(proportion(3, 10, F(1, 20), 8))
        data = Proportion(*true).bytes()
        self.assertEqual(data, ref.proportion_bytes(true))
        self.assertEqual(Proportion(*true).digest(), ref.digest(data))
        for i in range(len(data)):
            for byte in (0x00, 0x30, 0x31, 0x36, 0x39, 0xff):
                mutated = data[:i] + bytes([byte]) + data[i + 1:]
                got = built(lambda: pfields(Proportion.read(mutated)))
                self.assertEqual(got, said(lambda: ref.read_proportion(mutated)), (i, byte))


if __name__ == "__main__":
    unittest.main()
