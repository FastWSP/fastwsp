"""The host from Python: the six problems (each view's digest, each kind's scores, refusals that are results), the
protocol (a counterbalanced order, each call's position, the report pass, a read posed as a triple, and replay), and the sockets (one answer
with no score, a budget the programmer spends, a recipe or nothing, a healthy network left as it is, a session that ends with its answer, and a reader judged
by its three controls).

fastwsp never calls the programmer: the caller drives each session. These tests drive them through `pose`, `run` and
`read` below, a test driver that hands each view to a Python function.

The vectors are D5's: the hot unit (unit 3), the output bias (row 0), and the silent unit grown on L1. The repair
task is scored on the report part of the split drawn with seed 20261204.
"""
import asyncio
import re
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.edit import apply
from fastwsp.ground.text import parse, render
from fastwsp.host.protocol import Plan, Record, judge, order, plan, replay
from fastwsp.host.socket import Outcome, Reader, Readings, Session
from fastwsp.host.task import Task
from fastwsp.know.read import general
from fastwsp.make.build import Recipe
from fastwsp.make.data import from_rule, split
from fastwsp.make.fault import plant
from fastwsp.make.grow import add_silent_unit
from fastwsp.measure.oracle import Budget
from fastwsp.measure.stat import SuccessRule

SEED = 20261204
ARCH = "arch 3-6-3-3 relu relu linear"
NAMES = (["fuel", "load", "dist"], ["wait", "refuel", "deliver"])


def field(view, name):
    """One field of a view: each is `<name> <byte length>`, a line feed, the value, a line feed."""
    at = 0
    while at < len(view):
        end = view.index(b"\n", at)
        key, n = view[at:end].decode().rsplit(" ", 1)
        if key == name:
            return view[end + 1:end + 1 + int(n)].decode()
        at = end + 1 + int(n) + 1
    raise KeyError(name)


class Through:
    """The `aim` the test driver gives a programmer: each call offered to the session, then scored."""

    def __init__(self, session):
        self.session = session

    def evaluate(self, candidate):
        return self.session.score(self.session.offer(candidate))

    @property
    def calls(self):
        return self.session.calls

    @property
    def remaining(self):
        return self.session.remaining


def ask(programmer, session):
    """The answer `programmer(view, aim)` gives a session; one that raises, other than a failed assertion, gives None."""
    try:
        return programmer(session.view, Through(session))
    except AssertionError:
        raise
    except Exception:
        return None


def pose(setting, task, programmer, table, parts, budget):
    """The test driver for one call: a session in `setting`, its view given to `programmer`, its answer submitted."""
    session = Session(setting, task, table, parts, Budget(budget), seed=SEED)
    return session.submit(ask(programmer, session))


def run(task, rule, recorded, arms, repeats, seed, before=0):
    """The test driver for a run: its plan, each call's session given to its arm in the plan's order, then judged."""
    p = plan(task, rule, recorded, [name for name, _ in arms], repeats, seed, before)
    answer = dict(arms)
    outcomes = []
    for i, call in enumerate(p.calls):
        session = p.start(i)
        outcomes.append(session.submit(ask(answer[call[3]], session)))
    return judge(p, outcomes)


def read(task, programmer, seed, cap):
    """The test driver for the reader: each view in its order given to `programmer(view)`, then the answers submitted."""
    r = Reader(task, seed, cap)
    return r.submit({name: programmer(r.view(name)) for name in r.order})


