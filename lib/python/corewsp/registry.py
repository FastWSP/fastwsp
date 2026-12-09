"""corewsp.registry: the capability index and its Core Determinism Score, read from the crate.

The twin of corewsp::registry. The index is a plan: each capability's status says whether it exists yet.
"""

from corewsp._corewsp import registry_bands as bands
from corewsp._corewsp import registry_capabilities as capabilities
from corewsp._corewsp import registry_conformance as conformance
from corewsp._corewsp import registry_strata as strata

__all__ = ["bands", "capabilities", "conformance", "strata"]
