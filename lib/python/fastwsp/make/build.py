"""fastwsp.make.build: step on an integer form; AND, OR, NOT, XOR; parity with n units; priority weights and priority layer; rule-list compiler; piecewise-linear curves; saturating soft steps; symmetric-function compiler; truth-table compiler; recipes: networks written by code.

Implemented: BUILD-STEP, as step; BUILD-MCCULLOCH-PITTS, as conj, disj, neg and xor; BUILD-PARITY, as parity; BUILD-PRIORITY, as priority and priority_layer; BUILD-DECISION-LIST, as compile_rules; BUILD-PIECEWISE, as curve; BUILD-SOFT-STEP, as soft_step; BUILD-SYMMETRIC, as compile_symmetric; BUILD-TRUTH-TABLE, as compile_truth_table; BUILD-RECIPE, as Recipe and realize.
"""

from fastwsp._fastwsp import build_Recipe as Recipe
from fastwsp._fastwsp import build_compile_rules as compile_rules
from fastwsp._fastwsp import build_compile_symmetric as compile_symmetric
from fastwsp._fastwsp import build_compile_truth_table as compile_truth_table
from fastwsp._fastwsp import build_conj as conj
from fastwsp._fastwsp import build_curve as curve
from fastwsp._fastwsp import build_disj as disj
from fastwsp._fastwsp import build_neg as neg
from fastwsp._fastwsp import build_parity as parity
from fastwsp._fastwsp import build_priority as priority
from fastwsp._fastwsp import build_priority_layer as priority_layer
from fastwsp._fastwsp import build_realize as realize
from fastwsp._fastwsp import build_soft_step as soft_step
from fastwsp._fastwsp import build_step as step
from fastwsp._fastwsp import build_xor as xor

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
