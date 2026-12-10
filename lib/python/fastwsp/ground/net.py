"""fastwsp.ground.net: network value, architecture, addresses; forward pass and decision.

Implemented: NET-VALUE, as Network and Address; NET-FORWARD, as forward and decide.
"""

from fastwsp._fastwsp import net_Address as Address
from fastwsp._fastwsp import net_decide as decide
from fastwsp._fastwsp import net_forward as forward
from fastwsp._fastwsp import net_Network as Network

__all__ = ["Address", "Network", "decide", "forward"]
