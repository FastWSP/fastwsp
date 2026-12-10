"""corewsp.law.count: parameter-count law; edit size and share; compiled-size law; written-network signature; rounding law.

Implemented: COUNT-PARAMS, as params; COUNT-EDIT, as edit_size and edit_share; COUNT-COMPILED, as compiled_size; COUNT-SIGNATURE, as signature; COUNT-ROUNDING, as rounding_shift.
"""

from corewsp._corewsp import count_compiled_size as compiled_size
from corewsp._corewsp import count_edit_share as edit_share
from corewsp._corewsp import count_edit_size as edit_size
from corewsp._corewsp import count_params as params
from corewsp._corewsp import count_rounding_shift as rounding_shift
from corewsp._corewsp import count_signature as signature

__all__ = ["compiled_size", "edit_share", "edit_size", "params", "rounding_shift", "signature"]
