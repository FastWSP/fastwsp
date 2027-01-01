"""fastwsp.ground.num: exp of a fraction between two bounds in fixed point, and exp(x) < q decided or left undecided
(NUM-EXP-FIXED), held against the worked enclosures and decisions of its design to the byte and the digest, the four
at 65,536 places among them, at the ends of the argument, the places and the budget, through each form its whole
numbers cross in, and against forged ends, verdicts and shapes."""

import hashlib
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.num import ExpBelow, ExpFixed, Rational, exp_below, exp_fixed, verify_exp_below, verify_exp_fixed
from fastwsp.ground.wide import WideInteger

I128 = (1 << 127) - 1
D17 = (F(1, 3 << 24), F(154019550987823383580677224005633, 154019547927729872281849439453184))

# x, places, halvings, guard, terms, lo, hi (None where it is long), len(bytes()), digest: the design's examples 1 to
# 25, the last four at 65,536 places.
FIXED = [
    (0, 0, 0, 0, 0, 1, 1, 64, "081e4ef26c69ad0d6bcfa62514f5d0f596018739341407ecad0cf5c201e55fe5"),
    (0, 8, 0, 0, 0, 256, 256, 68, "70057a1784d3b8092bfc21021e02d561e92b69b3bba76be84fc71f4aa6e88352"),
    (1, 0, 1, 36, 11, 2, 3, 66, "b8899fffa86af2dcf8114387f2f90db8c1502efb151c8bf40165fc8ff8f9886f"),
    (1, 8, 1, 36, 13, 695, 696, 70, "76f974067cb5bdefc02b13e818e983c85682aada198569fd41c1740571aea9d0"),
    (1, 64, 1, 36, 24, 50143449209799256682, 50143449209799256683, 105, "3d8472c703a3c64db86f01f14e41e52cbfe6714a5316a1bed2daff6300434a09"),
    (-1, 16, 1, 36, 15, 24109, 24110, 76, "04b73d4a5991fc18cd1c551c97df8d96dc28760a8340de94e0735dd164605b58"),
    (-1, 64, 1, 36, 24, 6786177901268885274, 6786177901268885275, 104, "c836341e8ed08df7bee4e30cb8aebf717004d72cc1bf5b6431a02e3580e959b5"),
    (F(1, 2), 16, 0, 33, 14, 108050, 108051, 79, "dc946fc01f0d474bc1de8b710d155983694db7786a2ce165d2c6f50f7ca5dcf0"),
    (F(-1, 2), 16, 0, 33, 14, 39749, 39750, 78, "a62e08750bd2a34c55188d9a464e19618e0eed0f00bf12f7c6ab0dfd36327efe"),
    (2, 16, 2, 39, 15, 484249, 484250, 77, "b982335ba4348af25f6e051856d274053bf9545d4681590dd4e6fd6c15ad5183"),
    (10, 16, 5, 57, 17, 1443526462, 1443526463, 86, "6637dead2acd8d721a9cda8075cd4c2e2e59fe11e6f0eca528f205ff6995c13e"),
    (-10, 64, 5, 57, 25, 837480885292947, 837480885292948, 97, "eca2d8e52bdb4ee4870a8309736ef51ad4cc946c2583ca62c50a0fbedf5d834f"),
    (F(1, 3), 32, 0, 33, 16, 5994109723, 5994109724, 87, "f8d35e5c7b7b451e2208d9404a1b806a3cfbdb29b22070e8cb8271f9d425f966"),
    (F(-7, 3), 32, 3, 42, 17, 416491430, 416491431, 86, "9efa85fbb64e294905bad4beb40dcc5df5f6a432e97032f29bc30fe2749335f8"),
    (100, 8, 8, 193, 39, None, None, 159, "4a21357065d26c06131c121ec4d24e1b094a93114e2307c3e17f52baa5f93723"),
    (-100, 160, 8, 193, 60, 54368, 54369, 80, "9b23a3bdd68327e38dcc2e4a9eb46550937a9c34b2a87b08532b693043c606ba"),
    (F(1, I128), 64, 0, 33, 1, 18446744073709551616, 18446744073709551617, 144, "8a7b7ee29f2c0aae492a9be50ce088df180c26ca73f91a4e752f795987030d8a"),
    (F(-1, I128), 64, 0, 33, 1, 18446744073709551615, 18446744073709551616, 145, "ecd592eecea1108a32d677c707acb7ed5b9355560ecbfdfbb0b0fe52d097afef"),
    (F(1, 1099511627777), 40, 0, 33, 2, 1099511627776, 1099511627778, 104, "1d64af36488139037ffcf5fefb6388cab6342f498697a457ff3bccb7eae05265"),
    (F(-1, 1099511627777), 40, 0, 33, 2, 1099511627774, 1099511627776, 105, "5877905684d12c370120252aefbef98f34eab7817d8a284ce7cf0597cef1c2e4"),
    (4096, 0, 13, 5969, 668, None, None, 3629, "c45a9a7977d6dcd950bec668ba76d65b3d73f0aa0adb7aacff3cf695b30d1c96"),
    (-4096, 64, 13, 5969, 674, 0, 1, 75, "ce65fad534f38171e66b3376bb3f6c526cfc1353c45122629a014337b6e74c18"),
    (4096, 64, 13, 5969, 674, None, None, 3670, "1ba1c8f8614c7391543114f5ff5b988a15f36586a02af97ba2434ff1035f5e22"),
    (F(I128, 41538374868278621028243970633760768), 64, 13, 5969, 674, None, None, 3741, "00b97e13dbb871d709b9e559473688ce14522df599530f94a5a3124e45214f9f"),
    (F(-I128, 41538374868278621028243970633760768), 64, 13, 5969, 674, 0, 1, 146, "5ca178046b19f9bd2d8d3611daccdb48d37fe28fd47b188a9ae02622b58db7d3"),
    (4096, 65536, 13, 5969, 5916, None, None, 43092, "902699a26fe2005497c17737f17d9b7a46cd459b1fb840e09858ffacfce4494a"),
    (-4096, 65536, 13, 5969, 5916, None, None, 35977, "bdec1aa37c8fc7617c67c2b11650ddca21ac7e580d0e9bf26b0e5fadc4f503c2"),
    (F(1, 3), 65536, 0, 33, 5246, None, None, 39530, "a7dd20e9321849000ebaa27476189ab149e3bf27bed9053bb7e332e11bb71813"),
    (F(-1, 3), 65536, 0, 33, 5246, None, None, 39531, "38a1d2a7e69783b4868bd0e99cfb8de0f56d5a4b73b637f99ed7992c77e63933"),
]
DECISIONS = [
    ("D1", 1, 3, 11, "below", 1, 137, "ee2db78df776307718053a22e4bdde355ae8e1760f465bf81f6a76a2f67675a9"),
    ("D2", 1, F(679570457, 250000000), 11, "at_least", 1, 158, "f51ba6bf648cdbfbccac6d3391e0328f107fa6c5393a97c59a518c67f57b9d82"),
    ("D3", 1, F(2718281829, 1000000000), 11, "below", 1, 157, "01042d2486e1483a7e640615830f487f989ad79cacac8451417d1dff51ea96a7"),
    ("D4", 0, 1, 0, "at_least", 0, 53, "5eb560ed86ea1eea77464bea36298a97c23fc399f0eea154e383cafcbfa7fc9c"),
    ("D5", 0, F(3, 2), 0, "below", 0, 52, "877367eaecf7fb0ec94355a1420a21e87d1ff23e22d8c1bb9f1275f3ece1aec5"),
    ("D6", 5, 0, 0, "at_least", 0, 53, "f9bf9e71e8f6caf84e84ab85fa041c78dbc2259c965ec2a97edc41c72059bef1"),
    ("D7", 5, -7, 0, "at_least", 0, 54, "3209a44984450461436bd727a78e1f937f62f88b2202ca1dfd46767e3e4f362c"),
    ("D8", F(1, 85070591730234615865843651857942052864), F(85070591730234615865843651857942052865, 85070591730234615865843651857942052864), 11, "at_least", 2, 293, "840ab836cdd7f6c3f7d3246811b095b25acf0c25d90051de09bcd1df1f0abd60"),
    ("D9", F(1, 4611686018427387904), F(42535295865117307942145197965825802241, 42535295865117307932921825928971026432), 11, "at_least", 2, 274, "7c8aa32e53c71f0bd51cdd656a0061c7bad9e81962603ed6d3d390d5009148dc"),
    ("D10", -100, F(1, I128), 11, "below", 2, 144, "84944fbd284ae7b43992f1bb1206c79f53a2160a4b994baad50f94f5790b6419"),
    ("D11", 88, I128, 11, "below", 1, 253, "b19725f6329f362719c227eaa8b45d0c57f5944c0292cad258b0e0ecfde1bdd4"),
    ("D12", 89, I128, 11, "at_least", 1, 256, "02dcb5f5314e3345b294c1b647bea368239f6c29327c267a63683f360c37a99c"),
    ("D13", -1, F(36787944117, 100000000000), 11, "at_least", 1, 162, "f3066c79312d635f07367c9d0559ab5889ca22e7c3e2afdcf944bd1e5173b9a8"),
    ("D14", -1, F(18393972059, 50000000000), 11, "below", 1, 158, "09d6d0358b0dbf4317fa7c54e29486361a61fe1c63d975dc10598dc38828d913"),
    ("D15", 4096, I128, 11, "at_least", 1, 3743, "6ff1708d270e6294358808cee051acef98cd2f2db36c6eb6cc7b55e2ba0ba86c"),
    ("D16", -4096, F(1, I128), 11, "below", 2, 148, "d02266ab9ae47a046a548bc35d8ea0c2a548442c9c100a444cebb745ed136ecc"),
    ("D17", F(1, 50331648), F(154019550987823383580677224005633, 154019547927729872281849439453184), 11, "at_least", 3, 332, "9fd3e189200da1a378354ed693e2feaadbda65846d2ad5476e3916786a33a7be"),
    ("U1", 1, 3, 0, "undecided", 0, 54, "fd532a3fca449e64bf11e9d1a6cf8bd7a4a04bf06ddc1914c0193dae25f85812"),
    ("U2", F(1, 85070591730234615865843651857942052864), F(85070591730234615865843651857942052865, 85070591730234615865843651857942052864), 1, "undecided", 1, 255, "ec3d9ee6629ffd9d59e3a4420a0782dc9b39c02fd1dd7da20bcc9ffd108fb24c"),
    ("U3", F(1, 50331648), F(154019550987823383580677224005633, 154019547927729872281849439453184), 1, "undecided", 1, 215, "f8097118bc945d6d56bb1b994a7355742e02e6dadf50c927243b65f9498f2d5f"),
    ("U4", F(1, 50331648), F(154019550987823383580677224005633, 154019547927729872281849439453184), 2, "undecided", 2, 254, "41205752857452b60d869b15b4a18ae08eda7ad9a0633654e079240c13dd6acc"),
]


