"""corewsp.make.grow: wider: a unit nobody listens to; wider: a unit split in two; deeper with ReLU; deeper with tanh.

Implemented: GROW-SILENT-UNIT, as add_silent_unit; GROW-NET2WIDER, as split_unit. Planned: GROW-NET2DEEPER, GROW-DEEPER-TANH.
"""

from corewsp._corewsp import grow_add_silent_unit as add_silent_unit
from corewsp._corewsp import grow_split_unit as split_unit

__all__ = ["add_silent_unit", "split_unit"]
