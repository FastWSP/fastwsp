"""corewsp.host.socket: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.

Implemented: SOCKET-PROGRAMMER, as Outcome; SOCKET-ZERO-FEEDBACK, as once; SOCKET-BUDGETED, as budgeted.
Planned: SOCKET-RECIPE, SOCKET-READER, SOCKET-HEALTHY.
"""

from corewsp._corewsp import socket_Outcome as Outcome
from corewsp._corewsp import socket_budgeted as budgeted
from corewsp._corewsp import socket_once as once

__all__ = ["Outcome", "budgeted", "once"]
