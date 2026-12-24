"""fastwsp.ground.tally: counts over tokens, as folds that can be cut anywhere and merged.

Implemented: TALLY-PAIRS, as PairFold and check_pairs; TALLY-HEAVY, as HeavyFold and check_heavy.
"""

from fastwsp._fastwsp import tally_HeavyFold as HeavyFold
from fastwsp._fastwsp import tally_PairFold as PairFold
from fastwsp._fastwsp import tally_check_heavy as check_heavy
from fastwsp._fastwsp import tally_check_pairs as check_pairs

__all__ = ["HeavyFold", "PairFold", "check_heavy", "check_pairs"]
