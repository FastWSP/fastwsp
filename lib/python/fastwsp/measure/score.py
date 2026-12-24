"""fastwsp.measure.score: the table of true against given classes, and precision, recall and F1 from its counts.

Implemented: SCORE-CONFUSION, as Confusion, ClassCounts, ClassMean, confusion and check_confusion.
"""

from fastwsp._fastwsp import score_ClassCounts as ClassCounts
from fastwsp._fastwsp import score_ClassMean as ClassMean
from fastwsp._fastwsp import score_Confusion as Confusion
from fastwsp._fastwsp import score_check_confusion as check_confusion
from fastwsp._fastwsp import score_confusion as confusion

__all__ = ["ClassCounts", "ClassMean", "Confusion", "check_confusion", "confusion"]
