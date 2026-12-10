"""fastwsp.search.repair: visible faults by structure; invisible faults by class enumeration; repair guided by a reading.

Implemented: REPAIR-VISIBLE, as visible; REPAIR-INVISIBLE, as invisible and invisible_candidates; REPAIR-BY-READING, as from_reading.
"""

from fastwsp._fastwsp import repair_from_reading as from_reading
from fastwsp._fastwsp import repair_invisible as invisible
from fastwsp._fastwsp import repair_invisible_candidates as invisible_candidates
from fastwsp._fastwsp import repair_visible as visible

__all__ = ["from_reading", "invisible", "invisible_candidates", "visible"]
