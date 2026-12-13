"""fastwsp.host.socket: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.

Implemented: SOCKET-PROGRAMMER, as Session and Outcome; SOCKET-ZERO-FEEDBACK, as Session in the setting "once";
SOCKET-BUDGETED, as Session in the setting "budgeted"; SOCKET-RECIPE, as Session in the setting "recipe";
SOCKET-READER, as Reader and Readings; SOCKET-HEALTHY, as Session in the setting "healthy".
"""

from fastwsp._fastwsp import socket_Outcome as Outcome
from fastwsp._fastwsp import socket_Reader as Reader
from fastwsp._fastwsp import socket_Readings as Readings
from fastwsp._fastwsp import socket_Session as Session

__all__ = ["Outcome", "Reader", "Readings", "Session"]
