"""fastwsp.ground.lex: sentences, words and terms by lists and rules the caller hands in, and the hashing trick.

Implemented: LEX-SPLIT, as Splitter and Pieces; LEX-PORTER, as SuffixRules and TermMap; LEX-HASHING, as hashed_counts,
fnv1a64 and Vocabulary; LEX-TEXTTILING, as block_scores; LEX-TEXTTILING-DEPTH, as tile and Tiling.
"""

from fastwsp._fastwsp import lex_block_scores as block_scores
from fastwsp._fastwsp import lex_fnv1a64 as fnv1a64
from fastwsp._fastwsp import lex_hashed_counts as hashed_counts
from fastwsp._fastwsp import lex_Pieces as Pieces
from fastwsp._fastwsp import lex_Splitter as Splitter
from fastwsp._fastwsp import lex_SuffixRules as SuffixRules
from fastwsp._fastwsp import lex_TermMap as TermMap
from fastwsp._fastwsp import lex_Tiling as Tiling
from fastwsp._fastwsp import lex_tile as tile
from fastwsp._fastwsp import lex_Vocabulary as Vocabulary

__all__ = [
    "Pieces",
    "Splitter",
    "SuffixRules",
    "TermMap",
    "Tiling",
    "Vocabulary",
    "block_scores",
    "fnv1a64",
    "hashed_counts",
    "tile",
]
