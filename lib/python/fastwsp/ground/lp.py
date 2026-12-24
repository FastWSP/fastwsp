"""fastwsp.ground.lp: linear programs, exact and certified.

Implemented: LP-SIMPLEX, as maximize and verify; LP-STRICT, as feasible, verify_feasible, feasible_bytes, feasible_read and
feasible_digest.
"""

from fastwsp._fastwsp import lp_feasible as feasible
from fastwsp._fastwsp import lp_feasible_bytes as feasible_bytes
from fastwsp._fastwsp import lp_feasible_digest as feasible_digest
from fastwsp._fastwsp import lp_feasible_read as feasible_read
from fastwsp._fastwsp import lp_maximize as maximize
from fastwsp._fastwsp import lp_verify as verify
from fastwsp._fastwsp import lp_verify_feasible as verify_feasible

__all__ = ["feasible", "feasible_bytes", "feasible_digest", "feasible_read", "maximize", "verify", "verify_feasible"]
