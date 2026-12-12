"""fastwsp.host.socket: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.

Implemented: SOCKET-PROGRAMMER, as Outcome and Session; SOCKET-ZERO-FEEDBACK, as once; SOCKET-BUDGETED, as budgeted;
SOCKET-RECIPE, as recipe; SOCKET-READER, as reader, Readings and Reader; SOCKET-HEALTHY, as healthy.
"""

from fastwsp._fastwsp import socket_Outcome as Outcome
from fastwsp._fastwsp import socket_Reader as Reader
from fastwsp._fastwsp import socket_Readings as Readings
from fastwsp._fastwsp import socket_Session as Session
from fastwsp._fastwsp import socket_budgeted as budgeted
from fastwsp._fastwsp import socket_healthy as healthy
from fastwsp._fastwsp import socket_once as once
from fastwsp._fastwsp import socket_reader as reader
from fastwsp._fastwsp import socket_recipe as recipe

__all__ = ["Outcome", "Reader", "Readings", "Session", "budgeted", "healthy", "once", "reader", "recipe"]
