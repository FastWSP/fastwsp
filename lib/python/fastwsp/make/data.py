"""fastwsp.make.data: rule tables with reference networks; observed tables with their ceiling and conflicts; teaching by counting, then compiling; every allowed parameter checked; relabelled and feature twins; aim, select, report split.

Implemented: DATA-RULE-TABLE, as from_rule and Table; DATA-OBSERVED-TABLE, as from_points, Observed, split_given and SplitGiven; DATA-COUNT-THEN-COMPILE, as ObservedFold and Lookup; DATA-EVERY-DRAW, as check_every_draw and Draws; DATA-TWINS, as relabel_twin and feature_twin; DATA-SPLIT, as split and Split; DATA-TABLE-BYTES, as Table.bytes and Table.read, Split.bytes and Split.read, Observed.bytes and Observed.read, SplitGiven.bytes and SplitGiven.read; DATA-NAIVE-BAYES, as NaiveBayesFold; DATA-BAYES-PREFIX, as BayesPrefix, bayes_prefix and verify_bayes_prefix.
"""

from fastwsp._fastwsp import data_BayesPrefix as BayesPrefix
from fastwsp._fastwsp import data_Draws as Draws
from fastwsp._fastwsp import data_Lookup as Lookup
from fastwsp._fastwsp import data_NaiveBayesFold as NaiveBayesFold
from fastwsp._fastwsp import data_Observed as Observed
from fastwsp._fastwsp import data_ObservedFold as ObservedFold
from fastwsp._fastwsp import data_Split as Split
from fastwsp._fastwsp import data_SplitGiven as SplitGiven
from fastwsp._fastwsp import data_Table as Table
from fastwsp._fastwsp import data_bayes_prefix as bayes_prefix
from fastwsp._fastwsp import data_check_every_draw as check_every_draw
from fastwsp._fastwsp import data_feature_twin as feature_twin
from fastwsp._fastwsp import data_from_points as from_points
from fastwsp._fastwsp import data_from_rule as from_rule
from fastwsp._fastwsp import data_relabel_twin as relabel_twin
from fastwsp._fastwsp import data_split as split
from fastwsp._fastwsp import data_split_given as split_given
from fastwsp._fastwsp import data_verify_bayes_prefix as verify_bayes_prefix

__all__ = ["BayesPrefix", "Draws", "Lookup", "NaiveBayesFold", "Observed", "ObservedFold", "Split", "SplitGiven", "Table", "bayes_prefix", "check_every_draw", "feature_twin", "from_points", "from_rule", "relabel_twin", "split", "split_given", "verify_bayes_prefix"]
