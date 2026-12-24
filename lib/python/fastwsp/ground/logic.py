"""fastwsp.ground.logic: formulas over linear comparisons: one text, one normal form of rows, clauses.

Implemented: LOGIC-FORMULA, as canonical, digest, value, clauses and rows.
"""

from fastwsp._fastwsp import logic_canonical as canonical
from fastwsp._fastwsp import logic_clauses as clauses
from fastwsp._fastwsp import logic_digest as digest
from fastwsp._fastwsp import logic_rows as rows
from fastwsp._fastwsp import logic_value as value

__all__ = ["canonical", "clauses", "digest", "rows", "value"]
