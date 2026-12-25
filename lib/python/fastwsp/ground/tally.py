"""fastwsp.ground.tally: counts over tokens, as folds that can be cut anywhere and merged.

Implemented: TALLY-PAIRS, as PairFold and check_pairs; TALLY-HEAVY, as HeavyFold and check_heavy;
TALLY-ASSOCIATION, as Association, order, check_association and check_enclosure.
"""

from fastwsp._fastwsp import tally_Association as Association
from fastwsp._fastwsp import tally_HeavyFold as HeavyFold
from fastwsp._fastwsp import tally_PairFold as PairFold
from fastwsp._fastwsp import tally_check_association as check_association
from fastwsp._fastwsp import tally_check_enclosure as check_enclosure
from fastwsp._fastwsp import tally_check_heavy as check_heavy
from fastwsp._fastwsp import tally_check_pairs as check_pairs
from fastwsp._fastwsp import tally_order as order

__all__ = [
    "Association",
    "HeavyFold",
    "PairFold",
    "check_association",
    "check_enclosure",
    "check_heavy",
    "check_pairs",
    "order",
]
