"""fastwsp.measure.rank: documents scored against a query by BM25, from the counts of a collection.

Implemented: RANK-BM25, as Collection.
"""

from fastwsp._fastwsp import rank_Collection as Collection

__all__ = ["Collection"]
