"""fastwsp: the core of weight-space programming.

Rust does the work; this package carries calls into it. Every name here re-exports one name of the
binary module fastwsp._fastwsp. A Rust path fastwsp::<stratum>::<module>::<name> has the Python twin
fastwsp.<stratum>.<module>.<name>. Early stage: the structure and the capability index exist, and the first
capabilities are implemented; fastwsp.registry says which.
"""

from fastwsp._fastwsp import __version__
from fastwsp._fastwsp import registry_capabilities as capabilities
from fastwsp._fastwsp import (BudgetSpent, GateFailed, GrammarError, InexactRefused, OutsideDomain, Overflow, Refused,
                              ReportRead)

__all__ = [
    "__version__",
    "capabilities",
    "Refused",
    "GrammarError",
    "GateFailed",
    "BudgetSpent",
    "ReportRead",
    "InexactRefused",
    "Overflow",
    "OutsideDomain",
]
