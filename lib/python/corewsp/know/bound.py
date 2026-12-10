"""corewsp.know.bound: interval propagation; linear relaxation, back-substituted; complete bound by branch and bound; decision safety under rounding; unit status: dead, active, unstable.

Implemented: BOUND-INTERVAL, as interval; BOUND-LINEAR-RELAXATION, as linear; BOUND-SAFE-DECISION, as decision_safe; BOUND-UNIT-STATUS, as unit_status. Planned: BOUND-BRANCH-AND-BOUND.
"""

from corewsp._corewsp import bound_decision_safe as decision_safe
from corewsp._corewsp import bound_interval as interval
from corewsp._corewsp import bound_linear as linear
from corewsp._corewsp import bound_unit_status as unit_status

__all__ = ["decision_safe", "interval", "linear", "unit_status"]
