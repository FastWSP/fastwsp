"""fastwsp.ground.text: one strict grammar: parse and render; text-length law.

Implemented: TEXT-GRAMMAR, as parse and render; TEXT-LENGTH, as length.
"""

from fastwsp._fastwsp import text_length as length
from fastwsp._fastwsp import text_parse as parse
from fastwsp._fastwsp import text_render as render

__all__ = ["length", "parse", "render"]
