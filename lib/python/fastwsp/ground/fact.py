"""fastwsp.ground.fact: statements held as a set over a table of names, and two such sets joined with nothing overwritten.

Implemented: FACT-STORE, as Store; FACT-MERGE, as merge, findings_bytes, findings_digest, verify_merge and verify.
"""

from fastwsp._fastwsp import fact_findings_bytes as findings_bytes
from fastwsp._fastwsp import fact_findings_digest as findings_digest
from fastwsp._fastwsp import fact_merge as merge
from fastwsp._fastwsp import fact_Store as Store
from fastwsp._fastwsp import fact_verify as verify
from fastwsp._fastwsp import fact_verify_merge as verify_merge

__all__ = ["Store", "findings_bytes", "findings_digest", "merge", "verify", "verify_merge"]