class Worked(unittest.TestCase):
    def test_the_worked_enclosures_hold_to_the_byte(self):
        for x, p, k, g, d, lo, hi, size, digest in FIXED:
            with self.subTest(x=x, places=p):
                e = exp_fixed(x, p)
                self.assertEqual((e.x, e.places, e.halvings, e.guard, e.terms), (x, p, k, g, d))
                if lo is not None:
                    self.assertEqual((e.lo, e.hi), (lo, hi))
                self.assertTrue(0 <= e.lo <= e.hi <= e.lo + 2)
                self.assertEqual((len(e.bytes()), e.digest()), (size, digest))
                self.assertEqual(e.bytes(), e.text().encode())
                self.assertEqual(hashlib.sha256(e.bytes()).hexdigest(), digest)
                self.assertEqual(verify_exp_fixed(x, e), [])
                self.assertEqual(ExpFixed(x, p, e.lo, e.hi, k, g, d), e)

    def test_the_texts_of_an_enclosure_and_a_decision(self):
        e = exp_fixed(1, 8)
        self.assertEqual(e.text(), "num-exp-fixed\nx 1\nplaces 8\nlo 695\nhi 696\nhalvings 1\nguard 36\nterms 13\n")
        self.assertEqual(repr(e), "ExpFixed(x=1, places=8, halvings=1, guard=36, terms=13)")
        d = exp_below(0, F(3, 2), 0)
        self.assertEqual(d.text(), "num-exp-below\nx 0\nq 3/2\nverdict below\nevaluations 0\n")
        self.assertEqual(repr(d), 'ExpBelow(x=0, q=3/2, verdict="below", evaluations=0)')
        self.assertIsNone(d.enclosure)
        self.assertEqual(exp_fixed(Rational(-1, 2), 16), exp_fixed(F(-1, 2), 16))

    def test_the_worked_decisions_hold_to_the_byte(self):
        for tag, x, q, budget, verdict, evaluations, size, digest in DECISIONS:
            with self.subTest(tag):
                d = exp_below(x, q, budget, "undecided" if tag[0] == "U" else "refuse")
                self.assertEqual((d.x, d.q, d.verdict, d.evaluations), (x, q, verdict, evaluations))
                self.assertEqual((len(d.bytes()), d.digest()), (size, digest))
                self.assertEqual(hashlib.sha256(d.bytes()).hexdigest(), digest)
                self.assertEqual(verify_exp_below(x, q, d), [])
                e = d.enclosure
                self.assertEqual(e is None, evaluations == 0)
                if e is not None:
                    self.assertEqual(e.places, 64 << (evaluations - 1))
                    self.assertEqual(verify_exp_fixed(x, e), [])
                self.assertEqual(ExpBelow(x, q, verdict, evaluations, e), d)

    def test_a_spent_budget_is_refused_or_left_undecided(self):
        x, q = D17
        for b in range(3):
            with self.assertRaises(fastwsp.BudgetSpent) as caught:
                exp_below(x, q, b)
            self.assertEqual(caught.exception.budget, b)
            d = exp_below(x, q, b, end="undecided")
            self.assertEqual((d.verdict, d.evaluations), ("undecided", b))
            self.assertEqual(verify_exp_below(x, q, d), [])
        self.assertEqual(exp_below(x, q, 3, end="refuse"), exp_below(x, q, 3, end=None))


