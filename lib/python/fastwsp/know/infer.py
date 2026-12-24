"""fastwsp.know.infer: what follows from if-then rules over atoms.

Implemented: INFER-HORN, as HornRules, HornClosure, horn_closure and horn_check.
"""

from fastwsp._fastwsp import infer_HornClosure as HornClosure
from fastwsp._fastwsp import infer_HornRules as HornRules
from fastwsp._fastwsp import infer_horn_check as horn_check
from fastwsp._fastwsp import infer_horn_closure as horn_closure

__all__ = ["HornClosure", "HornRules", "horn_check", "horn_closure"]
