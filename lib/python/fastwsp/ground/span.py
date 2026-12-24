"""fastwsp.ground.span: offsets in three units, labelled intervals as a tiling, and intervals as a forest.

Implemented: SPAN-UNITS, as UnitIndex and check_index; SPAN-COVER, as Span, Run, Cover, cover and check_cover;
SPAN-NEST, as Nesting, Forest, nest and check_nesting.
"""

from fastwsp._fastwsp import span_check_cover as check_cover
from fastwsp._fastwsp import span_check_index as check_index
from fastwsp._fastwsp import span_check_nesting as check_nesting
from fastwsp._fastwsp import span_cover as cover
from fastwsp._fastwsp import span_Cover as Cover
from fastwsp._fastwsp import span_Forest as Forest
from fastwsp._fastwsp import span_nest as nest
from fastwsp._fastwsp import span_Nesting as Nesting
from fastwsp._fastwsp import span_Run as Run
from fastwsp._fastwsp import span_Span as Span
from fastwsp._fastwsp import span_UnitIndex as UnitIndex

__all__ = ["Cover", "Forest", "Nesting", "Run", "Span", "UnitIndex", "check_cover", "check_index", "check_nesting",
           "cover", "nest"]
