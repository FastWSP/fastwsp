"""corewsp.ground.gate: four validity gates, total; stated-output spot check.

Implemented: GATE-VALIDITY, as check; GATE-SPOT-CHECK, as spot_check.
"""

from corewsp._corewsp import gate_check as check
from corewsp._corewsp import gate_spot_check as spot_check

__all__ = ["check", "spot_check"]
