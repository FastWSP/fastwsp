# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it.

from collections.abc import Sequence
from fractions import Fraction
from typing import Literal
from fastwsp.ground.net import Network
from fastwsp.ground.num import Rational
from fastwsp.know.read import RuleList

__all__ = ["from_reading", "invisible", "invisible_candidates", "visible"]

def from_reading(net: Network, spec: RuleList, domain: Sequence[Sequence[Rational | int | Fraction]]) -> tuple[Network | None, tuple[Literal["outputs", "inputs"], list[int]] | tuple[Literal["program"], str] | None]: ...
def invisible(net: Network, spec: RuleList, domain: Sequence[Sequence[Rational | int | Fraction]]) -> tuple[Network | None, tuple[Literal["outputs", "inputs"], list[int]] | tuple[Literal["program"], str] | None]: ...
def invisible_candidates(net: Network) -> list[tuple[Network, tuple[Literal["outputs", "inputs"], list[int]]]]: ...
def visible(net: Network, spec: RuleList, domain: Sequence[Sequence[Rational | int | Fraction]]) -> tuple[Network | None, tuple[Literal["outputs", "inputs"], list[int]] | tuple[Literal["program"], str] | None]: ...
