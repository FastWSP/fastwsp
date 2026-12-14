# The typing stub of this module, written by tools/stubs.py from the binding. Do not edit it.

from fastwsp.registry import Capability

__all__ = ["__version__", "capabilities", "Refused", "GrammarError", "BudgetSpent", "ReportRead", "InexactRefused", "Overflow", "OutsideDomain"]

__version__: str


class Refused(Exception):
    ...


class GrammarError(Refused):
    errors: list[tuple[int, str]]


class BudgetSpent(Refused):
    budget: int


class ReportRead(Refused):
    ...


class InexactRefused(Refused):
    operation: str


class Overflow(Refused):
    operation: str


class OutsideDomain(Refused):
    operation: str
    reason: str


def capabilities() -> list[Capability]: ...
