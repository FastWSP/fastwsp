"""corewsp.law.sym: unit permutation; positive rescaling (ReLU); sign flip (tanh); canonical form under the symmetries; symmetric copy.

Implemented: SYM-PERMUTE, as permute; SYM-RESCALE, as rescale; SYM-SIGN-FLIP, as flip; SYM-CANONICAL, as canonical. Planned: SYM-COPY.
"""

from corewsp._corewsp import sym_canonical as canonical
from corewsp._corewsp import sym_flip as flip
from corewsp._corewsp import sym_permute as permute
from corewsp._corewsp import sym_rescale as rescale

__all__ = ["canonical", "flip", "permute", "rescale"]
