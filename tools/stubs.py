"""tools/stubs.py: the typing stubs of the Python package, written from the binding.

Every public module of lib/python/fastwsp re-exports names of the binary module fastwsp._fastwsp, so each gets a stub
beside it, fastwsp/<stratum>/<module>.pyi, and the package carries the py.typed marker. A stub holds what the module
exports: its names, parameters and defaults as the installed module gives them, and their types as the Rust signatures
in lib/python/src/ declare them (every *.rs file there: lib.rs, then a module's own file). A value the binding builds by hand, as a Fraction or a tuple, is of type
PyAny in Rust; its Python type is stated below, in BUILT, and nowhere else.

    python tools/stubs.py           write every stub and the marker
    python tools/stubs.py --check   confirm every stub is what would be written, and that BUILT states the type of
                                    each value of type PyAny and of nothing else

Run it with the Python that has fastwsp installed (tools/gate.sh builds it into the local virtualenv).
"""
import importlib
import inspect
import pkgutil
import re
import sys
from pathlib import Path

import fastwsp
from fastwsp import _fastwsp

ROOT = Path(__file__).resolve().parent.parent
PACKAGE = ROOT / "lib" / "python" / "fastwsp"
BINDING = ROOT / "lib" / "python" / "src"
ERRORS = ROOT / "lib" / "rust" / "src" / "error.rs"
CORE = ROOT / "lib" / "rust" / "src"
STRATA = ["ground", "law", "make", "know", "search", "measure", "host"]

# ---------------------------------------------------------------------------------------------------------------
# The types Rust cannot state. A key is a Rust type alias of the binding, or a Python name: a parameter as name(parameter)
# and a return as "name ->". A value is the Python type the binding builds there, with a class of the binding written
# as its Rust struct in braces; for a return whose type an argument decides, it is the overloads, each a type for some
# of the parameters and the return it gives. Where only the data decides a type, as a label's or a verdict's, it is
# Any, as typeshed writes it, so a caller need not test what the data already says.
# ---------------------------------------------------------------------------------------------------------------
EXACT = "{PyRational} | int | Fraction"
POINT = "list[int | Any]"  # a point of a domain, as the domain gave it: a whole value an int, any other a Fraction
POINTS = f"list[tuple[{POINT}, Any]]"  # labelled points: an int label on a table of classes, a Fraction on one of values
SCORED = "tuple[Fraction | None, list[str]]"  # a call's answer: (score, failed gates)
UNREAD = f"Sequence[tuple[Sequence[{EXACT}], object]]"  # labelled points whose labels are not read
BITS = "Sequence[bool | int]"
PAIRS = "list[tuple[Fraction, Fraction]]"
VERDICT = "tuple[Any, ...]"  # a verdict: its figures in the order of the task's kind, or ("refused", [reasons])
JUDGED = "tuple[str, list[tuple[str, str]], tuple[Fraction, ...] | None]"
FRACTION = "Fraction"
LP = ('tuple[Literal["optimal"], Fraction, list[Fraction], list[Fraction]]'
      ' | tuple[Literal["unbounded"], list[Fraction], list[Fraction]]'
      ' | tuple[Literal["infeasible"], list[Fraction]]')  # an answer of a linear program, with its certificate
FEASIBLE = ('tuple[Literal["point"], list[Fraction], Fraction]'
            ' | tuple[Literal["none"], list[Fraction]]')  # an answer for rows with strict ones: a point, or multipliers
CHEAPEST = ('tuple[Literal["found"], {PyAssignAssignment}]'
            ' | tuple[Literal["short"], {PyAssignMatching}]')  # a cheapest assignment, or a largest pairing short of it
CLAUSES = ("tuple[int, list[tuple[list[Fraction], Fraction, bool]], int, list[list[int]],"
           " list[int]]")  # the normal form of claims: statements, base rows, definitions, clauses, tops
