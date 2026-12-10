"""fastwsp.law.sym: unit permutation; positive rescaling (ReLU); sign flip (tanh); canonical form under the symmetries; symmetric copy.

Implemented: SYM-PERMUTE, as permute; SYM-RESCALE, as rescale; SYM-SIGN-FLIP, as flip; SYM-CANONICAL, as canonical; SYM-COPY, as symmetric_copy.
"""

from fastwsp._fastwsp import sym_canonical as canonical
from fastwsp._fastwsp import sym_flip as flip
from fastwsp._fastwsp import sym_permute as permute
from fastwsp._fastwsp import sym_rescale as rescale
from fastwsp._fastwsp import sym_symmetric_copy as symmetric_copy

__all__ = ["canonical", "flip", "permute", "rescale", "symmetric_copy"]
