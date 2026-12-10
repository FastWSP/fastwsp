"""corewsp.measure.stat: standard error and paired SE; false gain from choosing; offer and choice; width against depth; four gains; success rules fixed before a run.

Implemented: STAT-STANDARD-ERROR, as se, se_paired, se_variance and se_paired_variance; STAT-OPTIMIZERS-CURSE, as selection_gain; STAT-OFFER, as offer, random_pick and random_pick_cases; STAT-WIDTH-DEPTH, as width and depth; STAT-GAINS, as gains and Gains; STAT-PREREGISTERED, as SuccessRule, Evidence, judge and above.
"""

from corewsp._corewsp import stat_Evidence as Evidence
from corewsp._corewsp import stat_Gains as Gains
from corewsp._corewsp import stat_SuccessRule as SuccessRule
from corewsp._corewsp import stat_above as above
from corewsp._corewsp import stat_depth as depth
from corewsp._corewsp import stat_gains as gains
from corewsp._corewsp import stat_judge as judge
from corewsp._corewsp import stat_offer as offer
from corewsp._corewsp import stat_random_pick as random_pick
from corewsp._corewsp import stat_random_pick_cases as random_pick_cases
from corewsp._corewsp import stat_se as se
from corewsp._corewsp import stat_se_paired as se_paired
from corewsp._corewsp import stat_se_paired_variance as se_paired_variance
from corewsp._corewsp import stat_se_variance as se_variance
from corewsp._corewsp import stat_selection_gain as selection_gain
from corewsp._corewsp import stat_width as width

__all__ = ["Evidence", "Gains", "SuccessRule", "above", "depth", "gains", "judge", "offer", "random_pick", "random_pick_cases", "se", "se_paired", "se_paired_variance", "se_variance", "selection_gain", "width"]