BUILT = {
    # the type aliases of the binding
    "Row": f"tuple[{POINT}, list[Fraction]]",
    "Place": f"tuple[{POINT}, list[Fraction], list[int]]",
    "Plain": "tuple[list[list[Fraction]], list[Fraction], str]",
    "PlainRule": "tuple[list[tuple[list[int | Any], str, int | Any]], int]",
    "Scores": "tuple[Fraction, Fraction]",
    "Repaired": ("tuple[{PyNetwork} | None, tuple[Literal[\"outputs\", \"inputs\"], list[int]]"
                 " | tuple[Literal[\"program\"], str] | None]"),
    "Judged": JUDGED,
    "FactOut": "tuple[int, int, str, int, bool, int, Fraction]",
    # fastwsp.ground
    "fastwsp.ground.align.error_rate ->": FRACTION,
    "fastwsp.ground.align.Overlap.resemblance ->": FRACTION,
    "fastwsp.ground.align.Overlap.first_contained ->": FRACTION,
    "fastwsp.ground.align.Overlap.second_contained ->": FRACTION,
    "fastwsp.ground.num.ExpFixed.__new__(lo)": "{PyWideInteger} | int | str",
    "fastwsp.ground.num.ExpFixed.__new__(hi)": "{PyWideInteger} | int | str",
    "fastwsp.ground.num.ExpFixed.x ->": FRACTION,
    "fastwsp.ground.num.ExpFixed.lo ->": "int",
    "fastwsp.ground.num.ExpFixed.hi ->": "int",
    "fastwsp.ground.num.ExpBelow.x ->": FRACTION,
    "fastwsp.ground.num.ExpBelow.q ->": FRACTION,
    "fastwsp.ground.num.Shown.value ->": FRACTION,
    "fastwsp.ground.num.Shown.lo ->": FRACTION,
    "fastwsp.ground.num.Shown.hi ->": FRACTION,
    "fastwsp.ground.seed.Rounded.x ->": FRACTION,
    "fastwsp.ground.seed.Rounded.grid ->": FRACTION,
    "fastwsp.ground.seed.Rounded.low ->": FRACTION,
    "fastwsp.ground.seed.Rounded.high ->": FRACTION,
    "fastwsp.ground.seed.Rounded.chance ->": FRACTION,
    "fastwsp.ground.seed.Rounded.result ->": FRACTION,
    "fastwsp.measure.ledger.Exposure.share ->": "Fraction | None",
    "fastwsp.measure.ledger.Claim.reasons ->": "tuple[str, ...]",
    "fastwsp.measure.ledger.Succession.ids ->": "tuple[str, ...]",
    "fastwsp.measure.ledger.Exposure.counts ->": "tuple[int, ...]",
    "fastwsp.ground.block.Block.from_i32(numerators)": "Buffer | Sequence[int]",
    "fastwsp.ground.block.Block.from_i64(numerators)": "Buffer | Sequence[int]",
    "fastwsp.ground.block.Block.value ->": FRACTION,
    "fastwsp.ground.block.Block.values ->": "list[Fraction]",
    "fastwsp.ground.block.Block.rows ->": "list[list[Fraction]]",
    "fastwsp.ground.block.Block.__array_interface__ ->": "dict[str, Any]",
    "fastwsp.ground.vec.Int8Vectors.from_f64(values)": "Buffer | Sequence[float]",
    "fastwsp.ground.vec.Int8Vectors.from_i64(values)": "Buffer | Sequence[int]",
    "fastwsp.ground.vec.Int8Vectors.similarity ->": FRACTION,
    "fastwsp.ground.vec.Int8Vectors.bound ->": FRACTION,
    "fastwsp.ground.vec.Int8Vectors.__array_interface__ ->": "dict[str, Any]",
    "fastwsp.ground.vec.Int16Vectors.from_f64(values)": "Buffer | Sequence[float]",
    "fastwsp.ground.vec.Int16Vectors.from_i64(values)": "Buffer | Sequence[int]",
    "fastwsp.ground.vec.Int16Vectors.similarity ->": FRACTION,
    "fastwsp.ground.vec.Int16Vectors.bound ->": FRACTION,
    "fastwsp.ground.vec.Int16Vectors.__array_interface__ ->": "dict[str, Any]",
    "fastwsp.ground.lp.maximize ->": LP,
    "fastwsp.ground.assign.Matching.pairs ->": "tuple[tuple[int, int], ...]",
    "fastwsp.ground.assign.Matching.cover_left ->": "tuple[int, ...]",
    "fastwsp.ground.assign.Matching.cover_right ->": "tuple[int, ...]",
    "fastwsp.ground.assign.Assignment.columns ->": "tuple[int, ...]",
    "fastwsp.ground.assign.Assignment.row_prices ->": "tuple[int, ...]",
    "fastwsp.ground.assign.Assignment.column_prices ->": "tuple[int, ...]",
    "fastwsp.ground.assign.Assignment.order ->": "tuple[int, ...] | None",
    "fastwsp.ground.assign.Assignment.second ->": "tuple[int, ...] | None",
    "fastwsp.ground.assign.cheapest ->": CHEAPEST,
    "fastwsp.ground.assign.cheapest_read ->": CHEAPEST,
    "fastwsp.ground.assign.verify_cheapest(answer)": "tuple[Any, ...]",
    "fastwsp.ground.assign.cheapest_bytes(answer)": "tuple[Any, ...]",
    "fastwsp.ground.assign.cheapest_digest(answer)": "tuple[Any, ...]",
    "fastwsp.ground.span.Run.labels ->": "tuple[int, ...]",
    "fastwsp.ground.pattern.Pattern.parts ->": "tuple[{PyPattern}, ...]",
    "fastwsp.ground.pattern.Pattern.ranges ->": "tuple[tuple[int, int], ...]",
    "fastwsp.ground.pattern.Automaton.cuts ->": "tuple[int, ...]",
    "fastwsp.ground.tally.Association.ratio ->": FRACTION,
    "fastwsp.ground.tally.Association.information ->": "tuple[Fraction, Fraction]",
    "fastwsp.ground.tally.Association.adjusted ->": "tuple[Fraction, Fraction]",
    "fastwsp.ground.graph.Rows.share ->": FRACTION,
    "fastwsp.ground.graph.Propagated.lower ->": FRACTION,
    "fastwsp.ground.graph.Propagated.upper ->": FRACTION,
    "fastwsp.ground.graph.Propagated.slack ->": FRACTION,
    "fastwsp.ground.lp.verify(solution)": "tuple[Any, ...]",
    "fastwsp.ground.lp.feasible ->": FEASIBLE,
    "fastwsp.ground.lp.feasible(strict)": "Sequence[bool]",
    "fastwsp.ground.lp.verify_feasible(strict)": "Sequence[bool]",
    "fastwsp.ground.lp.feasible_read ->": FEASIBLE,
    "fastwsp.ground.lp.verify_feasible(answer)": "tuple[Any, ...]",
    "fastwsp.ground.lp.feasible_bytes(answer)": "tuple[Any, ...]",
    "fastwsp.ground.lp.feasible_digest(answer)": "tuple[Any, ...]",
    "fastwsp.ground.logic.clauses ->": CLAUSES,
    "fastwsp.ground.logic.rows ->": "tuple[list[tuple[list[Fraction], Fraction]], list[bool]]",
    "fastwsp.ground.lex.tile(cutoff)": f'Literal["liberal", "conservative"] | {EXACT}',
    "fastwsp.ground.lex.Tiling.smoothed ->": f"list[{FRACTION}]",
    "fastwsp.ground.lex.Tiling.depths ->": f"list[{FRACTION}]",
    "fastwsp.ground.lex.PunktTypes.alternative ->": FRACTION,
    "fastwsp.ground.lex.PunktTypes.threshold ->": FRACTION,
    "fastwsp.ground.lex.PunktContext.thresholds ->": "tuple[Fraction, Fraction]",
    "fastwsp.ground.net.Network.weights ->": "list[Fraction]",
    "fastwsp.ground.net.Network.get ->": FRACTION,
    "fastwsp.ground.net.Scaled.scale ->": FRACTION,
    "fastwsp.ground.net.Scaled.input_scale ->": FRACTION,
    "fastwsp.ground.net.Scaled.forward ->": "list[Fraction]",
    "fastwsp.ground.net.forward ->": [
        ({"mode": 'Literal["exact"] | None = None'}, "list[Fraction]"),
        ({"mode": 'Literal["float"]'}, "list[float]"),
        ({"mode": 'Literal["interval"]'}, "list[{PyInterval}]"),
        ({"mode": "str | None = None"}, "list[Any]"),
    ],
    "fastwsp.ground.num.Rational.__round__ ->": [
        ({"ndigits": "None = None"}, "int"),
        ({"ndigits": "int"}, "{PyRational}"),
    ],
    "fastwsp.ground.num.Rational.__richcmp__(o)": EXACT,
    "fastwsp.ground.pick.Rule.above ->": "Fraction | None",
    "fastwsp.ground.pick.Rule.at_least ->": "Fraction | None",
    "fastwsp.ground.pick.Rule.margin ->": FRACTION,
    "fastwsp.ground.pick.Decision.best ->": "Fraction | None",
    "fastwsp.ground.pick.Decision.tied ->": "tuple[int, ...]",
    "fastwsp.ground.pick.Decision.gap ->": "Fraction | None",
    "fastwsp.ground.pick.Shares.sure ->": "tuple[int, ...]",
    "fastwsp.ground.pick.Shares.tied ->": "tuple[int, ...]",
    "fastwsp.ground.pick.Shares.only ->": "tuple[int, ...] | None",
    "fastwsp.ground.pick.Shares.answer ->": "tuple[int, ...]",
    "fastwsp.ground.wide.WideInteger.__new__(value)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.div_rem(divisor)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.gcd(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__int__ ->": "int",
    "fastwsp.ground.wide.WideInteger.__add__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__add__ ->": "{PyWideInteger}",
    "fastwsp.ground.wide.WideInteger.__radd__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__sub__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__sub__ ->": "{PyWideInteger}",
    "fastwsp.ground.wide.WideInteger.__rsub__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__mul__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__mul__ ->": "{PyWideInteger}",
    "fastwsp.ground.wide.WideInteger.__rmul__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__richcmp__(o)": "{PyWideInteger}",
    "fastwsp.ground.wide.WideRational.__new__(numerator)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideRational.__new__(denominator)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideRational.__add__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__radd__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__sub__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__rsub__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__mul__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__rmul__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__truediv__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__rtruediv__(o)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | str",
    "fastwsp.ground.wide.WideRational.__richcmp__(o)": "{PyWideRational}",
    "fastwsp.ground.wide.check_nearest(claimed)": "float",
    "fastwsp.ground.wide.check_nearest(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_nearest_exact(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_nearest_exact(claimed)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_f64(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_f64(claimed)": "float",
    "fastwsp.ground.wide.check_f64_exact(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_f64_exact(claimed)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_enclosure(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_enclosure(lo)": "float",
    "fastwsp.ground.wide.check_enclosure(hi)": "float",
    "fastwsp.ground.wide.WideRational.from_f64(x)": "float",
    "fastwsp.ground.wide.WideRational.from_rational(r)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.WideInteger.div_rem_rounded(divisor)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__floordiv__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__floordiv__ ->": "{PyWideInteger}",
    "fastwsp.ground.wide.WideInteger.__rfloordiv__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__rfloordiv__ ->": "{PyWideInteger}",
    "fastwsp.ground.wide.WideInteger.__mod__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__mod__ ->": "{PyWideInteger}",
    "fastwsp.ground.wide.WideInteger.__rmod__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__rmod__ ->": "{PyWideInteger}",
    "fastwsp.ground.wide.WideInteger.__divmod__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__divmod__ ->": "tuple[{PyWideInteger}, {PyWideInteger}]",
    "fastwsp.ground.wide.WideInteger.__rdivmod__(o)": "{PyWideInteger} | int | str",
    "fastwsp.ground.wide.WideInteger.__rdivmod__ ->": "tuple[{PyWideInteger}, {PyWideInteger}]",
    "fastwsp.ground.wide.WideRational.__floor__ ->": "int",
    "fastwsp.ground.wide.WideRational.__ceil__ ->": "int",
    "fastwsp.ground.wide.WideRational.__trunc__ ->": "int",
    "fastwsp.ground.wide.WideRational.__int__ ->": "int",
    "fastwsp.ground.wide.WideRational.__round__ ->": [
        ({"ndigits": "None = None"}, "int"),
        ({"ndigits": "int"}, "{PyWideRational}"),
    ],
    "fastwsp.ground.wide.check_whole(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_whole(claimed)": "{PyWideInteger} | int",
    "fastwsp.ground.wide.check_rounded(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_rounded(claimed)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.float_steps(from_)": "float",
    "fastwsp.ground.wide.float_steps(to)": "float",
    "fastwsp.ground.wide.check_float_steps(from_)": "float",
    "fastwsp.ground.wide.check_float_steps(to)": "float",
    "fastwsp.ground.wide.float_error(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.float_error(claimed)": "float",
    "fastwsp.ground.wide.check_float_error(value)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_float_error(claimed)": "float",
    "fastwsp.ground.wide.check_float_error(error)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction",
    "fastwsp.ground.wide.check_division_rounded(dividend)": "{PyWideInteger} | int",
    "fastwsp.ground.wide.check_division_rounded(divisor)": "{PyWideInteger} | int",
    "fastwsp.ground.wide.Matrix.__new__(entries)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.ground.wide.Elimination.__new__(lower)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.ground.wide.Elimination.__new__(upper)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.ground.wide.Elimination.__new__(reduced)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.ground.wide.Elimination.__new__(determinant)": "{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction | None",
    "fastwsp.ground.wide.Elimination.pivot_rows ->": "tuple[int, ...]",
    "fastwsp.ground.wide.Elimination.pivot_columns ->": "tuple[int, ...]",
    "fastwsp.ground.wide.Elimination.lower ->": "tuple[{PyWideRational}, ...]",
    "fastwsp.ground.wide.Elimination.upper ->": "tuple[{PyWideRational}, ...]",
    "fastwsp.ground.wide.Elimination.reduced ->": "tuple[{PyWideRational}, ...]",
    "fastwsp.ground.wide.Elimination.null_space ->": "tuple[tuple[{PyWideRational}, ...], ...]",
    "fastwsp.ground.wide.Solution.solved(x)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.ground.wide.Solution.refuted(y)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.ground.wide.Solution.point ->": "tuple[{PyWideRational}, ...] | None",
    "fastwsp.ground.wide.Solution.combination ->": "tuple[{PyWideRational}, ...] | None",
    "fastwsp.ground.wide.solve(b)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.ground.wide.verify_solution(b)": "Sequence[{PyWideRational} | {PyWideInteger} | {PyRational} | int | Fraction]",
    "fastwsp.measure.sample.Quantile.p ->": FRACTION,
    "fastwsp.measure.sample.Quantile.weight ->": FRACTION,
    "fastwsp.measure.sample.Quantile.lower ->": FRACTION,
    "fastwsp.measure.sample.Quantile.upper ->": FRACTION,
    "fastwsp.measure.sample.Quantile.value ->": FRACTION,
    "fastwsp.measure.sample.Proportion.alpha ->": FRACTION,
    "fastwsp.measure.sample.Proportion.lower ->": FRACTION,
    "fastwsp.measure.sample.Proportion.upper ->": FRACTION,
    # fastwsp.law
    "fastwsp.law.count.edit_share ->": FRACTION,
    "fastwsp.law.count.rounding_shift ->": FRACTION,
    "fastwsp.law.count.signature ->": "tuple[Fraction, int]",
    "fastwsp.law.table.AgreementFold.result ->": FRACTION,
    "fastwsp.law.table.SupportFold.add_all(points)": UNREAD,
    "fastwsp.law.table.SupportFold.result ->": f"tuple[list[tuple[{POINT}, list[Fraction], list[int]]], Fraction]",
    "fastwsp.law.table.agreement ->": FRACTION,
    "fastwsp.law.table.majority_floor ->": FRACTION,
    "fastwsp.law.table.support(parts)": f"Sequence[{UNREAD}]",
    "fastwsp.law.table.support ->": f"tuple[list[tuple[{POINT}, list[Fraction], list[int]]], Fraction]",
    # fastwsp.make
    "fastwsp.make.concept.Context.row ->": "tuple[int, ...] | None",
    "fastwsp.make.concept.Context.extent ->": "tuple[int, ...]",
    "fastwsp.make.concept.Context.intent ->": "tuple[int, ...]",
    "fastwsp.make.concept.Context.closure ->": "tuple[int, ...]",
    "fastwsp.make.concept.Listing.after ->": "tuple[int, ...] | None",
    "fastwsp.make.concept.Listing.intents ->": "tuple[tuple[int, ...], ...]",
    "fastwsp.make.concept.Listing.last ->": "tuple[int, ...] | None",
    "fastwsp.make.concept.Basis.rules ->": "tuple[tuple[tuple[int, ...], tuple[int, ...]], ...]",
    "fastwsp.make.concept.Basis.closure ->": "tuple[int, ...]",
    "fastwsp.make.concept.next_intent ->": "tuple[int, ...] | None",
    "fastwsp.make.data.BayesPrefix.odds ->": FRACTION,
    "fastwsp.make.data.Draws.smallest_share ->": FRACTION,
    "fastwsp.make.data.Lookup.ceiling ->": FRACTION,
    "fastwsp.make.data.Lookup.slack ->": FRACTION,
    "fastwsp.make.data.Lookup.conflicts ->": f"list[{POINT}]",
    "fastwsp.make.data.Observed.ceiling ->": FRACTION,
    "fastwsp.make.data.Observed.conflicts ->": f"list[{POINT}]",
    "fastwsp.make.data.Split.aim ->": POINTS,
    "fastwsp.make.data.Split.select ->": POINTS,
    "fastwsp.make.data.Split.report ->": POINTS,
    "fastwsp.make.data.SplitGiven.shared ->": f"list[{POINT}]",
    "fastwsp.make.data.Table.domain ->": f"list[{POINT}]",
    "fastwsp.make.data.Table.points ->": POINTS,
    "fastwsp.make.data.from_rule(rules)": f"str | Sequence[tuple[Sequence[tuple[Sequence[{EXACT}], str, {EXACT}]], int]]",
    # fastwsp.know
    "fastwsp.know.bound.complete ->": "dict[str, Any]",
    "fastwsp.know.bound.interval ->": [
        ({"layers": "Literal[False] = False"}, PAIRS),
        ({"layers": "Literal[True]"}, f"list[{PAIRS}]"),
        ({"layers": "bool = False"}, "list[Any]"),
    ],
    "fastwsp.know.bound.linear ->": [
        ({"layers": "Literal[False] = False"}, PAIRS),
        ({"layers": "Literal[True]"}, f"list[{PAIRS}]"),
        ({"layers": "bool = False"}, "list[Any]"),
    ],
    "fastwsp.know.bound.query ->": ("tuple[Literal[\"proven\"], Fraction]"
                                     " | tuple[Literal[\"counterexample\"], list[Fraction]]"),
    "fastwsp.know.bound.verify(certificate)": "dict[str, Any]",
    "fastwsp.know.infer.HornRules.__new__(rules)": "Iterable[tuple[Iterable[int], int]]",
    "fastwsp.know.read.grade ->": "tuple[Fraction, int]",
    # fastwsp.search
    "fastwsp.search.repair.invisible_candidates ->": ("list[tuple[{PyNetwork}, "
                                                       "tuple[Literal[\"outputs\", \"inputs\"], list[int]]]]"),
    # fastwsp.measure
    "fastwsp.measure.ledger.Session.evaluate ->": SCORED,
    "fastwsp.measure.ledger.Session.score ->": SCORED,
    "fastwsp.measure.ledger.Session.report ->": FRACTION,
    "fastwsp.measure.ledger.replay ->": "tuple[int, str] | tuple[Literal[\"end\"], None] | None",
    "fastwsp.measure.oracle.Aim.evaluate ->": SCORED,
    "fastwsp.measure.oracle.Host.report ->": FRACTION,
    "fastwsp.measure.oracle.Run.reported ->": FRACTION,
    "fastwsp.measure.oracle.Run.ceiling ->": FRACTION,
    "fastwsp.measure.oracle.rescore_exact ->": FRACTION,
    "fastwsp.measure.stat.Evidence.repair(arm)": f"Sequence[tuple[{BITS}, int]]",
    "fastwsp.measure.stat.Evidence.repair(search)": f"Sequence[tuple[{BITS}, int]]",
    "fastwsp.measure.stat.Evidence.repair(placebo)": f"Sequence[{BITS}]",
    "fastwsp.measure.stat.PValue.p ->": FRACTION,
    "fastwsp.measure.stat.Gains.seen ->": "Fraction | None",
    "fastwsp.measure.stat.Gains.true ->": FRACTION,
    "fastwsp.measure.stat.Gains.held_out ->": FRACTION,
    "fastwsp.measure.stat.Gains.in_place ->": FRACTION,
    "fastwsp.measure.stat.Gains.recovery ->": "Fraction | None",
    "fastwsp.measure.stat.Selective.coverage ->": FRACTION,
    "fastwsp.measure.stat.Selective.risk ->": "Fraction | None",
    "fastwsp.measure.stat.SelectiveLean.coverage ->": "Fraction | None",
    "fastwsp.measure.stat.SelectiveLean.risk ->": "Fraction | None",
    "fastwsp.measure.stat.SuccessRule.__new__(values)": EXACT,  # **values: each value
    "fastwsp.measure.stat.SuccessRule.values ->": "list[tuple[str, Fraction]]",
    "fastwsp.measure.stat.TwoWay.ss_rows ->": FRACTION,
    "fastwsp.measure.stat.TwoWay.ss_columns ->": FRACTION,
    "fastwsp.measure.stat.TwoWay.ss_remainder ->": FRACTION,
    "fastwsp.measure.stat.TwoWay.ss_total ->": FRACTION,
    "fastwsp.measure.stat.TwoWay.ms_rows ->": FRACTION,
    "fastwsp.measure.stat.TwoWay.ms_columns ->": FRACTION,
    "fastwsp.measure.stat.TwoWay.ms_remainder ->": FRACTION,
    "fastwsp.measure.stat.TwoWay.f_rows ->": "Fraction | None",
    "fastwsp.measure.stat.TwoWay.f_columns ->": "Fraction | None",
    "fastwsp.measure.stat.TwoWayFold.column_sums ->": "list[Fraction]",
    "fastwsp.measure.stat.InterCoder.observed ->": FRACTION,
    "fastwsp.measure.stat.InterCoder.cohen_expected ->": FRACTION,
    "fastwsp.measure.stat.InterCoder.cohen_kappa ->": FRACTION,
    "fastwsp.measure.stat.InterCoder.scott_expected ->": FRACTION,
    "fastwsp.measure.stat.InterCoder.scott_pi ->": FRACTION,
    "fastwsp.measure.stat.SegmentProbes.pk ->": FRACTION,
    "fastwsp.measure.stat.SegmentProbes.window_diff ->": FRACTION,
    "fastwsp.measure.stat.depth ->": FRACTION,
    "fastwsp.measure.stat.gains(runs)": "{PyRun} | Iterable[{PyRun}]",
    "fastwsp.measure.stat.McNemar.exact ->": "Fraction | None",
    "fastwsp.measure.stat.McNemar.mid_exact ->": "Fraction | None",
    "fastwsp.measure.stat.ManyCoders.counts ->": "tuple[int, ...]",
    "fastwsp.measure.stat.ManyCoders.observed ->": FRACTION,
    "fastwsp.measure.stat.ManyCoders.expected ->": FRACTION,
    "fastwsp.measure.stat.ManyCoders.pi ->": FRACTION,
    "fastwsp.measure.stat.ManyCodersFold.counts ->": "tuple[int, ...]",
    "fastwsp.measure.stat.BlockTest.blocks ->": "tuple[int, ...]",
    "fastwsp.measure.stat.BlockTest.observed ->": FRACTION,
    "fastwsp.measure.stat.BlockTest.p ->": FRACTION,
    "fastwsp.measure.stat.offer ->": FRACTION,
    "fastwsp.measure.stat.random_pick ->": FRACTION,
    "fastwsp.measure.stat.random_pick_cases ->": FRACTION,
    "fastwsp.measure.stat.se_paired_variance ->": FRACTION,
    "fastwsp.measure.stat.se_variance ->": FRACTION,
    "fastwsp.measure.stat.selection_gain ->": "tuple[Fraction, float]",
    "fastwsp.measure.stat.width ->": FRACTION,
    "fastwsp.measure.rank.AveragePrecision.exact ->": "Fraction | None",
    "fastwsp.measure.rank.Match.carried ->": "tuple[tuple[tuple[int, int], ...], ...]",
    "fastwsp.measure.rank.Match.scores ->": "tuple[int, ...]",
    "fastwsp.measure.rank.normalized_cumulated_gain ->": "list[Fraction]",
    "fastwsp.measure.rank.precision_at_k ->": FRACTION,
    "fastwsp.measure.score.ClassCounts.precision ->": "Fraction | None",
    "fastwsp.measure.score.ClassCounts.recall ->": "Fraction | None",
    "fastwsp.measure.score.ClassCounts.f1 ->": "Fraction | None",
    "fastwsp.measure.score.ClassMean.sum ->": FRACTION,
    "fastwsp.measure.score.ClassMean.over_defined ->": "Fraction | None",
    "fastwsp.measure.score.ClassMean.over_all ->": FRACTION,
    "fastwsp.measure.score.Confusion.pooled ->": "Fraction | None",
    "fastwsp.measure.score.PairsInOrder.share ->": "Fraction | None",
    # fastwsp.host
    "fastwsp.host.protocol.Record.judgements ->": "list[tuple[str, tuple[Any, ...]]]",  # a tally, members or a verdict
    "fastwsp.host.protocol.replay ->": "tuple[Literal[\"yes\"], int] | tuple[Literal[\"no\"], str]",
    "fastwsp.host.socket.Outcome.answer ->": "str | {PyRecipe} | int | None",
    "fastwsp.host.socket.Outcome.verdict ->": VERDICT,
    "fastwsp.host.socket.Reader.submit(answers)": "dict[str, object]",
    "fastwsp.host.socket.Session.score ->": SCORED,
    "fastwsp.host.socket.Session.submit(answer)": "object",
    "fastwsp.host.task.Task.score ->": VERDICT,
}

