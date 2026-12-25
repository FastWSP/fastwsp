"""fastwsp.ground.num: exact rationals; outward-rounded intervals; float mode with an error bound; a binary logarithm
and a cosine in fixed point, by integers alone; a decimal as shown, read as every value that rounds to it.

Implemented: NUM-RATIONAL, as Rational; NUM-INTERVAL, as Interval; NUM-FLOAT, as float_error; NUM-LOG2-FIXED, as
log2_fixed; NUM-COS-FIXED, as cos_fixed; NUM-SHOWN, as Shown and verify_reading.
"""

from fastwsp._fastwsp import num_cos_fixed as cos_fixed
from fastwsp._fastwsp import num_float_error as float_error
from fastwsp._fastwsp import num_Interval as Interval
from fastwsp._fastwsp import num_log2_fixed as log2_fixed
from fastwsp._fastwsp import num_Rational as Rational
from fastwsp._fastwsp import num_Shown as Shown
from fastwsp._fastwsp import num_verify_reading as verify_reading

__all__ = ["Interval", "Rational", "Shown", "cos_fixed", "float_error", "log2_fixed", "verify_reading"]
