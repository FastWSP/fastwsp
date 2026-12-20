"""fastwsp.ground.lp: linear programs, exact and certified.

Implemented: LP-SIMPLEX, as maximize and verify.
"""

from fastwsp._fastwsp import lp_maximize as maximize
from fastwsp._fastwsp import lp_verify as verify

__all__ = ["maximize", "verify"]