# The binding's own conversions, each read by a FromPyObject or written by an IntoPyObject in the binding.
CONVERSIONS = {
    "Count": "int",
    "Width": "int",
    "Signed": "int",
    "Widths": "Sequence[int] | {PyNetwork}",
    "Exact": EXACT,
    "Label": EXACT,
    "Stated": f"int | Sequence[{EXACT}]",
    "Candidate": "object",
    "Answer": "object",
    "EditArg": "str | {PyEdit}",
    "Paths": "tuple[str, ...]",
    "FactIn": f"tuple[int, int, str, int, bool, int, {EXACT}]",
    "PatternText": "bytes | bytearray | Sequence[int]",
    "FindingIn": (f"tuple[str, tuple[int, int, str, int, bool, int, {EXACT}],"
                  f" tuple[int, int, str, int, bool, int, {EXACT}]]"),
}
WHOLE = {"u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize"}


# ---------------------------------------------------------------------------------------------------------------
# Reading the binding: its classes, its functions and methods, and its type aliases.
# ---------------------------------------------------------------------------------------------------------------
def blank(src):
    """The source with every comment, string and character literal blanked to spaces, so brackets can be counted."""
    out = list(src)
    i, n = 0, len(src)

    def clear(a, b):
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            clear(i, j)
            i = j
        elif src.startswith("/*", i):
            j = src.find("*/", i) + 2
            clear(i, j)
            i = j
        elif c == "r" and re.match(r'r#*"', src[i:i + 8]) and not (src[i - 1].isalnum() or src[i - 1] == "_"):
            hashes = re.match(r'r(#*)"', src[i:]).group(1)
            end = '"' + hashes
            j = src.find(end, i + 2 + len(hashes)) + len(end)
            clear(i + 1, j)
            i = j
        elif c == '"':
            j = i + 1
            while src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            clear(i + 1, j)
            i = j + 1
        elif c == "'" and re.match(r"'(\\.[^']*|[^\\'])'", src[i:i + 12]):
            j = src.index("'", i + 2 if src[i + 1] == "\\" else i + 1)
            if src[i + 1] == "\\":
                j = src.index("'", i + 2)
            clear(i + 1, j)
            i = j + 1
        else:
            i += 1
    return "".join(out)


