"""fastwsp.ground.pick: a decision that can say nothing, or these tie; whole seats from claims, a tie as the set of fair answers.

Implemented: PICK-DECIDE, as Rule, Decision, decide and verify_decision; PICK-APPORTION, as Shares, apportion and
verify_shares.
"""

from fastwsp._fastwsp import pick_Decision as Decision
from fastwsp._fastwsp import pick_Rule as Rule
from fastwsp._fastwsp import pick_Shares as Shares
from fastwsp._fastwsp import pick_apportion as apportion
from fastwsp._fastwsp import pick_decide as decide
from fastwsp._fastwsp import pick_verify_decision as verify_decision
from fastwsp._fastwsp import pick_verify_shares as verify_shares

__all__ = ["Decision", "Rule", "Shares", "apportion", "decide", "verify_decision", "verify_shares"]
