"""corewsp.know.shrink: remove dead units; merge proportional duplicates; remove units nobody listens to; remove identity layers.

Implemented: SHRINK-DEAD, as drop_dead; SHRINK-MERGE, as merge_duplicates; SHRINK-SILENT, as drop_unheard; SHRINK-IDENTITY, as drop_identity_layers.
"""

from corewsp._corewsp import shrink_drop_dead as drop_dead
from corewsp._corewsp import shrink_drop_identity_layers as drop_identity_layers
from corewsp._corewsp import shrink_drop_unheard as drop_unheard
from corewsp._corewsp import shrink_merge_duplicates as merge_duplicates

__all__ = ["drop_dead", "drop_identity_layers", "drop_unheard", "merge_duplicates"]
