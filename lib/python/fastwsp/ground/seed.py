"""fastwsp.ground.seed: one seed, named substreams; a fraction rounded onto a grid by chance; one option drawn in
proportion to its weight, or to exp of it, with no float.

Implemented: SEED-STREAMS, as Seed; SEED-ROUND, as round_onto, verify_rounded and Rounded; SEED-CHOICE, as choose,
verify_choice and Choice.
"""

from fastwsp._fastwsp import seed_Choice as Choice
from fastwsp._fastwsp import seed_choose as choose
from fastwsp._fastwsp import seed_round_onto as round_onto
from fastwsp._fastwsp import seed_Rounded as Rounded
from fastwsp._fastwsp import seed_Seed as Seed
from fastwsp._fastwsp import seed_verify_choice as verify_choice
from fastwsp._fastwsp import seed_verify_rounded as verify_rounded

__all__ = ["Choice", "Rounded", "Seed", "choose", "round_onto", "verify_choice", "verify_rounded"]
