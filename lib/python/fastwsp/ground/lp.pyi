# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it.

from collections.abc import Sequence
from fractions import Fraction
from typing import Any, Literal
from fastwsp.ground.num import Rational

__all__ = ["maximize", "verify"]

def maximize(rows: Sequence[tuple[Sequence[Rational | int | Fraction], Rational | int | Fraction]], g: Sequence[Rational | int | Fraction]) -> tuple[Literal["optimal"], Fraction, list[Fraction], list[Fraction]] | tuple[Literal["unbounded"], list[Fraction], list[Fraction]] | tuple[Literal["infeasible"], list[Fraction]]: ...
def verify(rows: Sequence[tuple[Sequence[Rational | int | Fraction], Rational | int | Fraction]], g: Sequence[Rational | int | Fraction], solution: tuple[Any, ...]) -> list[str]: ...
