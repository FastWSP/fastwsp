"""fastwsp.make.data: rule tables with reference networks; every allowed parameter checked; relabelled and feature twins; aim, select, report split.

Implemented: DATA-RULE-TABLE, as from_rule and Table; DATA-EVERY-DRAW, as check_every_draw and Draws; DATA-TWINS, as relabel_twin and feature_twin; DATA-SPLIT, as split and Split.
"""

from fastwsp._fastwsp import data_Draws as Draws
from fastwsp._fastwsp import data_Split as Split
from fastwsp._fastwsp import data_Table as Table
from fastwsp._fastwsp import data_check_every_draw as check_every_draw
from fastwsp._fastwsp import data_feature_twin as feature_twin
from fastwsp._fastwsp import data_from_rule as from_rule
from fastwsp._fastwsp import data_relabel_twin as relabel_twin
from fastwsp._fastwsp import data_split as split

__all__ = ["Draws", "Split", "Table", "check_every_draw", "feature_twin", "from_rule", "relabel_twin", "split"]
