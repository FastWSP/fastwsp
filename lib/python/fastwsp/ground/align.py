"""fastwsp.ground.align: two token sequences set side by side, by the script that turns one into the other, by the
runs of tokens they share and by the windows of tokens they share.

Implemented: ALIGN-EDIT, as edit_distance, edit_script, error_rate and Script; ALIGN-DIFF, as common_length and
diff_script; ALIGN-COMMON-RUN, as common_runs and SharedRuns; ALIGN-RESEMBLANCE, as overlap and Overlap.
"""

from fastwsp._fastwsp import align_Overlap as Overlap
from fastwsp._fastwsp import align_Script as Script
from fastwsp._fastwsp import align_SharedRuns as SharedRuns
from fastwsp._fastwsp import align_common_length as common_length
from fastwsp._fastwsp import align_common_runs as common_runs
from fastwsp._fastwsp import align_diff_script as diff_script
from fastwsp._fastwsp import align_edit_distance as edit_distance
from fastwsp._fastwsp import align_edit_script as edit_script
from fastwsp._fastwsp import align_error_rate as error_rate
from fastwsp._fastwsp import align_overlap as overlap

__all__ = ["Overlap", "Script", "SharedRuns", "common_length", "common_runs", "diff_script", "edit_distance",
           "edit_script", "error_rate", "overlap"]
