"""corewsp.know.read: the form of a reading; grader: agreement and size; structure reader; position reader (the control); general reader.

Implemented: READ-DECISION-LIST, as RuleList; READ-GRADE, as grade; READ-STRUCTURE, as by_structure; READ-POSITION, as by_position; READ-GENERAL, as general and smallest.
"""

from corewsp._corewsp import read_RuleList as RuleList
from corewsp._corewsp import read_by_position as by_position
from corewsp._corewsp import read_by_structure as by_structure
from corewsp._corewsp import read_general as general
from corewsp._corewsp import read_grade as grade
from corewsp._corewsp import read_smallest as smallest

__all__ = ["RuleList", "by_position", "by_structure", "general", "grade", "smallest"]
