"""fastwsp.search.arm: no edit; reference repair; placebo; random search under a budget; majority floor; trained arm (optional).

Implemented: ARM-NO-EDIT, as no_edit; ARM-REFERENCE, as reference; ARM-PLACEBO, as placebo; ARM-RANDOM-SEARCH, as random_search; ARM-MAJORITY, as majority; ARM-TRAINED, as trained.
"""

from fastwsp._fastwsp import arm_majority as majority
from fastwsp._fastwsp import arm_no_edit as no_edit
from fastwsp._fastwsp import arm_placebo as placebo
from fastwsp._fastwsp import arm_random_search as random_search
from fastwsp._fastwsp import arm_reference as reference
from fastwsp._fastwsp import arm_trained as trained

__all__ = ["majority", "no_edit", "placebo", "random_search", "reference", "trained"]
