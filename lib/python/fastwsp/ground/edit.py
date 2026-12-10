"""fastwsp.ground.edit: edits as short programs; difference of two networks; projection edit.

Implemented: EDIT-PROGRAM, as Edit and apply; EDIT-DIFF, as diff; EDIT-PROJECT, as project_out.
"""

from fastwsp._fastwsp import edit_apply as apply
from fastwsp._fastwsp import edit_diff as diff
from fastwsp._fastwsp import edit_Edit as Edit
from fastwsp._fastwsp import edit_project_out as project_out

__all__ = ["Edit", "apply", "diff", "project_out"]