def closing(text, i):
    """The index just past the bracket that closes the one at i."""
    pairs = {"(": ")", "[": "]", "{": "}", "<": ">"}
    stack = []
    j = i
    while True:
        c = text[j]
        if c == "-" and text[j + 1] == ">":
            j += 2
            continue
        if c in pairs and (c != "<" or text[i] == "<"):
            stack.append(pairs[c])
        elif stack and c == stack[-1]:
            stack.pop()
            if not stack:
                return j + 1
        j += 1


def split_top(text):
    """The parts of text between its top-level commas."""
    parts, depth, cur, i = [], 0, "", 0
    while i < len(text):
        c = text[i]
        if text.startswith("->", i):
            cur += "->"
            i += 2
            continue
        if c in "<([":
            depth += 1
        elif c in ">)]":
            depth -= 1
        if c == "," and depth == 0:
            parts.append(cur.strip())
            cur = ""
        else:
            cur += c
        i += 1
    if cur.strip():
        parts.append(cur.strip())
    return parts


def attributes(src, start, end):
    """The attributes in src[start:end], each as its inner text: '#[pyo3(get)]' gives 'pyo3(get)'."""
    found, i = [], start
    while True:
        i = src.find("#[", i, end)
        if i < 0:
            return found
        j = closing(src, i + 1)
        found.append(re.sub(r"\s+", " ", src[i + 2:j - 1]).strip())
        i = j


