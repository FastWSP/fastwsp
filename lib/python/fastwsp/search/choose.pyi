# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it.

from collections.abc import Sequence
from fastwsp.measure.oracle import Host

__all__ = ["pick"]

def pick(host: Host, candidates: Sequence[str]) -> int | None: ...
