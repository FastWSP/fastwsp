"""fastwsp.host.protocol: arms x controls x repeats.

Implemented: PROTOCOL-RUN, as run, order, replay and Record.
"""

from fastwsp._fastwsp import protocol_Record as Record
from fastwsp._fastwsp import protocol_order as order
from fastwsp._fastwsp import protocol_replay as replay
from fastwsp._fastwsp import protocol_run as run

__all__ = ["Record", "order", "replay", "run"]
