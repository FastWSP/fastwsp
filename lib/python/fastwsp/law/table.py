"""fastwsp.law.table: exhaustive table; functional equality on a domain; agreement, score, majority floor; support: where the points lie.

Implemented: TABLE-EXHAUSTIVE, as tabulate; TABLE-SAME-FUNCTION, as same_function; TABLE-AGREEMENT, as agreement and majority_floor; TABLE-SUPPORT, as support.
"""

from fastwsp._fastwsp import table_agreement as agreement
from fastwsp._fastwsp import table_majority_floor as majority_floor
from fastwsp._fastwsp import table_same_function as same_function
from fastwsp._fastwsp import table_support as support
from fastwsp._fastwsp import table_tabulate as tabulate

__all__ = ["agreement", "majority_floor", "same_function", "support", "tabulate"]
