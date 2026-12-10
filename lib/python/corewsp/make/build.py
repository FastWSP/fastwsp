"""corewsp.make.build: step on an integer form; AND, OR, NOT, XOR; parity with n units; priority weights and priority layer; rule-list compiler; piecewise-linear curves; saturating soft steps; symmetric-function compiler; truth-table compiler; recipes: networks written by code.

Implemented: BUILD-STEP, as step; BUILD-MCCULLOCH-PITTS, as conj, disj, neg and xor; BUILD-PARITY, as parity; BUILD-PRIORITY, as priority and priority_layer; BUILD-DECISION-LIST, as compile_rules; BUILD-PIECEWISE, as curve; BUILD-SOFT-STEP, as soft_step; BUILD-SYMMETRIC, as compile_symmetric; BUILD-TRUTH-TABLE, as compile_truth_table; BUILD-RECIPE, as Recipe and realize.
"""

from corewsp._corewsp import build_Recipe as Recipe
from corewsp._corewsp import build_compile_rules as compile_rules
from corewsp._corewsp import build_compile_symmetric as compile_symmetric
from corewsp._corewsp import build_compile_truth_table as compile_truth_table
from corewsp._corewsp import build_conj as conj
from corewsp._corewsp import build_curve as curve
from corewsp._corewsp import build_disj as disj
from corewsp._corewsp import build_neg as neg
from corewsp._corewsp import build_parity as parity
from corewsp._corewsp import build_priority as priority
from corewsp._corewsp import build_priority_layer as priority_layer
from corewsp._corewsp import build_realize as realize
from corewsp._corewsp import build_soft_step as soft_step
from corewsp._corewsp import build_step as step
from corewsp._corewsp import build_xor as xor

__all__ = [
    "Recipe",
    "compile_rules",
    "compile_symmetric",
    "compile_truth_table",
    "conj",
    "curve",
    "disj",
    "neg",
    "parity",
    "priority",
    "priority_layer",
    "realize",
    "soft_step",
    "step",
    "xor",
]