class Carriers(unittest.TestCase):
    def test_the_ends_cross_as_an_int_a_text_or_a_wide_integer(self):
        e = exp_fixed(1, 64)
        for lo, hi in [(e.lo, e.hi), (str(e.lo), str(e.hi)), (WideInteger(e.lo, 2), WideInteger(str(e.hi), 2))]:
            self.assertEqual(ExpFixed(1, 64, lo, hi, 1, 36, 24), e)
        # 65,536 places: ends of 71,446 bits, past the 4,300 digits Python's int and str convert.
        heavy = exp_fixed(4096, 65536)
        self.assertEqual(heavy.lo.bit_length(), 71446)
        self.assertEqual(ExpFixed(4096, 65536, heavy.lo, heavy.hi, 13, 5969, 5916), heavy)

    def test_an_end_that_is_not_a_whole_number_or_past_the_ceiling(self):
        for bad, variant in [(2.5, fastwsp.InexactRefused), ([], fastwsp.OutsideDomain), (None, fastwsp.OutsideDomain),
                             (b"1", fastwsp.OutsideDomain), ("x", fastwsp.GrammarError), ("2.5", fastwsp.GrammarError)]:
            with self.subTest(end=bad):
                with self.assertRaises(variant):
                    ExpFixed(1, 0, 2, bad, 1, 0, 2)
                with self.assertRaises(variant):
                    ExpFixed(1, 0, bad, 3, 1, 0, 2)
        with self.assertRaises(fastwsp.BudgetSpent) as caught:
            ExpFixed(1, 0, 2, 1 << (64 * 4096), 1, 0, 2)
        self.assertEqual(caught.exception.budget, 4096)
        self.assertEqual(ExpFixed(1, 0, 2, (1 << (64 * 4096)) - 1, 1, 0, 2).hi.bit_length(), 64 * 4096)

    def test_the_checker_answers_at_the_constructors_caps(self):
        e = exp_fixed(4096, 65536)
        for k, g, d, reasons in [(16, 32768, 98306, 0), (0, 0, 1, 1), (16, 32768, 1, 2)]:
            with self.subTest(halvings=k, guard=g, terms=d):
                claim = ExpFixed(4096, 65536, e.lo, e.hi, k, g, d)
                self.assertEqual(len(verify_exp_fixed(4096, claim)), reasons)


