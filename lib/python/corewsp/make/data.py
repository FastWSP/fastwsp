"""corewsp.make.data: rule tables with reference networks; every allowed parameter checked; relabelled and feature twins; aim, select, report split.

Implemented: DATA-RULE-TABLE, as from_rule and Table; DATA-EVERY-DRAW, as check_every_draw and Draws; DATA-TWINS, as relabel_twin and feature_twin; DATA-SPLIT, as split and Split.
"""

from corewsp._corewsp import data_Draws as Draws
from corewsp._corewsp import data_Split as Split
from corewsp._corewsp import data_Table as Table
from corewsp._corewsp import data_check_every_draw as check_every_draw
from corewsp._corewsp import data_feature_twin as feature_twin
from corewsp._corewsp import data_from_rule as from_rule
from corewsp._corewsp import data_relabel_twin as relabel_twin
from corewsp._corewsp import data_split as split

__all__ = ["Draws", "Split", "Table", "check_every_draw", "feature_twin", "from_rule", "relabel_twin", "split"]
