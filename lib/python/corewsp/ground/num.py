"""corewsp.ground.num: exact rationals; outward-rounded intervals; float mode with an error bound.

Implemented: NUM-RATIONAL, as Rational; NUM-INTERVAL, as Interval; NUM-FLOAT, as float_error.
"""

from corewsp._corewsp import num_float_error as float_error
from corewsp._corewsp import num_Interval as Interval
from corewsp._corewsp import num_Rational as Rational

__all__ = ["Interval", "Rational", "float_error"]
