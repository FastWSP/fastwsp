"""fastwsp.measure.stat: standard error and paired SE; false gain from choosing; offer and choice; width against depth; four gains; success rules fixed before a run; coverage and risk of a classifier that may abstain; the lean of a classifier that may abstain, and answers that never came.

Implemented: STAT-STANDARD-ERROR, as se, se_paired, se_variance and se_paired_variance; STAT-OPTIMIZERS-CURSE, as selection_gain; STAT-OFFER, as offer, random_pick and random_pick_cases; STAT-WIDTH-DEPTH, as width and depth; STAT-GAINS, as gains and Gains; STAT-PREREGISTERED, as SuccessRule, Evidence, judge and above; STAT-SELECTIVE, as selective, Selective, SelectiveFold, selective_paired and SelectivePairedFold; STAT-SELECTIVE-LEAN, as selective_lean, SelectiveLean, SelectiveLeanFold, selective_lean_paired, SelectiveLeanPaired, Reply and reply.
"""

from fastwsp._fastwsp import stat_Evidence as Evidence
from fastwsp._fastwsp import stat_Gains as Gains
from fastwsp._fastwsp import stat_Reply as Reply
from fastwsp._fastwsp import stat_Selective as Selective
from fastwsp._fastwsp import stat_SelectiveFold as SelectiveFold
from fastwsp._fastwsp import stat_SelectiveLean as SelectiveLean
from fastwsp._fastwsp import stat_SelectiveLeanFold as SelectiveLeanFold
from fastwsp._fastwsp import stat_SelectiveLeanPaired as SelectiveLeanPaired
from fastwsp._fastwsp import stat_SelectivePairedFold as SelectivePairedFold
from fastwsp._fastwsp import stat_SuccessRule as SuccessRule
from fastwsp._fastwsp import stat_above as above
from fastwsp._fastwsp import stat_depth as depth
from fastwsp._fastwsp import stat_gains as gains
from fastwsp._fastwsp import stat_judge as judge
from fastwsp._fastwsp import stat_offer as offer
from fastwsp._fastwsp import stat_random_pick as random_pick
from fastwsp._fastwsp import stat_random_pick_cases as random_pick_cases
from fastwsp._fastwsp import stat_reply as reply
from fastwsp._fastwsp import stat_se as se
from fastwsp._fastwsp import stat_se_paired as se_paired
from fastwsp._fastwsp import stat_se_paired_variance as se_paired_variance
from fastwsp._fastwsp import stat_se_variance as se_variance
from fastwsp._fastwsp import stat_selection_gain as selection_gain
from fastwsp._fastwsp import stat_selective as selective
from fastwsp._fastwsp import stat_selective_lean as selective_lean
from fastwsp._fastwsp import stat_selective_lean_paired as selective_lean_paired
from fastwsp._fastwsp import stat_selective_paired as selective_paired
from fastwsp._fastwsp import stat_width as width

__all__ = ["Evidence", "Gains", "Reply", "Selective", "SelectiveFold", "SelectiveLean", "SelectiveLeanFold", "SelectiveLeanPaired", "SelectivePairedFold", "SuccessRule", "above", "depth", "gains", "judge", "offer", "random_pick", "random_pick_cases", "reply", "se", "se_paired", "se_paired_variance", "se_variance", "selection_gain", "selective", "selective_lean", "selective_lean_paired", "selective_paired", "width"]
