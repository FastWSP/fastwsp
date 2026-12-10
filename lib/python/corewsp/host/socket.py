"""corewsp.host.socket: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.

Implemented: SOCKET-PROGRAMMER, as Outcome; SOCKET-ZERO-FEEDBACK, as once; SOCKET-BUDGETED, as budgeted;
SOCKET-RECIPE, as recipe; SOCKET-READER, as reader and Readings; SOCKET-HEALTHY, as healthy.
"""

from corewsp._corewsp import socket_Outcome as Outcome
from corewsp._corewsp import socket_Readings as Readings
from corewsp._corewsp import socket_budgeted as budgeted
from corewsp._corewsp import socket_healthy as healthy
from corewsp._corewsp import socket_once as once
from corewsp._corewsp import socket_reader as reader
from corewsp._corewsp import socket_recipe as recipe

__all__ = ["Outcome", "Readings", "budgeted", "healthy", "once", "reader", "recipe"]
