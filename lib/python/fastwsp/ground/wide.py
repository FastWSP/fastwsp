"""fastwsp.ground.wide: whole numbers and fractions of any size, under a stated budget of 64-bit limbs.

Implemented: WIDE-INTEGER, as WideInteger, Division, check_division, DigitDivision, divide_digits, Root and
check_root; WIDE-RATIONAL, as WideRational, check_fraction and check_nearest.
"""

from fastwsp._fastwsp import wide_DigitDivision as DigitDivision
from fastwsp._fastwsp import wide_Division as Division
from fastwsp._fastwsp import wide_Root as Root
from fastwsp._fastwsp import wide_WideInteger as WideInteger
from fastwsp._fastwsp import wide_WideRational as WideRational
from fastwsp._fastwsp import wide_check_division as check_division
from fastwsp._fastwsp import wide_check_fraction as check_fraction
from fastwsp._fastwsp import wide_check_nearest as check_nearest
from fastwsp._fastwsp import wide_check_root as check_root
from fastwsp._fastwsp import wide_divide_digits as divide_digits

__all__ = ["DigitDivision", "Division", "Root", "WideInteger", "WideRational", "check_division", "check_fraction",
           "check_nearest", "check_root", "divide_digits"]
