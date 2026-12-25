"""fastwsp.ground.assign: a largest pairing of a two-sided relation with a cover of its size, and a cheapest one-to-one
assignment with its prices.

Implemented: ASSIGN-MATCHING, as Matching, matching and verify_matching; ASSIGN-COST, as Assignment, cheapest,
verify_cheapest, cheapest_bytes, cheapest_read and cheapest_digest.
"""

from fastwsp._fastwsp import assign_Assignment as Assignment
from fastwsp._fastwsp import assign_cheapest as cheapest
from fastwsp._fastwsp import assign_cheapest_bytes as cheapest_bytes
from fastwsp._fastwsp import assign_cheapest_digest as cheapest_digest
from fastwsp._fastwsp import assign_cheapest_read as cheapest_read
from fastwsp._fastwsp import assign_matching as matching
from fastwsp._fastwsp import assign_Matching as Matching
from fastwsp._fastwsp import assign_verify_cheapest as verify_cheapest
from fastwsp._fastwsp import assign_verify_matching as verify_matching

__all__ = ["Assignment", "Matching", "cheapest", "cheapest_bytes", "cheapest_digest", "cheapest_read", "matching",
           "verify_cheapest", "verify_matching"]