class Fn:
    """A Rust function of the binding: its name, attributes, parameters as (name, type), return type, and the choices
    its body reads, each parameter as (the core type's path, whether None gives its default)."""

    def __init__(self, name, attrs, params, ret, choices=None):
        self.name, self.attrs, self.params, self.ret = name, attrs, params, ret
        self.choices = choices or {}

    def attr(self, head):
        return next((a for a in self.attrs if a == head or a.startswith(head + "(")), None)

    def python_name(self):
        for a in self.attrs:
            m = re.match(r'pyo3\(.*\bname = "(\w+)"', a)
            if m:
                return m.group(1)
        return self.name


def sources(src):
    """A binding's Rust source as one text: every *.rs file of its src/ folder, lib.rs first, then the others by name.
    A module's binding may live in a file of its own, <module>.rs, which lib.rs declares."""
    files = sorted(Path(src).glob("*.rs"), key=lambda p: (p.name != "lib.rs", p.name))
    return "\n".join(p.read_text(encoding="utf-8") for p in files)


class Binding:
    """lib/python/src/ as the stubs need it: every source file of the binding, read as one text. Rust keeps the private
    names of two files apart and one text cannot, so a type alias, a class or a flat function written twice is refused."""

    def __init__(self, path):
        src = sources(path)
        text = blank(src)
        self.aliases = {}
        for m in re.finditer(r"^type (\w+)(<[^=]*>)? = ", text, re.M):
            end = text.index(";", m.end())
            if m.group(1) in self.aliases:
                raise ValueError(f"the binding writes the type alias {m.group(1)} twice: its files are read as one text")
            self.aliases[m.group(1)] = re.sub(r"\s+", " ", src[m.end():end]).strip()
        self.classes = {}  # Rust struct: dict(module=, name=, flags=set, fields=[(name, type)])
        for m in re.finditer(r"#\[pyclass\(", text):
            j = closing(text, m.start() + 1)
            head = re.sub(r"\s+", " ", src[m.start() + 10:j - 2])
            s = re.compile(r"\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\(crate\))? )?struct (\w+)").match(text, j)
            flags = {f.strip() for f in head.split(",") if "=" not in f}
            info = dict(re.findall(r'(\w+) = "([^"]*)"', head))
            fields = []
            body_at = s.end()
            if text[body_at:].lstrip().startswith("{"):
                b = text.index("{", body_at)
                body = src[b + 1:closing(text, b) - 1]
                for part in split_top(re.sub(r"///[^\n]*", "", body)):
                    gets = "pyo3(get)" in part or "get_all" in flags
                    part = re.sub(r"#\[[^\]]*\]", "", part).strip()
                    if part and gets:
                        name, ty = part.split(":", 1)
                        fields.append((name.strip(), re.sub(r"\s+", " ", ty).strip()))
            if s.group(1) in self.classes:
                raise ValueError(f"the binding writes the class {s.group(1)} twice: its files are read as one text")
            self.classes[s.group(1)] = {"module": info["module"], "name": info["name"], "flags": flags,
                                        "fields": fields}
        self.functions = {}  # Python flat name: Fn
        self.methods = {}  # Rust struct: {Python member name: Fn}
        impls = []
        for m in re.finditer(r"#\[pymethods\]\s*impl (\w+) \{", text):
            b = m.end() - 1
            impls.append((b, closing(text, b), m.group(1)))
        for m in re.finditer(r"\bfn (r#)?(\w+)", text):
            owner = next((cls for (a, z, cls) in impls if a < m.start() < z), None)
            prev = max(text.rfind(";", 0, m.start()), text.rfind("}", 0, m.start()), text.rfind("{", 0, m.start()))
            attrs = attributes(src, prev + 1, m.start())
            if owner is None and "pyfunction" not in attrs:
                continue
            k = m.end()
            if text[k] == "<":
                k = closing(text, k)
            p_end = closing(text, k)
            params = []
            for part in split_top(src[k + 1:p_end - 1]):
                part = re.sub(r"\s+", " ", part)
                if part.lstrip("&").startswith(("self", "mut self")):
                    continue
                name, ty = part.split(":", 1)
                params.append((name.strip().removeprefix("r#"), ty.strip()))
            body = text.index("{", p_end)
            ret = re.sub(r"\s+", " ", src[p_end:body]).strip()
            ret = re.sub(r"\bwhere\b.*", "", ret).strip().removeprefix("->").strip() or "()"
            # A choice is read by choice::<T>(p), None its default, or by chosen::<T>(p), which must be given.
            choices = {p: (ty, how == "choice") for how, ty, p in
                       re.findall(r"\b(choice|chosen)::<([\w:]+)>\((\w+)\)", text[body:closing(text, body)])}
            fn = Fn(m.group(2), attrs, params, ret, choices)
            if owner is None:
                if fn.python_name() in self.functions:
                    raise ValueError(
                        f"the binding writes the function {fn.python_name()} twice: its files are read as one text")
                self.functions[fn.python_name()] = fn
            else:
                self.methods.setdefault(owner, {})[fn.python_name()] = fn

    def struct_of(self, cls):
        """The Rust struct of a Python class of the binding."""
        for struct, c in self.classes.items():
            if (c["module"], c["name"]) == (cls.__module__, cls.__name__):
                return struct
        raise KeyError(f"{cls.__module__}.{cls.__name__} is no #[pyclass] of the binding")

    def errors(self, path):
        """Each variant of fastwsp::Error with its fields as (name, Rust type): its exception's attributes."""
        src = path.read_text()
        text = blank(src)
        at = text.index("pub enum Error {") + len("pub enum Error ")
        body = text[at + 1:closing(text, at) - 1]
        variants = {}
        for m in re.finditer(r"^    (\w+)( \{)?", body, re.M):
            fields = []
            if m.group(2):
                b = m.end() - 1
                for part in split_top(body[b + 1:closing(body, b) - 1]):
                    name, ty = part.split(":", 1)
                    fields.append((name.strip(), re.sub(r"\s+", " ", ty).strip()))
            variants[m.group(1)] = fields
        return variants


