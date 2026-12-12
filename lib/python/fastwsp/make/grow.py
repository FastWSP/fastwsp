"""fastwsp.make.grow: wider: a unit nobody listens to; wider: a unit split in two; deeper with ReLU; deeper with tanh; an input nobody listens to.

Implemented: GROW-SILENT-UNIT, as add_silent_unit; GROW-NET2WIDER, as split_unit; GROW-NET2DEEPER, as add_identity_layer; GROW-DEEPER-TANH, as add_near_identity_layer; GROW-SILENT-INPUT, as add_silent_input.
"""

from fastwsp._fastwsp import grow_add_identity_layer as add_identity_layer
from fastwsp._fastwsp import grow_add_near_identity_layer as add_near_identity_layer
from fastwsp._fastwsp import grow_add_silent_input as add_silent_input
from fastwsp._fastwsp import grow_add_silent_unit as add_silent_unit
from fastwsp._fastwsp import grow_split_unit as split_unit

__all__ = ["add_identity_layer", "add_near_identity_layer", "add_silent_input", "add_silent_unit", "split_unit"]
