"""corewsp.make.build: step on an integer form; AND, OR, NOT, XOR; parity with n units; priority weights and priority layer; rule-list compiler; piecewise-linear curves; saturating soft steps; symmetric-function compiler; truth-table compiler; recipes: networks written by code.

Implemented: BUILD-STEP, as step; BUILD-MCCULLOCH-PITTS, as conj, disj, neg and xor; BUILD-PARITY, as parity; BUILD-PRIORITY, as priority and priority_layer; BUILD-DECISION-LIST, as compile_rules. Planned: BUILD-PIECEWISE, BUILD-SOFT-STEP, BUILD-SYMMETRIC, BUILD-TRUTH-TABLE, BUILD-RECIPE.
"""

from corewsp._corewsp import build_compile_rules as compile_rules
from corewsp._corewsp import build_conj as conj
from corewsp._corewsp import build_disj as disj
from corewsp._corewsp import build_neg as neg
from corewsp._corewsp import build_parity as parity
from corewsp._corewsp import build_priority as priority
from corewsp._corewsp import build_priority_layer as priority_layer
from corewsp._corewsp import build_step as step
from corewsp._corewsp import build_xor as xor

__all__ = ["compile_rules", "conj", "disj", "neg", "parity", "priority", "priority_layer", "step", "xor"]
