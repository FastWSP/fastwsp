"""corewsp.ground.edit: edits as short programs; difference of two networks; projection edit.

Implemented: EDIT-PROGRAM, as Edit and apply; EDIT-DIFF, as diff; EDIT-PROJECT, as project_out.
"""

from corewsp._corewsp import edit_apply as apply
from corewsp._corewsp import edit_diff as diff
from corewsp._corewsp import edit_Edit as Edit
from corewsp._corewsp import edit_project_out as project_out

__all__ = ["Edit", "apply", "diff", "project_out"]
