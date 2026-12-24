"""fastwsp.ground.wide: whole numbers and fractions of any size, under a stated budget of 64-bit limbs.

Implemented: WIDE-INTEGER, as WideInteger, Division, check_division, DigitDivision and divide_digits;
WIDE-RATIONAL, as WideRational and check_fraction.
"""

from fastwsp._fastwsp import wide_DigitDivision as DigitDivision
from fastwsp._fastwsp import wide_Division as Division
from fastwsp._fastwsp import wide_WideInteger as WideInteger
from fastwsp._fastwsp import wide_WideRational as WideRational
from fastwsp._fastwsp import wide_check_division as check_division
from fastwsp._fastwsp import wide_check_fraction as check_fraction
from fastwsp._fastwsp import wide_divide_digits as divide_digits

__all__ = ["DigitDivision", "Division", "WideInteger", "WideRational", "check_division", "check_fraction",
           "divide_digits"]
