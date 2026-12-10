"""corewsp.know.bound: interval propagation; linear relaxation, back-substituted; complete bound by branch and bound; decision safety under rounding; unit status: dead, active, unstable.

Implemented: BOUND-INTERVAL, as interval; BOUND-UNIT-STATUS, as unit_status. Planned: BOUND-LINEAR-RELAXATION, BOUND-BRANCH-AND-BOUND, BOUND-SAFE-DECISION.
"""

from corewsp._corewsp import bound_interval as interval
from corewsp._corewsp import bound_unit_status as unit_status

__all__ = ["interval", "unit_status"]