def choice_words(path, core=CORE):
    """The words of a choice of the core, as its impl Choice lists them: path is the binding's "module::Type", read from
    the core's file <module>.rs, whose WORDS must be written in one form, const WORDS: &'static [&'static str] = &[...];
    any other is refused."""
    module, ty = path.split("::")[-2:]
    files = sorted(Path(core).rglob(f"{module}.rs"))
    if len(files) != 1:
        raise ValueError(f"{path}: the core has {len(files)} files {module}.rs")
    src = files[0].read_text(encoding="utf-8").replace("\r\n", "\n")
    m = re.search(rf"^impl crate::Choice for {ty} \{{\n", src, re.M)
    if m is None:
        raise ValueError(f"{path}: no impl crate::Choice for {ty} in {files[0].name}")
    block = src[m.end():src.index("\n}\n", m.end())]
    w = re.search(r"const WORDS: &'static \[&'static str\] = &\[([^\]]*)\];", block)
    if w is None:
        raise ValueError(f"{path}: its WORDS are not written as const WORDS: &'static [&'static str] = &[...];")
    return re.findall(r'"([^"\\]*)"', w.group(1))


# ---------------------------------------------------------------------------------------------------------------
# Rust types as Python types.
# ---------------------------------------------------------------------------------------------------------------
class Built(Exception):
    """A type the binding builds by hand: its Python type is in BUILT."""


