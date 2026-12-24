"""fastwsp.ground.pattern: regular patterns over numbered symbols, with intersection and complement, matched by derivatives.

Implemented: PATTERN-DERIVATIVE, as Pattern, Automaton (made by Automaton.compile), simulate and check_spans.
"""

from fastwsp._fastwsp import pattern_Automaton as Automaton
from fastwsp._fastwsp import pattern_check_spans as check_spans
from fastwsp._fastwsp import pattern_Pattern as Pattern
from fastwsp._fastwsp import pattern_simulate as simulate

__all__ = ["Automaton", "Pattern", "check_spans", "simulate"]
