"""fastwsp.ground.scan: a table of names, and every place its names stand in a text of bytes.

Implemented: SCAN-TRIE, as Names; SCAN-AHO-CORASICK, as Matcher, ScanState, hits_bytes, hits_digest and verify.
"""

from fastwsp._fastwsp import scan_hits_bytes as hits_bytes
from fastwsp._fastwsp import scan_hits_digest as hits_digest
from fastwsp._fastwsp import scan_Matcher as Matcher
from fastwsp._fastwsp import scan_Names as Names
from fastwsp._fastwsp import scan_ScanState as ScanState
from fastwsp._fastwsp import scan_verify as verify

__all__ = ["Matcher", "Names", "ScanState", "hits_bytes", "hits_digest", "verify"]