def parse(t):
    """A Rust type as (name, [arguments]); a tuple is ('()', parts), a slice ('[]', [item])."""
    t = t.strip()
    t = re.sub(r"^&('\w+ )?(mut )?", "", t).strip()
    if t.startswith("("):
        return ("()", [parse(p) for p in split_top(t[1:-1])])
    if t.startswith("["):
        return ("[]", [parse(t[1:-1])])
    if "<" not in t:
        return (t.split("::")[-1], [])
    head = t[:t.index("<")]
    args = [a for a in split_top(t[t.index("<") + 1:t.rindex(">")]) if not a.startswith("'")]
    return (head.split("::")[-1], [parse(a) for a in args])


class Types:
    """Renders Rust types as Python types for the stub of one module, and records what that stub imports."""

    def __init__(self, binding, module, used):
        self.binding, self.module, self.used, self.imports = binding, module, used, set()

    def cls(self, struct):
        c = self.binding.classes[struct]
        if c["module"] != self.module:
            self.imports.add((c["module"], c["name"]))
        return c["name"]

    def fill(self, text):
        """A stated type, each {struct} in it as the Python class it names."""
        return re.sub(r"\{(\w+)\}", lambda m: self.cls(m.group(1)), text)

    def __call__(self, t, out, owner=None):
        return self.render(parse(t) if isinstance(t, str) else t, out, owner)

    def render(self, node, out, owner):
        name, args = node
        r = lambda n: self.render(n, out, owner)  # noqa: E731
        if name == "()":
            return "None" if not args else "tuple[" + ", ".join(r(a) for a in args) + "]"
        if name in ("PyResult", "Result"):
            return r(args[0])
        if name == "Option":
            return r(args[0]) + " | None"
        if name in ("Vec", "[]"):
            if args[0][0] == "u8":
                return "bytes"
            return ("list[" if out else "Sequence[") + r(args[0]) + "]"
        if name in ("Bound", "Py", "PyRef", "Borrowed"):
            return r(args[-1])
        if name in ("PyAny", "PyTuple", "PyDict", "PyList"):
            raise Built(name)
        if name == "PyBytes":
            return "bytes"
        if name == "Self":
            return self.cls(owner)
        if name in WHOLE:
            return "int"
        if name in ("f64", "f32"):
            return "float"
        if name == "bool":
            return "bool"
        if name in ("String", "str"):
            return "str"
        if name in CONVERSIONS:
            return self.fill(CONVERSIONS[name])
        if name in self.binding.aliases:
            if name in BUILT:
                self.used.add(name)
                return self.fill(BUILT[name])
            return r(parse(self.binding.aliases[name]))
        if name in self.binding.classes:
            return self.cls(name)
        raise KeyError(f"no Python type for the Rust type {name}")


# ---------------------------------------------------------------------------------------------------------------
# The stubs.
# ---------------------------------------------------------------------------------------------------------------
RICH = {"__lt__", "__le__", "__eq__", "__ne__", "__gt__", "__ge__"}
SKIPPED = {"__doc__", "__module__", "__new__", "__dict__", "__weakref__"}
SHADOWED = {"bool", "bytes", "dict", "float", "int", "list", "object", "str", "tuple", "type"}


