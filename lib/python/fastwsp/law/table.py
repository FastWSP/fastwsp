"""fastwsp.law.table: exhaustive table; functional equality on a domain; agreement, score, majority floor; support: where the points lie; what a fold keeps, declared.

Implemented: TABLE-EXHAUSTIVE, as tabulate; TABLE-SAME-FUNCTION, as same_function; TABLE-AGREEMENT, as agreement, AgreementFold and majority_floor; TABLE-SUPPORT, as support and SupportFold; TABLE-KEEP, as the keep text every fold takes: all, commonest k, last w, or only and a filter on role, form, outcome and class.
"""

from fastwsp._fastwsp import table_AgreementFold as AgreementFold
from fastwsp._fastwsp import table_SupportFold as SupportFold
from fastwsp._fastwsp import table_agreement as agreement
from fastwsp._fastwsp import table_majority_floor as majority_floor
from fastwsp._fastwsp import table_same_function as same_function
from fastwsp._fastwsp import table_support as support
from fastwsp._fastwsp import table_tabulate as tabulate

__all__ = ["AgreementFold", "SupportFold", "agreement", "majority_floor", "same_function", "support", "tabulate"]
