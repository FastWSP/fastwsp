"""fastwsp.ground.align: two token sequences set side by side, by the script that turns one into the other.

Implemented: ALIGN-EDIT, as edit_distance, edit_script, error_rate and Script; ALIGN-DIFF, as common_length and
diff_script.
"""

from fastwsp._fastwsp import align_Script as Script
from fastwsp._fastwsp import align_common_length as common_length
from fastwsp._fastwsp import align_diff_script as diff_script
from fastwsp._fastwsp import align_edit_distance as edit_distance
from fastwsp._fastwsp import align_edit_script as edit_script
from fastwsp._fastwsp import align_error_rate as error_rate

__all__ = ["Script", "common_length", "diff_script", "edit_distance", "edit_script", "error_rate"]
