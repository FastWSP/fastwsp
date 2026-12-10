"""corewsp.host.task: problems P1-P6 as typed values.

Implemented: TASK-PROBLEMS, as Task, view and score.
"""

from corewsp._corewsp import task_Task as Task
from corewsp._corewsp import task_score as score
from corewsp._corewsp import task_view as view

__all__ = ["Task", "score", "view"]
