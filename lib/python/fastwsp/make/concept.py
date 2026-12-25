"""fastwsp.make.concept: the closed sets of a table of objects and attributes in one order; the fewest rules that hold in it.

Implemented: CONCEPT-CLOSURE, as Context, Listing, next_intent, concepts and verify_listing; CONCEPT-IMPLICATIONS, as
Basis, implications and verify_basis.
"""

from fastwsp._fastwsp import concept_Basis as Basis
from fastwsp._fastwsp import concept_Context as Context
from fastwsp._fastwsp import concept_Listing as Listing
from fastwsp._fastwsp import concept_concepts as concepts
from fastwsp._fastwsp import concept_implications as implications
from fastwsp._fastwsp import concept_next_intent as next_intent
from fastwsp._fastwsp import concept_verify_basis as verify_basis
from fastwsp._fastwsp import concept_verify_listing as verify_listing

__all__ = ["Basis", "Context", "Listing", "concepts", "implications", "next_intent", "verify_basis", "verify_listing"]
