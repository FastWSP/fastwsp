"""fastwsp.know.shrink: remove dead units; merge proportional duplicates; remove units nobody listens to; remove identity layers; remove an input nobody listens to.

Implemented: SHRINK-DEAD, as drop_dead; SHRINK-MERGE, as merge_duplicates; SHRINK-SILENT, as drop_unheard; SHRINK-IDENTITY, as drop_identity_layers; SHRINK-UNHEARD-INPUT, as drop_unheard_input.
"""

from fastwsp._fastwsp import shrink_drop_dead as drop_dead
from fastwsp._fastwsp import shrink_drop_identity_layers as drop_identity_layers
from fastwsp._fastwsp import shrink_drop_unheard as drop_unheard
from fastwsp._fastwsp import shrink_drop_unheard_input as drop_unheard_input
from fastwsp._fastwsp import shrink_merge_duplicates as merge_duplicates

__all__ = ["drop_dead", "drop_identity_layers", "drop_unheard", "drop_unheard_input", "merge_duplicates"]
