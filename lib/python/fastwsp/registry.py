"""fastwsp.registry: the capability index and its Core Determinism Score, read from the crate.

The twin of fastwsp::registry. The index is a plan: each capability's status says whether it exists yet.
"""

from fastwsp._fastwsp import registry_bands as bands
from fastwsp._fastwsp import registry_capabilities as capabilities
from fastwsp._fastwsp import registry_conformance as conformance
from fastwsp._fastwsp import registry_strata as strata

__all__ = ["bands", "capabilities", "conformance", "strata"]
