"""fastwsp.ground.net: network value, architecture, addresses; forward pass and decision; decide, or abstain within a margin; exact fractions at integer speed.

Implemented: NET-VALUE, as Network and Address; NET-FORWARD, as forward and decide; NET-REJECT-OPTION, as decide_or_abstain and decide_or_abstain_among; NET-SCALED, as scaled and Scaled.
"""

from fastwsp._fastwsp import net_Address as Address
from fastwsp._fastwsp import net_decide as decide
from fastwsp._fastwsp import net_decide_or_abstain as decide_or_abstain
from fastwsp._fastwsp import net_decide_or_abstain_among as decide_or_abstain_among
from fastwsp._fastwsp import net_forward as forward
from fastwsp._fastwsp import net_Network as Network
from fastwsp._fastwsp import net_Scaled as Scaled
from fastwsp._fastwsp import net_scaled as scaled

__all__ = ["Address", "Network", "Scaled", "decide", "decide_or_abstain", "decide_or_abstain_among", "forward", "scaled"]
