"""corewsp.ground.text: one strict grammar: parse and render; text-length law.

Implemented: TEXT-GRAMMAR, as parse and render; TEXT-LENGTH, as length.
"""

from corewsp._corewsp import text_length as length
from corewsp._corewsp import text_parse as parse
from corewsp._corewsp import text_render as render

__all__ = ["length", "parse", "render"]