class Stub:
    """The stub of one module of the package."""

    def __init__(self, binding, module, built, used, missing):
        self.binding, self.module = binding, module
        self.types = Types(binding, module, used)
        self.built, self.used, self.missing = built, used, missing
        self.lines = []

    def typed(self, key, t, out, owner=None):
        """The Python type of the Rust type t at key, from BUILT when the binding builds it by hand."""
        try:
            rendered = self.types(t, out, owner)
        except Built:
            if key not in self.built:
                self.missing.append(f"{key}: Rust type {t}")
                return "object"
            self.used.add(key)
            rendered = self.types.fill(self.built[key])
        if key in self.built and key not in self.used:
            self.missing.append(f"{key}: Rust states the type ({rendered}); BUILT need not")
        return rendered

    def params(self, obj, fn, key, owner=None, first=None, given=None):
        """The parameter list of obj as the installed module gives it, typed from the Rust function fn, or as given."""
        given = given or {}
        rust = dict(fn.params)
        out, star = [first] if first else [], False
        params = list(inspect.signature(obj).parameters.values())
        if first and params and params[0].name in ("self", "cls"):
            params = params[1:]
        # A slot such as __add__ is positional only, and Python names its parameters itself: they are Rust's, in order.
        order = [n for n, t in fn.params if not t.startswith("Python")]
        for i, p in enumerate(params):
            star = star or p.kind == p.VAR_POSITIONAL
            if p.kind == p.KEYWORD_ONLY and not star:
                out.append("*")
                star = True
            name = p.name if p.name in rust or p.kind != p.POSITIONAL_ONLY else order[i]
            if p.name in given:
                out.append(f"{p.name}: {self.types.fill(given[p.name])}")
                continue
            if name in fn.choices:
                words = "Literal[" + ", ".join(f'"{w}"' for w in choice_words(fn.choices[name][0])) + "]"
                if parse(rust[name]) != ((("Option", [("str", [])])) if fn.choices[name][1] else ("str", [])):
                    raise ValueError(f"{key}({name}): choice::<T> reads an Option<&str>, chosen::<T> a &str,"
                                     f" not {rust[name]}")
                t = words + (" | None" if fn.choices[name][1] else "")
            else:
                t = self.typed(f"{key}({name})", rust[name], False, owner)
            text = {p.VAR_POSITIONAL: "*", p.VAR_KEYWORD: "**"}.get(p.kind, "") + f"{p.name}: {t}"
            if p.default is not p.empty:
                d = p.default
                text += " = " + (repr(d).replace("'", '"') if d is None or isinstance(d, (bool, int, str)) else "...")
            out.append(text)
            if p.kind == p.POSITIONAL_ONLY and (i + 1 == len(params) or params[i + 1].kind != p.POSITIONAL_ONLY):
                out.append("/")
        return ", ".join(out)

    def function(self, name, obj, indent="", decorator=None, owner=None, fn=None, key=None, first=None):
        fn = fn or self.binding.functions[obj.__name__]
        key = key or f"{self.module}.{name}"
        overloads = self.built.get(f"{key} ->")
        if isinstance(overloads, list):
            self.used.add(f"{key} ->")
            for given, ret in overloads:
                self.lines.append(f"{indent}@overload")
                if decorator:
                    self.lines.append(f"{indent}@{decorator}")
                params = self.params(obj, fn, key, owner, first, given)
                self.lines.append(f"{indent}def {name}({params}) -> {self.types.fill(ret)}: ...")
            return
        ret = self.typed(f"{key} ->", fn.ret, True, owner)
        if decorator:
            self.lines.append(f"{indent}@{decorator}")
        self.lines.append(f"{indent}def {name}({self.params(obj, fn, key, owner, first)}) -> {ret}: ...")

    def klass(self, name, cls):
        struct = self.binding.struct_of(cls)
        info = self.binding.classes[struct]
        methods = self.binding.methods.get(struct, {})
        here = vars(cls)
        key = f"{self.module}.{name}"
        self.lines += ["", "", "@final", f"class {name}:"]
        start = len(self.lines)
        new = next((f for f in methods.values() if f.attr("new")), None)
        if new is not None:
            self.function("__new__", cls, "    ", owner=struct, fn=new, key=f"{key}.__new__", first="cls")
            self.lines[-1] = self.lines[-1].replace(f"-> {name}:", "-> Self:")
        for member, fn in methods.items():
            if fn.attr("new"):
                continue
            mkey = f"{key}.{member}"
            if member == "__richcmp__":
                other = self.typed(f"{mkey}(o)", dict(fn.params)["o"], False, struct)
                for op in ("__lt__", "__le__", "__gt__", "__ge__"):
                    self.lines.append(f"    def {op}(self, other: {other}, /) -> bool: ...")
                self.lines.append("    def __eq__(self, other: object, /) -> bool: ...")
                self.lines.append("    def __ne__(self, other: object, /) -> bool: ...")
                continue
            if member not in here:
                raise KeyError(f"{mkey} is in the binding and not in the installed module")
            if fn.attr("getter"):
                self.lines.append("    @property")
                self.lines.append(f"    def {member}(self) -> {self.typed(f'{mkey} ->', fn.ret, True, struct)}: ...")
            elif fn.attr("staticmethod"):
                self.function(member, getattr(cls, member), "    ", "staticmethod", struct, fn, mkey)
            elif fn.attr("classmethod"):
                self.function(member, getattr(cls, member), "    ", "classmethod", struct, fn, mkey, "cls")
            else:
                self.function(member, getattr(cls, member), "    ", None, struct, fn, mkey, "self")
        for field, t in info["fields"]:
            self.lines.append("    @property")
            self.lines.append(f"    def {field}(self) -> {self.typed(f'{key}.{field} ->', t, True, struct)}: ...")
        if "eq" in info["flags"]:
            self.lines.append("    def __eq__(self, other: object, /) -> bool: ...")
            self.lines.append("    def __ne__(self, other: object, /) -> bool: ...")
        if "hash" in info["flags"]:
            self.lines.append("    def __hash__(self) -> int: ...")
        elif here.get("__hash__", "") is None:
            self.lines.append("    __hash__: ClassVar[None]  # type: ignore[assignment]")
        # A member named as a builtin type, such as bytes(), hides that type in the class body: name it from builtins.
        for shadowed in sorted(SHADOWED & set(here)):
            for i in range(start, len(self.lines)):
                self.lines[i] = re.sub(rf"(?<![\w.])(?<!def ){shadowed}\b", f"builtins.{shadowed}", self.lines[i])
        unread = set(here) - SKIPPED - set(methods) - {f for f, _ in info["fields"]} - RICH - {"__hash__"}
        if unread:
            raise KeyError(f"{key} has {sorted(unread)} in the installed module and not in the binding")
        if len(self.lines) == start:
            self.lines.append("    ...")

    def error(self, name, cls, variants):
        base = "Exception" if name == "Refused" else "Refused"
        self.lines += ["", "", f"class {name}({base}):"]
        fields = variants.get(name, [])
        for field, t in fields:
            self.lines.append(f"    {field}: {self.types(t, True)}")
        if not fields:
            self.lines.append("    ...")

    def render(self, mod, variants):
        names = list(mod.__all__)
        body = []
        for name in names:
            obj = getattr(mod, name)
            if name == "__version__":
                self.lines.append("__version__: str")
            elif isinstance(obj, type) and issubclass(obj, Exception):
                self.error(name, obj, variants)
            elif isinstance(obj, type):
                self.klass(name, obj)
            else:
                body.append((name, obj))
        if body:
            self.lines.append("")
            if any(line.startswith("class ") for line in self.lines):
                self.lines.append("")
            for name, obj in body:
                self.function(name, obj)
        text = "\n".join(self.lines)
        head = ["# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it."]
        # Buffer, any object with the buffer protocol, is in collections.abc from Python 3.12 only, so a stub for 3.11
        # takes it from typing_extensions, which type checkers carry; a stub is never imported when Python runs.
        stdlib = [("collections.abc", "Iterable"), ("collections.abc", "Sequence"), ("fractions", "Fraction"),
                  ("typing", "Any"), ("typing", "ClassVar"), ("typing", "Literal"), ("typing", "Self"),
                  ("typing", "final"), ("typing", "overload"), ("typing_extensions", "Buffer")]
        imports = sorted({(m, n) for m, n in stdlib if re.search(rf"\b{n}\b", text)})
        imports += sorted((m, n) for m, n in self.types.imports if m != self.module and re.search(rf"\b{n}\b", text))
        if "builtins." in text:
            imports.insert(0, ("builtins", None))
        if imports:
            head.append("")
            grouped = {}
            for m, n in imports:
                grouped.setdefault(m, []).append(n)
            head += [f"import {m}" if ns == [None] else f"from {m} import {', '.join(ns)}" for m, ns in grouped.items()]
        head += ["", "__all__ = [" + ", ".join(f'"{n}"' for n in names) + "]" if names else "__all__: list[str] = []"]
        if self.lines and self.lines[0] != "":
            head.append("")
        return "\n".join(head + self.lines) + "\n"


def modules():
    """Every module of the package by name, the package first, each stratum before its modules."""
    names = ["fastwsp", "fastwsp.registry"]
    for stratum in STRATA:
        names.append(f"fastwsp.{stratum}")
        package = importlib.import_module(f"fastwsp.{stratum}")
        names += [f"fastwsp.{stratum}.{m.name}" for m in pkgutil.iter_modules(package.__path__)]
    return names


def path_of(module):
    """The stub's path: beside the module, or as the package's __init__.pyi."""
    mod = importlib.import_module(module)
    return Path(mod.__file__).with_suffix(".pyi").relative_to(Path(fastwsp.__file__).parent)


def stubs():
    """Every stub as {path relative to the package: text}, and what BUILT lacks or holds needlessly."""
    binding = Binding(BINDING)
    variants = binding.errors(ERRORS)
    used, missing, out = set(), [], {}
    for module in modules():
        out[path_of(module)] = Stub(binding, module, BUILT, used, missing).render(
            importlib.import_module(module), variants)
    missing += [f"{key}: BUILT names nothing the stubs type" for key in sorted(set(BUILT) - used)]
    out[Path("py.typed")] = ""
    return out, missing


def main(argv):
    out, missing = stubs()
    for line in missing:
        print(line, file=sys.stderr)
    if "--check" in argv:
        stale = [p for p, text in out.items() if not (PACKAGE / p).exists() or (PACKAGE / p).read_text() != text]
        for p in stale:
            print(f"lib/python/fastwsp/{p} is not what tools/stubs.py writes", file=sys.stderr)
        return 1 if stale or missing else 0
    if missing:
        return 1
    for p, text in out.items():
        (PACKAGE / p).write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
