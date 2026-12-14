# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it.

from fastwsp.ground.net import Network

__all__ = ["is_invisible", "plant"]

def is_invisible(faulty: Network, healthy: Network) -> bool: ...
def plant(net: Network, kind: str, *, unit: int | None = None, row: int | None = None, rows: tuple[int, int] | None = None, columns: tuple[int, int] | None = None) -> Network: ...
