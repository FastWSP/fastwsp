"""fastwsp.registry: the capability index and its Core Determinism Score, read from the crate.

The twin of fastwsp::registry: capabilities() gives each Capability, strata() each Stratum, bands() each Band and
conformance() each CheckGroup. Each capability's status says whether it is implemented, and its method, relation
and departure name the published method it computes and how fastwsp's relates to it.
"""

from fastwsp._fastwsp import registry_Band as Band
from fastwsp._fastwsp import registry_Capability as Capability
from fastwsp._fastwsp import registry_CheckGroup as CheckGroup
from fastwsp._fastwsp import registry_Stratum as Stratum
from fastwsp._fastwsp import registry_bands as bands
from fastwsp._fastwsp import registry_capabilities as capabilities
from fastwsp._fastwsp import registry_conformance as conformance
from fastwsp._fastwsp import registry_strata as strata

__all__ = ["Band", "Capability", "CheckGroup", "Stratum", "bands", "capabilities", "conformance", "strata"]
