"""fastwsp.measure.score: the table of true against given classes, and precision, recall and F1 from its counts.

Implemented: SCORE-CONFUSION, as Confusion, ClassCounts, ClassMean, confusion and check_confusion; SCORE-PAIRS-IN-ORDER,
as PairsFold, PairsInOrder, pairs_in_order and check_pairs.
"""

from fastwsp._fastwsp import score_ClassCounts as ClassCounts
from fastwsp._fastwsp import score_ClassMean as ClassMean
from fastwsp._fastwsp import score_Confusion as Confusion
from fastwsp._fastwsp import score_PairsFold as PairsFold
from fastwsp._fastwsp import score_PairsInOrder as PairsInOrder
from fastwsp._fastwsp import score_check_confusion as check_confusion
from fastwsp._fastwsp import score_check_pairs as check_pairs
from fastwsp._fastwsp import score_confusion as confusion
from fastwsp._fastwsp import score_pairs_in_order as pairs_in_order

__all__ = ["ClassCounts", "ClassMean", "Confusion", "PairsFold", "PairsInOrder", "check_confusion", "check_pairs",
           "confusion", "pairs_in_order"]
