"""corewsp.ground.net: network value, architecture, addresses; forward pass and decision.

Implemented: NET-VALUE, as Network and Address; NET-FORWARD, as forward and decide.
"""

from corewsp._corewsp import net_Address as Address
from corewsp._corewsp import net_decide as decide
from corewsp._corewsp import net_forward as forward
from corewsp._corewsp import net_Network as Network

__all__ = ["Address", "Network", "decide", "forward"]
