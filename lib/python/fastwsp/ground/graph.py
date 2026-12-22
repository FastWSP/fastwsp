"""fastwsp.ground.graph: weighted rows, held exactly and compactly; a fixed number of propagation steps along them.

Implemented: GRAPH-ROWS, as Rows; GRAPH-PROPAGATE, as propagate and Propagated.
"""

from fastwsp._fastwsp import graph_Propagated as Propagated
from fastwsp._fastwsp import graph_Rows as Rows
from fastwsp._fastwsp import graph_propagate as propagate

__all__ = ["Propagated", "Rows", "propagate"]