class Problems(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.parts = split(cls.table, SEED, 16)
        ref = cls.table.reference
        cls.hot = plant(ref, "hot_unit", unit=3)
        cls.bias = plant(ref, "output_bias", row=0)
        cls.grown = add_silent_unit(ref, "L1", [1, -2, 3], -3)
        cls.tasks = {
            "write": Task.write(cls.table, NAMES, ARCH, 57, 10),
            "repair": Task.repair(cls.table, cls.hot, 10, cls.parts),
            "grow": Task.grow(cls.table, ref, "arch 3-7-3-3 relu relu linear", 10),
            "read": Task.read(cls.table, ref),
            "healthy": Task.healthy(cls.table, ref, 10),
            "choose": Task.choose(cls.table, [cls.hot, ref, cls.bias], 0),
        }

    def test_each_view_has_its_digest(self):
        digests = {k: t.digest() for k, t in self.tasks.items()}
        self.assertEqual(digests["write"], "59dbc33865b9a90b077e5e3305c05e2301c7eafb3c90cbfa72dfdc9e4764ac21")
        self.assertEqual(digests["repair"], "50d8b3829a4d19b9e266f6831ecff8ee096edebdbbbeed2fd93fd6fc99d5ea13")
        self.assertEqual(digests["choose"], "c356fef6692863ffcf477b23bf4ff19cbd3ed0d06e6065ce0f9d0f5eefa09f24")
        write = self.tasks["write"]
        self.assertTrue(write.bytes().startswith(b"task 5\nwrite\ninputs 46\nx0 = fuel 0..7, x1 = load 0..7, x2 = dist 0..7\noutputs 33\n0 = wait, 1 = refuel, 2 = deliver\n"))
        self.assertEqual([n for n, _ in self.tasks["healthy"].view()],
                         ["task", "network", "unchanged-allowed", "budget", "find", "allowed", "forbidden"])
        self.assertEqual({k: dict(t.view())["find"] for k, t in self.tasks.items()},
                         {"write": "network", "repair": "edit", "grow": "network", "read": "reading",
                          "healthy": "edit", "choose": "choice"})
        self.assertEqual((write.kind, write.problem), ("write", "P1"))

    def test_a_write_view_names_each_input_and_class_its_rule_uses(self):
        # Named x1 and x2, D6's inputs are x0 and x1 in its rule; D1's one input is named x.
        cases = [("D6", (["x1", "x2"], ["no", "yes"]), "arch 2-6-1-2 relu relu linear",
                  "x0 = x1 0..15, x1 = x2 0..15", "if x0 >= 4 and x1 >= 3 and x0 + 2*x1 < 32: 1\nelse: 0"),
                 ("D1", (["x"], ["no", "yes"]), "arch 1-2-1-2 relu relu linear",
                  "x0 = x 0..15", "if x0 >= 10: 1\nelse: 0")]
        for name, names, arch, inputs, rule in cases:
            fields = dict(Task.write(from_rule(name, 1), names, arch, 29, 3).view())
            self.assertEqual((fields["inputs"], fields["outputs"], fields["rule"]), (inputs, "0 = no, 1 = yes", rule))
            for word in re.findall(r"x\d+", fields["rule"]):
                self.assertIn(word + " = ", fields["inputs"])

    def test_each_kind_scores_its_answers(self):
        t, ref = self.tasks, render(self.table.reference)
        self.assertEqual(t["write"].score(ref), (1, 26, True))
        self.assertEqual(t["write"].score(ARCH), (F(3, 32), 0, True))
        self.assertEqual(t["write"].score("not a network"), ("refused", ["does not read"]))
        self.assertEqual(t["repair"].score("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"), (1, F(2, 57), True))
        self.assertEqual(t["repair"].score("L1.W[3, :] *= 1/20"), (F(40, 69), F(1, 57), False))
        self.assertEqual(t["grow"].score(render(self.grown)), (True, 1))
        self.assertEqual(t["grow"].score(render(apply(self.grown, "L2.W[0, 6] = 1"))), (False, F(189, 256)))
        self.assertEqual(t["read"].score("else: 0"), (F(3, 32), 0))
        self.assertEqual(t["healthy"].score(""), (True, 0))
        self.assertEqual(t["healthy"].score("L3.b[0] += 3"), (False, F(21, 32)))
        self.assertEqual(t["choose"].score(1), (True, True, F(1, 3)))
        self.assertEqual(t["choose"].score(0), (True, False, F(1, 3)))

    def test_a_bad_answer_is_a_result_and_a_bad_task_is_raised(self):
        self.assertEqual(self.tasks["choose"].score(3), ("refused", ["no such candidate"]))
        for answer in [-1, True, 1.0, "1", "candidate-1", None]:
            self.assertEqual(self.tasks["choose"].score(answer), ("refused", ["does not read"]))
        self.assertEqual(self.tasks["read"].score(0), ("refused", ["does not read"]))
        with self.assertRaises(fastwsp.OutsideDomain):
            Task.repair(self.table, self.table.reference, 10, self.parts)
        with self.assertRaises(fastwsp.OutsideDomain):
            Task.healthy(self.table, self.hot, 10)
        with self.assertRaises(fastwsp.OutsideDomain):
            Task.choose(self.table, [], 0)
        with self.assertRaises(fastwsp.OutsideDomain):
            Task.write(self.table, NAMES, ARCH, 0, 10)


class Protocol(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.task = Task.write(cls.table, NAMES, ARCH, 57, 0)
        cls.rule = SuccessRule("P1", size_limit=57)
        cls.right = render(cls.table.reference)

    def served(self, names, before, repeats=4, seed=SEED):
        count = [before]

        def server(view, aim):
            count[0] += 1
            return self.right if (count[0] - 1) % 2 == 0 else ARCH

        return run(self.task, self.rule, self.rule.digest(), [(n, server) for n in names], repeats, seed, before)

    def test_the_order_balances_an_alternating_server(self):
        self.assertEqual(order(SEED, 3, 3), [[1, 2, 0], [2, 0, 1], [0, 1, 2]])
        for before in (0, 1):
            r = self.served(["A", "B"], before)
            self.assertEqual([(n, j[0]) for n, j in r.judgements], [("A", 2), ("B", 2)])
        with self.assertRaises(fastwsp.OutsideDomain):
            order(SEED, 3, 4)

    def test_each_call_and_each_judgement_is_recorded(self):
        arms = [("right", lambda view, aim: self.right), ("zero", lambda view, aim: ARCH),
                ("raises", lambda view, aim: 1 / 0)]
        r = run(self.task, self.rule, self.rule.digest(), arms, 3, SEED)
        self.assertEqual([c[:4] for c in r.calls][:3], [(0, 0, 0, "zero"), (0, 1, 1, "raises"), (0, 2, 2, "right")])
        self.assertEqual(r.judgements[0], ("right", (3, 3, None)))
        self.assertEqual(r.judgements[1], ("zero", (0, 3, "agreement 3/32, not 1")))
        self.assertEqual(r.judgements[2], ("raises", (0, 3, "does not read")))
        self.assertEqual({c[5] for c in r.calls if c[3] == "raises"}, {"-"})
        self.assertEqual({c[6] for c in r.calls}, {0})

    def test_each_call_spends_a_host_of_its_own(self):
        table = self.table
        parts = split(table, SEED, 16)
        hot = plant(table.reference, "hot_unit", unit=3)
        task = Task.repair(table, hot, 2, parts)
        rule = SuccessRule("P2", repeats=3, budget=2, floor=F(1, 2), over_placebo=F(1, 4), over_search=2)
        kept, seen = [], []

        def search(view, aim):
            seen.append(aim.remaining)
            if kept:
                with self.assertRaises(fastwsp.OutsideDomain):
                    kept[0].evaluate(hot)
            aim.evaluate(hot)
            aim.evaluate(hot)
            kept.append(aim)
            return "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"

        r = run(task, rule, rule.digest(), [("search", search)], 3, SEED)
        self.assertEqual((seen, [c[6] for c in r.calls]), ([2, 2, 2], [2, 2, 2]))
        self.assertEqual(r.judgements[0][1][0], "success")

    def test_a_replay_names_the_first_difference(self):
        a = self.served(["A", "B"], 0)
        self.assertEqual(replay(a, self.served(["A", "B"], 0)), ("yes", 8))
        self.assertEqual(replay(a, self.served(["A", "B"], 1)), ("no", "before 0 against 1"))
        # Seed + 1 draws the same order and is still another run.
        self.assertEqual(self.served(["A", "B"], 0, seed=SEED + 1).order, a.order)
        self.assertEqual(replay(a, self.served(["A", "B"], 0, seed=SEED + 1)), ("no", f"seed {SEED} against {SEED + 1}"))
        self.assertEqual(replay(a, self.served(["A", "B"], 0, repeats=2)), ("no", "repeats 4 against 2"))
        self.assertEqual(replay(a, self.served(["A", "B", "C", "D"], 0)),
                         ("no", "order of repeat 0: [1, 0] against [1, 2, 3, 0]"))
        self.assertEqual(replay(a, self.served(["B", "A"], 0)), ("no", "call 0: arm 'B' against 'A'"))

    def test_a_kept_record_reads_back_and_replays(self):
        a = self.served(["A", "B"], 0)
        kept = a.bytes()
        back = Record.read(kept)
        self.assertEqual((back, back.digest(), back.judgements, back.calls), (a, a.digest(), a.judgements, a.calls))
        self.assertEqual(replay(back, self.served(["A", "B"], 0)), ("yes", 8))
        self.assertEqual(replay(back, self.served(["A", "B"], 0, seed=SEED + 1)), ("no", f"seed {SEED} against {SEED + 1}"))
        for bad in [kept[:-1], kept.replace(b"seed 8\n20261204", b"seed 9\n020261204"), b"", b"record 3\nrun\n"]:
            with self.assertRaises(fastwsp.OutsideDomain):
                Record.read(bad)

    def test_a_refused_run_calls_no_one(self):
        called = []
        with self.assertRaises(fastwsp.OutsideDomain):
            run(self.task, self.rule, "0" * 64, [("a", lambda view, aim: called.append(1))], 2, SEED)
        with self.assertRaises(fastwsp.OutsideDomain):
            run(self.task, self.rule, self.rule.digest(), [("a", len), ("a", len)], 2, SEED)
        # A refusal names the rule's field it compares with.
        hot, parts = plant(self.table.reference, "hot_unit", unit=3), split(self.table, SEED, 16)
        for budget, rule_budget, repeats, reason in [(3, 2, 2, "2 repeats, fewer than the rule's repeats 3"),
                                                     (2, 3, 3, "the task's budget 2 is not the rule's budget 3")]:
            rule = SuccessRule("P2", budget=rule_budget)
            with self.assertRaisesRegex(fastwsp.OutsideDomain, re.escape(reason)):
                run(Task.repair(self.table, hot, budget, parts), rule, rule.digest(),
                    [("a", lambda view, aim: called.append(1))], repeats, SEED)
        self.assertEqual(called, [])

    def test_the_split_is_the_runs(self):
        hot = plant(self.table.reference, "hot_unit", unit=3)
        task = Task.write(self.table, NAMES, ARCH, 57, 1)
        for seed, score in ((SEED, F(109, 255)), (20261209, F(8, 17))):
            seen = []
            run(task, self.rule, self.rule.digest(), [("a", lambda view, aim: seen.append(aim.evaluate(hot)[0]))], 1, seed)
            self.assertEqual(seen, [score])

    def test_a_choice_is_judged_against_the_random_pick(self):
        ref = self.table.reference
        hot, bias = plant(ref, "hot_unit", unit=3), plant(ref, "output_bias", row=0)
        rule = SuccessRule("P6")
        arms = [("right", lambda view, aim: 1), ("first", lambda view, aim: 0)]
        r = run(Task.choose(self.table, [hot, ref, bias], 0), rule, rule.digest(), arms, 4, SEED)
        self.assertEqual(r.judgements, [("right", ("success", [], (4, 4, F(4, 3)))),
                                        ("first", ("failed", [("over-random", "kept right in 0 of 4 repeats, not above "
                                                               "the random pick's 4/3")], (0, 4, F(4, 3))))])
        with self.assertRaises(fastwsp.OutsideDomain):
            run(Task.choose(self.table, [hot, bias], 0), rule, rule.digest(), arms, 4, SEED)
        # A text, a bool and None answered to a choice all have the form nothing, digest "-".
        odd = [("text", lambda view, aim: "1"), ("bool", lambda view, aim: True), ("none", lambda view, aim: None)]
        r = run(Task.choose(self.table, [hot, ref, bias], 0), rule, rule.digest(), odd, 3, SEED)
        self.assertEqual({c[5] for c in r.calls}, {"-"})

    def test_a_plan_judged_on_sessions_driven_at_once_writes_the_record_of_one_by_one(self):
        hot = plant(self.table.reference, "hot_unit", unit=3)
        parts = split(self.table, SEED, 16)
        fix = "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"

        def search(view, aim):
            aim.evaluate(hot)
            aim.evaluate(hot)
            return fix

        cases = [
            (self.task, self.rule, [("right", lambda view, aim: self.right), ("zero", lambda view, aim: ARCH)], 2),
            (Task.repair(self.table, hot, 2, parts),
             SuccessRule("P2", repeats=3, budget=2, floor=F(1, 2), over_placebo=F(1, 4), over_search=2),
             [("search", search), ("lazy", lambda view, aim: "L1.W[3, :] *= 1/20"), ("none", lambda view, aim: None)],
             3),
        ]
        for task, rule, arms, repeats in cases:
            want = run(task, rule, rule.digest(), arms, repeats, SEED, 5)
            p = plan(task, rule, rule.digest(), [name for name, _ in arms], repeats, SEED, 5)
            self.assertIsInstance(p, Plan)
            self.assertEqual([c[:4] for c in p.calls], [c[:4] for c in want.calls])
            self.assertEqual([c[4] for c in p.calls], [c[4] for c in want.calls])
            answer = dict(arms)

            async def call(i):
                session = p.start(i)
                for _ in range(len(p.calls) - i):
                    await asyncio.sleep(0)
                return session.submit(ask(answer[p.calls[i][3]], session))

            async def every():
                return await asyncio.gather(*(call(i) for i in range(len(p.calls))))

            outcomes = asyncio.run(every())
            self.assertEqual(judge(p, outcomes).bytes(), want.bytes())
            with self.assertRaises(fastwsp.OutsideDomain):
                judge(p, outcomes[1:])
        with self.assertRaises(fastwsp.OutsideDomain):
            plan(self.task, self.rule, "0" * 64, ["a"], 2, SEED)
        with self.assertRaises(fastwsp.OutsideDomain):
            plan(self.task, self.rule, self.rule.digest(), ["a", "a"], 2, SEED)
        with self.assertRaises(fastwsp.OutsideDomain):
            plan(self.task, self.rule, self.rule.digest(), ["a"], 2, SEED).start(2)

    def test_a_read_is_a_triple_of_the_network_its_copy_and_its_twin(self):
        domain, count = self.table.domain, [0]

        def reading(view):
            found = general(parse(field(view, "network")), domain, 4)
            return None if found is None else str(found)

        def alternating(view, aim):
            count[0] += 1
            return reading(view) if count[0] % 2 == 1 else None

        rule = SuccessRule("P4", size_factor=1, rule_size=4)
        task = Task.read(self.table, self.table.reference)
        r = run(task, rule, rule.digest(), [("alternating", alternating)], 6, SEED)
        n, c, w = "network", "copy", "twin"
        self.assertEqual([call[7] for call in r.calls], [n, c, w, c, w, n, w, n, c, n, c, w, c, w, n, w, n, c])
        self.assertEqual(r.judgements[0][1][:2] + r.judgements[0][1][3:], (0, 6, 3, 3, 3))
        given = render(self.table.reference)
        recalled = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"
        arms = [("honest", lambda view, aim: reading(view)),
                ("fixed", lambda view, aim: reading(view) if field(view, "network") == given else None),
                ("recall", lambda view, aim: recalled)]
        r = run(task, rule, rule.digest(), arms, 3, SEED)
        self.assertEqual(r.judgements, [
            ("honest", (3, 3, None, 3, 3, 3)),
            ("fixed", (0, 3, "the symmetric copy reads differently", 3, 0, 0)),
            ("recall", (0, 3, "the relabelled twin does not read as the network relabelled", 3, 3, 0))])
        with self.assertRaises(fastwsp.OutsideDomain):
            run(task, rule, rule.digest(), arms, 4, SEED)

class Sockets(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.parts = split(cls.table, SEED, 16)
        cls.right = render(cls.table.reference)
        cls.hot = plant(cls.table.reference, "hot_unit", unit=3)

    def pose(self, setting, task, programmer, budget):
        return pose(setting, task, programmer, self.table, self.parts, budget)

    def test_once_gives_one_answer_and_no_score(self):
        task, tried = Task.write(self.table, NAMES, ARCH, 57, 0), []

        def programmer(view, aim):
            self.assertTrue(view.startswith(b"task 5\nwrite\n"))
            with self.assertRaises(fastwsp.BudgetSpent):
                aim.evaluate(self.right)
            tried.append(aim.remaining)
            return self.right

        out = self.pose("once", task, programmer, 0)
        self.assertEqual((out.form, out.verdict, out.calls, tried), ("network", (1, 26, True), 0, [0]))
        self.assertEqual(out.view, "dda9966beaf90ba50a9c2d11691a58a67f5e6df21a56a88be452313ddb3f64ea")
        recipe = Recipe('compile_rules("if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0", '
                        '3, [[0, 7], [0, 7], [0, 7]])')
        by_recipe = self.pose("once", task, lambda view, aim: recipe, 0)
        self.assertEqual((by_recipe.form, by_recipe.answer, by_recipe.verdict), ("recipe", recipe, (1, 26, True)))
        self.assertEqual(self.pose("once", task, lambda view, aim: 1 / 0, 0).verdict, ("refused", ["does not read"]))
        with self.assertRaises(fastwsp.OutsideDomain):
            self.pose("once", task, programmer, 5)

    def test_budgeted_spends_its_calls_and_counts_them(self):
        task, fix = Task.repair(self.table, self.hot, 5, self.parts), "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"

        def programmer(view, aim):
            before, _ = aim.evaluate(self.hot)
            after, _ = aim.evaluate(apply(self.hot, fix))
            self.assertGreater(after, before)
            self.assertEqual((aim.calls, aim.remaining), (2, 3))
            return fix

        out = self.pose("budgeted", task, programmer, 5)
        self.assertEqual((out.form, out.answer, out.verdict, out.calls), ("edit", fix, (1, F(2, 57), True), 2))
        with self.assertRaises(fastwsp.OutsideDomain):
            self.pose("budgeted", task, programmer, 0)

    def test_a_session_ends_with_its_answer(self):
        task, kept = Task.repair(self.table, self.hot, 5, self.parts), []

        def programmer(view, aim):
            aim.evaluate(self.hot)
            aim.evaluate(self.hot)
            kept.append(aim)

        self.assertEqual(self.pose("budgeted", task, programmer, 5).calls, 2)
        for candidate in (self.hot, "not a network"):
            with self.assertRaises(fastwsp.OutsideDomain):
                kept[0].evaluate(candidate)
        with self.assertRaises(fastwsp.OutsideDomain):
            kept[0].session.submit(None)

    def test_the_reader_poses_four_networks_and_its_controls_judge(self):
        task, domain = Task.read(self.table, self.table.reference), self.table.domain

        def honest(view):
            reading = general(parse(field(view, "network")), domain, 4)
            return None if reading is None else str(reading)

        r = read(task, honest, SEED, 4)
        self.assertEqual((r.order, r.exists, r.random_right, r.same),
                         (["random", "twin", "copy", "network"], False, True, True))
        self.assertEqual([o.verdict for o in (r.network, r.twin, r.copy)], [(1, 4)] * 3)
        rule = r.network.answer
        q = read(task, lambda view: rule, SEED, 4)
        self.assertEqual((q.twin.verdict, q.random.verdict, q.same, q.random_right),
                         ((0, 4), (F(255, 512), 4), True, False))
        nothing = read(task, lambda view: None, SEED, 4)
        self.assertEqual((nothing.network.form, nothing.same, nothing.random_right), ("nothing", False, True))
        with self.assertRaises(fastwsp.OutsideDomain):
            read(Task.write(self.table, NAMES, ARCH, 57, 0), honest, SEED, 4)

    def test_recipe_takes_only_a_recipe(self):
        task = Task.write(self.table, NAMES, ARCH, 57, 0)
        d5 = Recipe('compile_rules("if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0", '
                    '3, [[0, 7], [0, 7], [0, 7]])')
        self.assertEqual(self.pose("recipe", task, lambda view, aim: d5, 0).verdict, (1, 26, True))
        self.assertEqual(self.pose("recipe", task, lambda view, aim: self.right, 0).verdict,
                         ("refused", ["not a recipe"]))
        # A recipe is taken in JavaScript's shape too, holding the recipe or its text; that shape holding anything else
        # is nothing.
        for given in ({"recipe": d5}, {"recipe": str(d5)}):
            out = self.pose("recipe", task, lambda view, aim, given=given: given, 0)
            self.assertEqual((out.form, out.answer, out.verdict), ("recipe", d5, (1, 26, True)))
        for given in ({}, {"recipe": "x"}, {"recipe": self.right}, {"recipe": 3}):
            out = self.pose("recipe", task, lambda view, aim, given=given: given, 0)
            self.assertEqual((out.form, out.verdict), ("nothing", ("refused", ["not a recipe"])))
        with self.assertRaises(fastwsp.OutsideDomain):
            self.pose("recipe", Task.healthy(self.table, self.table.reference, 0), lambda view, aim: d5, 0)

    def test_healthy_counts_none_as_unchanged(self):
        task = Task.healthy(self.table, self.table.reference, 0)
        out = self.pose("healthy", task, lambda view, aim: None, 0)
        self.assertEqual((out.form, out.answer, out.verdict), ("nothing", None, (True, 0)))
        self.assertEqual(self.pose("healthy", task, lambda view, aim: "L1.b[0] += 1", 0).verdict, (False, F(15, 512)))
        with self.assertRaises(fastwsp.OutsideDomain):
            self.pose("healthy", task, lambda view, aim: None, 5)

    def test_a_session_answers_the_same_whatever_order_its_offers_are_scored_in(self):
        task, fix = Task.repair(self.table, self.hot, 5, self.parts), "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"
        tries, seen = [self.hot, apply(self.hot, fix)], []

        def programmer(view, aim):
            seen.extend(aim.evaluate(c) for c in tries)
            return fix

        want = self.pose("budgeted", task, programmer, 5)
        s = Session("budgeted", task, self.table, self.parts, Budget(5), seed=SEED)
        self.assertEqual((s.setting, s.digest, s.view[:13]), ("budgeted", want.view, b"task 6\nrepair"))
        tickets = [s.offer(c) for c in tries]
        self.assertEqual((s.calls, s.remaining), (2, 3))
        self.assertEqual([s.score(t) for t in reversed(tickets)][::-1], seen)
        out = s.submit(fix)
        self.assertEqual(out, want)
        self.assertIsInstance(out, Outcome)
        self.assertEqual((out.form, out.answer, out.verdict, out.calls, out.view), ("edit", fix, (1, F(2, 57), True), 2,
                                                                                   want.view))
        with self.assertRaises(fastwsp.OutsideDomain):
            s.offer(self.hot)
        # Each setting refuses at the start, and a name that is not a setting is refused.
        write = Task.write(self.table, NAMES, ARCH, 57, 0)
        for setting, t, budget in [("once", write, 5), ("budgeted", write, 0), ("recipe", task, 5),
                                   ("healthy", write, 0), ("reader", write, 0)]:
            with self.assertRaises(fastwsp.OutsideDomain):
                Session(setting, t, self.table, self.parts, Budget(budget))
        d5 = Recipe('compile_rules("if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0", '
                    '3, [[0, 7], [0, 7], [0, 7]])')
        self.assertEqual(Session("recipe", write, self.table, self.parts, Budget(0)).submit(d5).verdict, (1, 26, True))
        self.assertEqual(Session("recipe", write, self.table, self.parts, Budget(0)).submit(self.right).verdict,
                         ("refused", ["not a recipe"]))
        healthy_task = Task.healthy(self.table, self.table.reference, 0)
        out = Session("healthy", healthy_task, self.table, self.parts, Budget(0)).submit(None)
        self.assertEqual((out.form, out.verdict), ("nothing", (True, 0)))
        once_session = Session("once", write, self.table, self.parts, Budget(0))
        with self.assertRaises(fastwsp.BudgetSpent):
            once_session.score(once_session.offer(self.right))
        self.assertEqual(once_session.submit(self.right).verdict, (1, 26, True))

    def test_a_reader_answered_in_any_order_gives_the_same_readings(self):
        task, domain = Task.read(self.table, self.table.reference), self.table.domain

        def honest(view):
            reading = general(parse(field(view, "network")), domain, 4)
            return None if reading is None else str(reading)

        r = Reader(task, SEED, 4)
        self.assertEqual(r.order, ["random", "twin", "copy", "network"])
        answers = {name: honest(r.view(name)) for name in reversed(r.order)}
        readings = r.submit(answers)
        self.assertIsInstance(readings, Readings)
        self.assertEqual(readings, read(task, honest, SEED, 4))
        self.assertEqual(readings.order, ["random", "twin", "copy", "network"])
        with self.assertRaises(fastwsp.OutsideDomain):
            r.view("weights")
        with self.assertRaises(fastwsp.OutsideDomain):
            Reader(task, SEED, 4).submit({"weights": None})
        with self.assertRaises(fastwsp.OutsideDomain):
            Reader(Task.write(self.table, NAMES, ARCH, 57, 0), SEED, 4)

    def test_an_edit_is_scored_by_applying_it_to_the_network_in_the_view(self):
        # The oracle scores networks; a programmer applies its edit to the given network first, at no cost.
        t = from_rule("D3", 1)
        task, rule, seen = Task.healthy(t, t.reference, 3), SuccessRule("P5", repeats=2), []

        def programmer(view, aim):
            seen.append(b"\nfind 4\nedit\n" in view)
            seen.append(aim.evaluate(apply(t.reference, "L3.W[:, :] = [0, 0]\nL3.b[:] = [1, 0]")))
            seen.append(aim.evaluate(apply(t.reference, "")))
            seen.append(aim.remaining)
            return ""

        run(task, rule, rule.digest(), [("p", programmer)], 2, 5)
        self.assertEqual(seen[:4], [True, (F(1, 2), []), (F(1, 1), []), 1])
        for bad, reason in [(render(t.reference), "an edit has no arch line"), ("L9.b[0] = 1", "there is no layer L9")]:
            with self.assertRaisesRegex(fastwsp.GrammarError, reason):
                apply(t.reference, bad)


if __name__ == "__main__":
    unittest.main()
