"""fastwsp.measure.rank: documents scored against a query by BM25, and the nodes of weighted rows by PageRank.

Implemented: RANK-BM25, as Collection; RANK-PAGERANK, as pagerank and PageRank.
"""

from fastwsp._fastwsp import rank_Collection as Collection
from fastwsp._fastwsp import rank_PageRank as PageRank
from fastwsp._fastwsp import rank_pagerank as pagerank

__all__ = ["Collection", "PageRank", "pagerank"]
