"""fastwsp.ground.wide: whole numbers and fractions of any size, under a stated budget of 64-bit limbs.

Implemented: WIDE-INTEGER, as WideInteger, Division, check_division, DigitDivision, divide_digits, Root and
check_root; WIDE-RATIONAL, as WideRational, check_fraction and check_nearest; WIDE-FLOAT, as f64_of, nearest_f64_of,
check_f64, check_f64_exact, check_nearest_exact and check_enclosure, with the methods to_f64, enclose_f64 and
from_f64 of WideRational; WIDE-ROUND, as whole_of, round_of, check_whole, check_rounded and check_division_rounded,
with the methods whole and round_to of WideRational and div_rem_rounded of WideInteger; WIDE-ULPS, as float_steps,
check_float_steps, float_error and check_float_error; WIDE-BAREISS, as Matrix, Elimination, eliminate,
verify_elimination, Solution, solve and verify_solution.
"""

from fastwsp._fastwsp import wide_DigitDivision as DigitDivision
from fastwsp._fastwsp import wide_Division as Division
from fastwsp._fastwsp import wide_Elimination as Elimination
from fastwsp._fastwsp import wide_Matrix as Matrix
from fastwsp._fastwsp import wide_Root as Root
from fastwsp._fastwsp import wide_Solution as Solution
from fastwsp._fastwsp import wide_WideInteger as WideInteger
from fastwsp._fastwsp import wide_WideRational as WideRational
from fastwsp._fastwsp import wide_check_division as check_division
from fastwsp._fastwsp import wide_check_division_rounded as check_division_rounded
from fastwsp._fastwsp import wide_check_enclosure as check_enclosure
from fastwsp._fastwsp import wide_check_f64 as check_f64
from fastwsp._fastwsp import wide_check_f64_exact as check_f64_exact
from fastwsp._fastwsp import wide_check_float_error as check_float_error
from fastwsp._fastwsp import wide_check_float_steps as check_float_steps
from fastwsp._fastwsp import wide_check_fraction as check_fraction
from fastwsp._fastwsp import wide_check_nearest as check_nearest
from fastwsp._fastwsp import wide_check_nearest_exact as check_nearest_exact
from fastwsp._fastwsp import wide_check_root as check_root
from fastwsp._fastwsp import wide_check_rounded as check_rounded
from fastwsp._fastwsp import wide_check_whole as check_whole
from fastwsp._fastwsp import wide_divide_digits as divide_digits
from fastwsp._fastwsp import wide_eliminate as eliminate
from fastwsp._fastwsp import wide_f64_of as f64_of
from fastwsp._fastwsp import wide_float_error as float_error
from fastwsp._fastwsp import wide_float_steps as float_steps
from fastwsp._fastwsp import wide_nearest_f64_of as nearest_f64_of
from fastwsp._fastwsp import wide_round_of as round_of
from fastwsp._fastwsp import wide_solve as solve
from fastwsp._fastwsp import wide_verify_elimination as verify_elimination
from fastwsp._fastwsp import wide_verify_solution as verify_solution
from fastwsp._fastwsp import wide_whole_of as whole_of

__all__ = ["DigitDivision", "Division", "Elimination", "Matrix", "Root", "Solution", "WideInteger", "WideRational",
           "check_division", "check_division_rounded", "check_enclosure", "check_f64", "check_f64_exact",
           "check_float_error", "check_float_steps", "check_fraction", "check_nearest", "check_nearest_exact",
           "check_root", "check_rounded", "check_whole", "divide_digits", "eliminate", "f64_of", "float_error",
           "float_steps", "nearest_f64_of", "round_of", "solve", "verify_elimination", "verify_solution", "whole_of"]
