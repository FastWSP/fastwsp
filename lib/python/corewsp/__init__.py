"""corewsp: the core of weight-space programming.

Rust does the work; this package carries calls into it. Every name here re-exports one name of the
binary module corewsp._corewsp. A Rust path corewsp::<stratum>::<module>::<name> has the Python twin
corewsp.<stratum>.<module>.<name>. Early stage: the structure and the capability index exist, and the first
capabilities are implemented; corewsp.registry says which.
"""

from corewsp._corewsp import __version__
from corewsp._corewsp import registry_capabilities as capabilities
from corewsp._corewsp import (BudgetSpent, GateFailed, GrammarError, InexactRefused, OutsideDomain, Overflow, Refused,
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
