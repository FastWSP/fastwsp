"""fastwsp.measure.rank: documents scored against a query by BM25, the nodes of weighted rows by PageRank, and a ranking measured by the gains of its documents.

Implemented: RANK-BM25, as Collection; RANK-PAGERANK, as pagerank and PageRank; RANK-PRECISION-AT-K, as precision_at_k; RANK-AVERAGE-PRECISION, as average_precision and AveragePrecision; RANK-DCG, as cumulated_gain and discounted_cumulated_gain; RANK-NDCG, as normalized_cumulated_gain and normalized_discounted_cumulated_gain; RANK-COLLECTION-BYTES, as collection_bytes, collection_digest and collection_read.
"""

from fastwsp._fastwsp import rank_AveragePrecision as AveragePrecision
from fastwsp._fastwsp import rank_Collection as Collection
from fastwsp._fastwsp import rank_PageRank as PageRank
from fastwsp._fastwsp import rank_average_precision as average_precision
from fastwsp._fastwsp import rank_collection_bytes as collection_bytes
from fastwsp._fastwsp import rank_collection_digest as collection_digest
from fastwsp._fastwsp import rank_collection_read as collection_read
from fastwsp._fastwsp import rank_cumulated_gain as cumulated_gain
from fastwsp._fastwsp import rank_discounted_cumulated_gain as discounted_cumulated_gain
from fastwsp._fastwsp import rank_normalized_cumulated_gain as normalized_cumulated_gain
from fastwsp._fastwsp import rank_normalized_discounted_cumulated_gain as normalized_discounted_cumulated_gain
from fastwsp._fastwsp import rank_pagerank as pagerank
from fastwsp._fastwsp import rank_precision_at_k as precision_at_k

__all__ = ["AveragePrecision", "Collection", "PageRank", "average_precision", "collection_bytes", "collection_digest", "collection_read", "cumulated_gain", "discounted_cumulated_gain", "normalized_cumulated_gain", "normalized_discounted_cumulated_gain", "pagerank", "precision_at_k"]
