# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it.

from typing import Literal
from fastwsp.ground.net import Network

__all__ = ["length", "parse", "render"]

def length(net: Network, layout: Literal["dense", "sparse"] | None = None, decimals: int | None = None) -> int: ...
def parse(text: str) -> Network: ...
def render(net: Network, layout: Literal["dense", "sparse"] | None = None, decimals: int | None = None) -> str: ...
