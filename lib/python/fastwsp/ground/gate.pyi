# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it.

from collections.abc import Sequence
from fractions import Fraction
from fastwsp.ground.net import Network
from fastwsp.ground.num import Rational

__all__ = ["check", "spot_check"]

def check(candidate: object, inputs: int, outputs: int, max_params: int) -> list[str]: ...
def spot_check(net: Network, cases: Sequence[tuple[Sequence[Rational | int | Fraction], int | Sequence[Rational | int | Fraction]]]) -> list[int]: ...
