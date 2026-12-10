"""corewsp.law.table: exhaustive table; functional equality on a domain; agreement, score, majority floor.

Implemented: TABLE-EXHAUSTIVE, as tabulate; TABLE-SAME-FUNCTION, as same_function; TABLE-AGREEMENT, as agreement and majority_floor.
"""

from corewsp._corewsp import table_agreement as agreement
from corewsp._corewsp import table_majority_floor as majority_floor
from corewsp._corewsp import table_same_function as same_function
from corewsp._corewsp import table_tabulate as tabulate

__all__ = ["agreement", "majority_floor", "same_function", "tabulate"]
