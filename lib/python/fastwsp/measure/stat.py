"""fastwsp.measure.stat: standard error and paired SE; false gain from choosing; offer and choice; width against depth; four gains; success rules fixed before a run; coverage and risk of a classifier that may abstain; the lean of a classifier that may abstain, and answers that never came; the two-way analysis of variance; the permutation test; two coders' agreement beyond chance, by Cohen's kappa and Scott's pi; a segmentation against a reference, by Pk and WindowDiff; information gain, and the largest chosen exactly; the exact McNemar test and its mid-p; many coders' agreement beyond chance, by multi-pi; a weighted sum judged against its arrangements within blocks, as a value that replays.

Implemented: STAT-STANDARD-ERROR, as se, se_paired, se_variance and se_paired_variance; STAT-OPTIMIZERS-CURSE, as selection_gain; STAT-OFFER, as offer, random_pick and random_pick_cases; STAT-WIDTH-DEPTH, as width and depth; STAT-GAINS, as gains and Gains; STAT-PREREGISTERED, as SuccessRule, Evidence, judge and above; STAT-SELECTIVE, as selective, Selective, SelectiveFold, selective_paired and SelectivePairedFold; STAT-SELECTIVE-LEAN, as selective_lean, SelectiveLean, SelectiveLeanFold, selective_lean_paired, SelectiveLeanPaired, Reply and reply; STAT-TWO-WAY-ANOVA, as two_way, TwoWay and TwoWayFold; STAT-PERMUTATION-TEST, as Permutations and PValue; STAT-COHEN-KAPPA and STAT-SCOTT-PI, as inter_coder, InterCoder and InterCoderFold; STAT-PK and STAT-WINDOWDIFF, as segment_probes and SegmentProbes; STAT-INFORMATION-GAIN, as information_gain, split_gain, InformationGain, choose, Choice and ChoiceFold; STAT-MCNEMAR and STAT-MCNEMAR-MID-P, as mcnemar and McNemar; STAT-FLEISS, as many_coders, ManyCoders, ManyCodersFold and verify_many_coders; STAT-PERMUTATION-BLOCK, as block_test, BlockTest and verify_block_test.
"""

from fastwsp._fastwsp import stat_BlockTest as BlockTest
from fastwsp._fastwsp import stat_Choice as Choice
from fastwsp._fastwsp import stat_ChoiceFold as ChoiceFold
from fastwsp._fastwsp import stat_Evidence as Evidence
from fastwsp._fastwsp import stat_Gains as Gains
from fastwsp._fastwsp import stat_InformationGain as InformationGain
from fastwsp._fastwsp import stat_InterCoder as InterCoder
from fastwsp._fastwsp import stat_InterCoderFold as InterCoderFold
from fastwsp._fastwsp import stat_ManyCoders as ManyCoders
from fastwsp._fastwsp import stat_ManyCodersFold as ManyCodersFold
from fastwsp._fastwsp import stat_McNemar as McNemar
from fastwsp._fastwsp import stat_PValue as PValue
from fastwsp._fastwsp import stat_Permutations as Permutations
from fastwsp._fastwsp import stat_Reply as Reply
from fastwsp._fastwsp import stat_SegmentProbes as SegmentProbes
from fastwsp._fastwsp import stat_Selective as Selective
from fastwsp._fastwsp import stat_SelectiveFold as SelectiveFold
from fastwsp._fastwsp import stat_SelectiveLean as SelectiveLean
from fastwsp._fastwsp import stat_SelectiveLeanFold as SelectiveLeanFold
from fastwsp._fastwsp import stat_SelectiveLeanPaired as SelectiveLeanPaired
from fastwsp._fastwsp import stat_SelectivePairedFold as SelectivePairedFold
from fastwsp._fastwsp import stat_SuccessRule as SuccessRule
from fastwsp._fastwsp import stat_TwoWay as TwoWay
from fastwsp._fastwsp import stat_TwoWayFold as TwoWayFold
from fastwsp._fastwsp import stat_above as above
from fastwsp._fastwsp import stat_block_test as block_test
from fastwsp._fastwsp import stat_choose as choose
from fastwsp._fastwsp import stat_depth as depth
from fastwsp._fastwsp import stat_gains as gains
from fastwsp._fastwsp import stat_information_gain as information_gain
from fastwsp._fastwsp import stat_inter_coder as inter_coder
from fastwsp._fastwsp import stat_judge as judge
from fastwsp._fastwsp import stat_many_coders as many_coders
from fastwsp._fastwsp import stat_mcnemar as mcnemar
from fastwsp._fastwsp import stat_offer as offer
from fastwsp._fastwsp import stat_random_pick as random_pick
from fastwsp._fastwsp import stat_random_pick_cases as random_pick_cases
from fastwsp._fastwsp import stat_reply as reply
from fastwsp._fastwsp import stat_se as se
from fastwsp._fastwsp import stat_se_paired as se_paired
from fastwsp._fastwsp import stat_se_paired_variance as se_paired_variance
from fastwsp._fastwsp import stat_se_variance as se_variance
from fastwsp._fastwsp import stat_segment_probes as segment_probes
from fastwsp._fastwsp import stat_selection_gain as selection_gain
from fastwsp._fastwsp import stat_selective as selective
from fastwsp._fastwsp import stat_selective_lean as selective_lean
from fastwsp._fastwsp import stat_selective_lean_paired as selective_lean_paired
from fastwsp._fastwsp import stat_selective_paired as selective_paired
from fastwsp._fastwsp import stat_split_gain as split_gain
from fastwsp._fastwsp import stat_two_way as two_way
from fastwsp._fastwsp import stat_verify_block_test as verify_block_test
from fastwsp._fastwsp import stat_verify_many_coders as verify_many_coders
from fastwsp._fastwsp import stat_width as width

__all__ = ["BlockTest", "Choice", "ChoiceFold", "Evidence", "Gains", "InformationGain", "InterCoder", "InterCoderFold", "ManyCoders", "ManyCodersFold", "McNemar", "PValue", "Permutations", "Reply", "SegmentProbes", "Selective", "SelectiveFold", "SelectiveLean", "SelectiveLeanFold", "SelectiveLeanPaired", "SelectivePairedFold", "SuccessRule", "TwoWay", "TwoWayFold", "above", "block_test", "choose", "depth", "gains", "information_gain", "inter_coder", "judge", "many_coders", "mcnemar", "offer", "random_pick", "random_pick_cases", "reply", "se", "se_paired", "se_paired_variance", "se_variance", "segment_probes", "selection_gain", "selective", "selective_lean", "selective_lean_paired", "selective_paired", "split_gain", "two_way", "verify_block_test", "verify_many_coders", "width"]
