"""fastwsp.make.fault: the four planted faults; invisibility check.

Implemented: FAULT-VARAM, as plant; FAULT-INVISIBLE, as is_invisible.
"""

from fastwsp._fastwsp import fault_is_invisible as is_invisible
from fastwsp._fastwsp import fault_plant as plant

__all__ = ["is_invisible", "plant"]