class Refusals(unittest.TestCase):
    def refused(self, variant, call, *args, **kwargs):
        with self.assertRaises(variant) as caught:
            call(*args, **kwargs)
        return caught.exception

    def test_each_count_by_its_reader(self):
        e = exp_fixed(1, 64)
        calls = [lambda n: exp_fixed(1, n), lambda n: exp_below(1, 3, n), lambda n: ExpFixed(1, n, 2, 3, 1, 0, 2),
                 lambda n: ExpFixed(1, 0, 2, 3, n, 0, 2), lambda n: ExpFixed(1, 0, 2, 3, 1, n, 2),
                 lambda n: ExpFixed(1, 0, 2, 3, 1, 0, n), lambda n: ExpBelow(1, 3, "below", n, e)]
        for n, variant in [(1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
                           (2 ** 32, fastwsp.Overflow), (2 ** 64, fastwsp.Overflow)]:
            for i, call in enumerate(calls):
                with self.subTest(count=n, call=i):
                    self.refused(variant, call, n)

    def test_an_exact_number_and_a_word_by_their_readers(self):
        e = exp_fixed(1, 64)
        for call in [lambda: exp_fixed(0.5, 8), lambda: exp_below(0.5, 3, 1), lambda: exp_below(1, 2.5, 1),
                     lambda: verify_exp_fixed(1.0, e), lambda: verify_exp_below(1, 3.0, exp_below(1, 3, 1)),
                     lambda: ExpFixed(1.0, 64, e.lo, e.hi, 1, 36, 24), lambda: ExpBelow(1, 0.5, "below", 1, e)]:
            self.refused(fastwsp.InexactRefused, call)
        for word in ["Below", "at-least", "above", ""]:
            err = self.refused(fastwsp.OutsideDomain, ExpBelow, 1, 3, word, 1, e)
            self.assertEqual(err.operation, "a verdict on an exponential")
        for word in ["Refuse", "undecide", ""]:
            err = self.refused(fastwsp.OutsideDomain, exp_below, 1, 3, 0, word)
            self.assertEqual(err.operation, "the end of a budget")
        self.refused(TypeError, ExpBelow, 1, 3, "below", 1, "an enclosure")

    def test_every_refusal_of_the_methods_by_its_operation(self):
        for p in [65537, 2 ** 32 - 1]:
            self.assertEqual(self.refused(fastwsp.OutsideDomain, exp_fixed, 1, p).operation,
                             "an exponential in fixed point")
        for x in [4097, -4097, F(8193, 2), I128, -I128 - 1]:
            self.assertEqual(self.refused(fastwsp.OutsideDomain, exp_fixed, x, 0).operation,
                             "an exponential in fixed point")
        for b, x in [(12, 1), (2 ** 32 - 1, 1), (0, 4097)]:
            err = self.refused(fastwsp.OutsideDomain, exp_below, x, 0, b, "undecided")
            self.assertEqual(err.operation, "a decision on an exponential")
        for x in [4096, -4096, F(-I128, I128)]:
            self.assertEqual(verify_exp_fixed(x, exp_fixed(x, 64)), [])
        self.assertEqual(exp_below(4096, -I128 - 1, 0).verdict, "at_least")

    def test_every_refusal_of_the_two_constructors(self):
        op = "an exponential in fixed point"
        for args in [(1, 65537, 0, 1, 0, 33, 1), (4097, 0, 0, 1, 0, 33, 1), (1, 0, -1, 1, 1, 36, 11),
                     (1, 0, 3, 2, 1, 36, 11), (1, 0, 2, 3, 17, 36, 11), (1, 0, 2, 3, 1, 32769, 11),
                     (0, 0, 1, 1, 0, 0, 1), (1, 0, 2, 3, 1, 0, 0), (1, 0, 2, 3, 1, 0, 3)]:
            with self.subTest(args=args):
                self.assertEqual(self.refused(fastwsp.OutsideDomain, ExpFixed, *args).operation, op)
        self.assertEqual(ExpFixed(1, 0, 2, 3, 1, 0, 2).terms, 2)
        at_64 = exp_fixed(1, 64)
        for x, n, e in [(1, 12, None), (4097, 0, None), (1, 1, None), (1, 0, at_64), (2, 1, at_64), (1, 2, at_64)]:
            with self.subTest(x=x, evaluations=n):
                err = self.refused(fastwsp.OutsideDomain, ExpBelow, x, 3, "below", n, e)
                self.assertEqual(err.operation, "a decision on an exponential")


class Forged(unittest.TestCase):
    def test_forged_ends_and_turned_verdicts_are_refused(self):
        x, p = F(-7, 3), 16
        e = exp_fixed(x, p)
        made = lambda lo, hi, places=p: ExpFixed(x, places, lo, hi, e.halvings, e.guard, e.terms)
        self.assertEqual(len(verify_exp_fixed(x, made(e.lo + 1, e.hi))), 1)
        self.assertEqual(len(verify_exp_fixed(x, made(e.lo, e.hi - 1))), 1)
        self.assertEqual(verify_exp_fixed(x, made(e.lo - 1, e.hi + 1)), [])
        self.assertNotEqual(verify_exp_fixed(x, made(e.lo, e.hi, p + 1)), [])
        self.assertEqual(len(verify_exp_fixed(x + 1, e)), 1)
        d = exp_below(1, 3, 11)
        for verdict in ("at_least", "undecided"):
            self.assertEqual(len(verify_exp_below(1, 3, ExpBelow(1, 3, verdict, 1, d.enclosure))), 1)
        self.assertEqual(len(verify_exp_below(2, 3, d)), 1)
        self.assertEqual(len(verify_exp_below(1, 4, d)), 1)


if __name__ == "__main__":
    unittest.main()
