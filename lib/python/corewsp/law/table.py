"""corewsp.law.table: exhaustive table; functional equality on a domain; agreement, score, majority floor.

Implemented: TABLE-EXHAUSTIVE, as tabulate; TABLE-SAME-FUNCTION, as same_function. Planned: TABLE-AGREEMENT.
"""

from corewsp._corewsp import table_same_function as same_function
from corewsp._corewsp import table_tabulate as tabulate

__all__ = ["same_function", "tabulate"]
